//! The VM's commands.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use kuroko_project::{BeatAnchor, PERSISTENT_PREFIX};
use kuroko_script::{
    Value,
    ast::{AssignOp, DialogueMode},
};

use crate::{
    audio::{AudioCommand, restore},
    compile::{Op, StopOp},
    dice::Dice,
    error::VmError,
    language::Teller,
    persistent::PersistentStore,
    reduce::{Chance, Recorder, Reducer, Session, Staging, Stop, lookup, shown},
    save::SaveSlot,
    snapshot::{StageFrame, StageSnapshot, snapshot},
    stage::StageState,
    story::Story,
    vars::StoryVars,
    view::{BacklogEntry, Beat, Decision, EndedView, HudValue, Transition, View},
};

/// How many beats the player can go back.
pub const BACKLOG_LIMIT: usize = 200;
/// How many beats [`Vm::skip_to_choice`] passes at most: a story may go round
/// in a circle without ever asking.
const SKIP_LIMIT: usize = 5000;

/// The key under which a profile remembers that an option was chosen, from
/// that of its menu.
fn option_key(menu: &str, index: usize) -> String {
    format!("{menu}/{index}")
}

/// A playthrough of a [`Story`].
#[derive(Debug, Clone)]
pub struct Vm {
    pub(crate) story: Arc<Story>,
    pub(crate) persistent: PersistentStore,
    pub(crate) session: Session,
    /// The op of the current beat.
    pub(crate) at: Option<usize>,
    /// The current beat in the words of the scripts.
    beat: Beat,
    /// What the player sees of it, in their languages.
    pub(crate) view: View,
    /// The beats the player can go back to; the last one is the current beat
    /// when that is `recorded`.
    pub(crate) history: VecDeque<Checkpoint>,
    pub(crate) recorded: bool,
    pub(crate) decisions: Vec<Decision>,
    /// Where the results of `@random` come from.
    pub(crate) chance: Chance,
    pending: Pending,
}

/// A beat to return to: entering `op` from `before` gives it again.
#[derive(Debug, Clone)]
pub(crate) struct Checkpoint {
    pub(crate) op: usize,
    pub(crate) before: Session,
    /// How many decisions led here.
    pub(crate) decisions: usize,
}

/// What the host has not played yet of the current transition.
#[derive(Debug, Clone, Default)]
struct Pending {
    frames: VecDeque<StageFrame>,
    cues: VecDeque<StageFrame>,
    /// Whether the line's text is still being revealed, or the pause or video runs.
    presenting: bool,
}

/// What [`Vm::interrupt`] did.
#[derive(Debug, Clone, PartialEq)]
pub enum Interrupt {
    /// Everything still under way snapped to its end: show this frame and the
    /// whole text. If it cut a pause or a video short, advance.
    Snapped(Box<StageFrame>),
    /// Nothing was under way: advance.
    Settled,
    /// The script does not let the player cut this short.
    Locked,
}

impl Vm {
    /// A playthrough that has not started.
    pub fn new(story: Arc<Story>, mut persistent: PersistentStore) -> Self {
        persistent.conform(&story.project.manifest);
        persistent.counted.clear();
        let vars = StoryVars::defaults(&story.project.manifest.variables);
        Self {
            story,
            persistent,
            session: Session {
                vars,
                ..Session::default()
            },
            at: None,
            beat: Beat::Ready,
            view: View {
                beat: Beat::Ready,
                mode: DialogueMode::Adv,
                page: Vec::new(),
                own: None,
                hud: None,
                seen: false,
                rollback: 0,
            },
            history: VecDeque::new(),
            recorded: false,
            decisions: Vec::new(),
            chance: Chance::Dice,
            pending: Pending::default(),
        }
    }

    /// The story.
    pub fn story(&self) -> &Arc<Story> {
        &self.story
    }

    /// What the player sees now.
    pub fn view(&self) -> &View {
        &self.view
    }

    /// The settled stage of the current beat.
    pub fn snapshot(&self) -> StageSnapshot {
        snapshot(&self.story.project, &self.session.stage)
    }

    /// The story's variables.
    pub fn vars(&self) -> &StoryVars {
        &self.session.vars
    }

    /// The stage as the story knows it.
    pub fn stage(&self) -> &StageState {
        &self.session.stage
    }

    /// The player's profile.
    pub fn persistent(&self) -> &PersistentStore {
        &self.persistent
    }

    /// The player's profile, for changing settings.
    pub fn persistent_mut(&mut self) -> &mut PersistentStore {
        &mut self.persistent
    }

    /// What the player decided so far.
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }

    /// Where the current beat is in the script.
    pub fn anchor(&self) -> Option<BeatAnchor> {
        self.at.map(|op| self.story.anchor(op))
    }

    // Commands

    /// Starts a new game, in which `@random` gives the same every time.
    pub fn start(&mut self) -> Result<Transition, VmError> {
        self.start_with(0)
    }

    /// Starts a new game with a `seed` that `@random` goes by: from the same one
    /// the same decisions lead to the same story.
    pub fn start_with(&mut self, seed: u32) -> Result<Transition, VmError> {
        let (session, pc) = self.opening(seed)?;
        let lead = restore(&self.session.stage, &session.stage);
        let mut fresh = Self::new(
            Arc::clone(&self.story),
            std::mem::take(&mut self.persistent),
        );
        fresh.session = session;
        fresh.chance = self.chance.clone();
        match fresh.play(pc, lead) {
            Ok(transition) => {
                *self = fresh;
                Ok(transition)
            }
            Err(error) => {
                self.persistent = fresh.persistent;
                Err(error)
            }
        }
    }

    /// The state of a new game and its first op.
    pub(crate) fn opening(&self, seed: u32) -> Result<(Session, usize), VmError> {
        let manifest = &self.story.project.manifest;
        let (scene, label) = (&manifest.entry_scene, &manifest.entry_label);
        let pc = self.story.program.label(scene, label);
        let pc = pc.ok_or_else(|| VmError::NoEntry(format!("{scene}#{label}")))?;
        let mut session = Session {
            vars: StoryVars::defaults(&manifest.variables),
            dice: Dice::new(seed),
            ..Session::default()
        };
        let scene = self.story.project.scene(scene);
        session.stage.mode = scene.map(|scene| scene.default_mode()).unwrap_or_default();
        Ok((session, pc))
    }

    /// Goes on from a line, a pause or a video.
    pub fn step_advance(&mut self) -> Result<Transition, VmError> {
        match (&self.view.beat, self.at) {
            (Beat::Line(_) | Beat::Wait(_) | Beat::Video(_), Some(op)) => self.leave(op + 1),
            (beat, _) => Err(VmError::WrongState {
                command: "advance",
                state: beat.state(),
            }),
        }
    }

    /// Chooses the option with this [`index`](crate::OptionView::index).
    pub fn choose(&mut self, index: usize) -> Result<Transition, VmError> {
        let Beat::Choice(choice) = &self.view.beat else {
            let state = self.view.beat.state();
            return Err(VmError::WrongState {
                command: "choose",
                state,
            });
        };
        if !choice
            .options
            .iter()
            .any(|option| option.index == index && option.enabled)
        {
            return Err(VmError::InvalidChoice(index));
        }
        let at = self.at.ok_or(VmError::InvalidChoice(index))?;
        let target = self.story.option_target(at, index);
        let target = target.ok_or(VmError::InvalidChoice(index))?;
        let transition = self.decide(Decision::Choice(index), target)?;
        let key = option_key(&self.story.seen_key(at), index);
        self.persistent.chosen.insert(key);
        Ok(transition)
    }

    /// Ends the suspended call `id` with what it returned.
    pub fn resume_call(
        &mut self,
        id: u32,
        result: &serde_json::Value,
    ) -> Result<Transition, VmError> {
        let Beat::Call(view) = &self.view.beat else {
            return Err(VmError::StaleCall(id));
        };
        let Some(op) = self.at.filter(|_| view.id == id) else {
            return Err(VmError::StaleCall(id));
        };
        let spec = &self.story.project.extensions.calls[&view.target];
        let value = match &spec.returns_schema {
            None => None,
            Some(schema) => {
                let expected = schema.value_type;
                let value = serde_json::from_value::<kuroko_script::Value>(result.clone()).ok();
                let value = value.and_then(|value| value.coerce(expected));
                Some(value.ok_or_else(|| VmError::InvalidReturn {
                    target: view.target.clone(),
                    expected,
                    found: result.to_string(),
                })?)
            }
        };
        let before = self.session.clone();
        let story = Arc::clone(&self.story);
        if let (
            Some(value),
            Op::Beat {
                stop: StopOp::Call(call),
                ..
            },
        ) = (&value, &story.program.ops[op])
            && let Some(var) = &call.bind
        {
            Reducer::new(
                &story,
                &mut self.session,
                &mut self.persistent,
                Staging::Settle,
            )
            .assign(var, AssignOp::Set, value.clone(), op);
        }
        self.decide(Decision::Call(value), op + 1)
            .inspect_err(|_| self.session = before)
    }

    fn decide(&mut self, decision: Decision, target: usize) -> Result<Transition, VmError> {
        self.decisions.push(decision);
        let result = self.leave(target);
        if result.is_err() {
            self.decisions.pop();
        }
        result
    }

    /// Gives a variable another value at the current beat, for whoever tests the
    /// game: the beat is shown as it is with that, and the story goes on from
    /// there. Going back before the beat restores the value it had, except for
    /// `persistent.` ones, which never go back.
    pub fn set_variable(&mut self, path: &str, value: Value) -> Result<Transition, VmError> {
        let manifest = &self.story.project.manifest;
        let unknown = || VmError::UnknownVariable(path.to_owned());
        let expected = manifest.variable_type(path).ok_or_else(unknown)?;
        let kept = path.strip_prefix(PERSISTENT_PREFIX);
        let wrong = || VmError::WrongValue {
            name: path.to_owned(),
            expected,
            found: value.to_string(),
        };
        let value = value.clone().coerce(expected).ok_or_else(wrong)?;
        if matches!(self.view.beat, Beat::Ready | Beat::Ended(_)) {
            return Err(VmError::WrongState {
                command: "set a variable",
                state: self.view.beat.state(),
            });
        }
        let set = |session: &mut Session| {
            if kept.is_none() {
                session.vars.0.insert(path.to_owned(), value.clone());
            }
            session.by_hand = true;
        };
        let mut history = self.history.clone();
        let current = history.pop_back().filter(|_| self.recorded);
        let was = kept.map(|name| {
            let vars = &mut self.persistent.vars;
            (name, vars.insert(name.to_owned(), value.clone()))
        });
        let shown = current.map(|checkpoint| {
            let mut before = checkpoint.before;
            set(&mut before);
            let decisions = self.decisions[..checkpoint.decisions].to_vec();
            self.settle(checkpoint.op, before, history, decisions)
        });
        let transition = match shown {
            Some(Err(error)) => {
                if let Some((name, Some(was))) = was {
                    self.persistent.vars.insert(name.to_owned(), was);
                }
                return Err(error);
            }
            Some(Ok(transition)) => transition,
            // A pause and a video show nothing that hangs on it.
            None => self.settled(Vec::new()),
        };
        // The words of the beat may have changed it once more.
        set(&mut self.session);
        self.retell();
        Ok(Transition {
            view: self.view.clone(),
            ..transition
        })
    }

    /// Whether a variable was [set](Self::set_variable) on the way to the
    /// current beat.
    pub fn is_by_hand(&self) -> bool {
        self.session.by_hand
    }

    /// Goes back `steps` beats, or as far as possible.
    pub fn rollback(&mut self, steps: usize) -> Result<Transition, VmError> {
        let steps = steps.min(self.view.rollback);
        if steps == 0 {
            return Err(VmError::NothingToRollBack);
        }
        // A pause or an ending is not in the history: the last beat there is
        // already one step back.
        let dropped = steps - usize::from(!self.recorded);
        let kept = self.history.len() - dropped;
        let mut history = self.history.clone();
        history.truncate(kept);
        let Some(checkpoint) = history.pop_back() else {
            return Err(VmError::NothingToRollBack);
        };
        let decisions = self.decisions[..checkpoint.decisions].to_vec();
        let Checkpoint { op, before, .. } = checkpoint;
        self.settle(op, before, history, decisions)
    }

    /// Goes back to the last menu before the current beat, where the player
    /// can choose again. [`VmError::NoEarlierChoice`] when the history does not
    /// reach one: it holds [`BACKLOG_LIMIT`] beats, and a loaded save fewer.
    pub fn rollback_to_choice(&mut self) -> Result<Transition, VmError> {
        // The beats before the current one.
        let earlier = self.history.iter().take(self.view.rollback);
        let steps = earlier.rev().position(|at| self.story.is_choice(at.op));
        let steps = steps.ok_or(VmError::NoEarlierChoice)?;
        self.rollback(steps + 1)
    }

    /// Whether `slot` was made at the last menu the player chose at, on the
    /// way they came: loading it is going back to that choice.
    pub fn is_last_choice(&self, slot: &SaveSlot) -> bool {
        let chose = |decision: &Decision| matches!(decision, Decision::Choice(_));
        let Some(last) = self.decisions.iter().rposition(chose) else {
            return false;
        };
        let place = self.story.project.find_beat(&slot.beat.anchor);
        let op = place.and_then(|place| {
            let program = &self.story.program;
            program.beat(&place.scene, &place.label, place.ordinal?)
        });
        slot.decisions == self.decisions[..last] && op.is_some_and(|op| self.story.is_choice(op))
    }

    /// Whether the player may pass the current beat without looking: a line,
    /// a pause or a video they know, or any if their settings say so.
    pub fn may_skip(&self) -> bool {
        let passes = matches!(
            self.view.beat,
            Beat::Line(_) | Beat::Wait(_) | Beat::Video(_)
        );
        passes && (self.view.seen || self.persistent.preferences.skip_unread)
    }

    /// Goes on to the next beat that wants the player: a menu, a call, an
    /// ending, or a line they have not read and may not [skip](Self::may_skip).
    /// Nothing on the way is played; the beat is shown at once.
    pub fn skip_to_choice(&mut self) -> Result<Transition, VmError> {
        let stage = self.session.stage.clone();
        let mut transition = self.step_advance()?;
        for _ in 1..SKIP_LIMIT {
            if !self.may_skip() {
                break;
            }
            // Where the story cannot go on, the player stands at the beat before.
            match self.step_advance() {
                Ok(next) => {
                    transition.view = next.view;
                    transition.notices.extend(next.notices);
                }
                Err(error) => {
                    transition.notices.push(error.to_string());
                    break;
                }
            }
        }
        self.pending = Pending::default();
        let audio = restore(&stage, &self.session.stage);
        transition.frames = vec![self.settled_frame(audio)];
        transition.instant = true;
        Ok(transition)
    }

    /// The lines the player can go back to, oldest first, the current one included.
    pub fn backlog(&self) -> Vec<BacklogEntry> {
        let mut persistent = self.persistent.scratch();
        let newest = self.history.len() - usize::from(self.recorded);
        let entry = |(i, checkpoint): (usize, &Checkpoint)| {
            let mut session = checkpoint.before.clone();
            let stop = Reducer::new(&self.story, &mut session, &mut persistent, Staging::Settle)
                .run(checkpoint.op);
            match stop {
                Ok(Stop::Beat {
                    op,
                    beat: Beat::Line(mut line),
                    ..
                }) => {
                    let value = |path: &str| shown(&session, &self.persistent, path);
                    self.teller().line(op, &mut line, &value);
                    Some(BacklogEntry {
                        steps: newest - i,
                        speaker: line.speaker,
                        runs: line.runs,
                        subtitle: line.subtitle,
                        voice: line.voice,
                    })
                }
                _ => None,
            }
        };
        self.history.iter().enumerate().filter_map(entry).collect()
    }

    // Playing a transition

    /// The next staging frame. Ask for the first one right after a command,
    /// and for each other when the one before has held for its time.
    pub fn next_frame(&mut self) -> Option<StageFrame> {
        self.pending.frames.pop_front()
    }

    /// The staging of the line's next cue mark, once the typewriter gets there.
    pub fn next_cue(&mut self) -> Option<StageFrame> {
        self.pending.cues.pop_front()
    }

    /// Reports that the line is fully shown, or that the pause or video is over.
    pub fn finish_beat(&mut self) {
        self.pending.presenting = false;
    }

    /// Whether staging frames are still to come.
    pub fn has_frames(&self) -> bool {
        !self.pending.frames.is_empty()
    }

    /// Whether nothing of the beat is still under way.
    pub fn is_settled(&self) -> bool {
        self.pending.frames.is_empty() && !self.pending.presenting
    }

    /// What a click does while the beat is still under way: text and staging
    /// snap to their end.
    pub fn interrupt(&mut self) -> Interrupt {
        if self.is_settled() {
            return Interrupt::Settled;
        }
        let locked = match &self.view.beat {
            Beat::Wait(wait) => wait.locked,
            Beat::Video(video) => !video.skippable,
            _ => false,
        };
        // The staging before a locked pause can be cut short, the pause cannot.
        if locked && self.pending.frames.is_empty() {
            return Interrupt::Locked;
        }
        let audio = self.drain(true);
        self.pending.presenting = locked;
        Interrupt::Snapped(Box::new(self.settled_frame(audio)))
    }

    /// What holding the skip key does: like [`interrupt`](Self::interrupt),
    /// but it ends locked pauses and leaves sound effects and voices out.
    pub fn skip(&mut self) -> StageFrame {
        let audio = self.drain(false);
        self.settled_frame(audio)
    }

    fn settled_frame(&self, audio: Vec<AudioCommand>) -> StageFrame {
        StageFrame {
            snapshot: self.snapshot(),
            cues: Vec::new(),
            audio,
            hold_ms: 0,
        }
    }

    /// Ends the presentation and returns the audio it had left. A sound
    /// effect plays once, however often it was still to come.
    fn drain(&mut self, sounds: bool) -> Vec<AudioCommand> {
        let Pending { frames, cues, .. } = std::mem::take(&mut self.pending);
        let mut audio: Vec<AudioCommand> = Vec::new();
        for command in frames.into_iter().chain(cues).flat_map(|frame| frame.audio) {
            let keep = match command {
                AudioCommand::PlaySe { .. } => sounds && !audio.contains(&command),
                AudioCommand::PlayVoice { .. } => sounds,
                _ => true,
            };
            if keep {
                audio.push(command);
            }
        }
        audio
    }

    // The common ground of every command

    /// Leaves the current beat for `pc`.
    fn leave(&mut self, pc: usize) -> Result<Transition, VmError> {
        let pending = self.pending.clone();
        let mut lead = self.drain(false);
        lead.push(AudioCommand::Advance);
        let left = self.at;
        match self.play(pc, lead) {
            Ok(transition) => {
                if let Some(op) = left {
                    let key = self.story.seen_key(op);
                    if self.persistent.seen_beats.insert(key) {
                        self.persistent.open_replays(&self.story, op);
                    }
                }
                Ok(transition)
            }
            Err(error) => {
                self.pending = pending;
                Err(error)
            }
        }
    }

    /// Runs from `pc` to the next beat, recording the way there. `lead` is
    /// what the audio layer does first.
    fn play(&mut self, pc: usize, lead: Vec<AudioCommand>) -> Result<Transition, VmError> {
        let mut session = self.session.clone();
        let story = Arc::clone(&self.story);
        let staging = Staging::Record(Recorder::leading(lead));
        let mut reducer = Reducer::new(&story, &mut session, &mut self.persistent, staging)
            .with_chance(self.chance.clone());
        let stop = reducer.run(pc)?;
        let notices = std::mem::take(&mut reducer.notices);
        let rolls = std::mem::take(&mut reducer.rolls);
        self.chance = std::mem::take(&mut reducer.chance);
        let Staging::Record(Recorder { frames, .. }) = reducer.staging else {
            unreachable!("the reducer keeps its staging")
        };
        self.session = session;
        self.decisions
            .extend(rolls.into_iter().map(Decision::Random));
        self.arrive(stop);
        self.pending = Pending {
            frames: frames.iter().cloned().collect(),
            cues: match &self.view.beat {
                Beat::Line(line) => line.cues.iter().cloned().collect(),
                _ => VecDeque::new(),
            },
            presenting: matches!(
                self.view.beat,
                Beat::Line(_) | Beat::Wait(_) | Beat::Video(_)
            ),
        };
        Ok(Transition {
            frames,
            view: self.view.clone(),
            instant: false,
            notices,
        })
    }

    /// `apply_beat_instant`: takes the state `before` the beat at `op`,
    /// enters the beat and shows it settled. `history` leads up to it.
    pub(crate) fn settle(
        &mut self,
        op: usize,
        before: Session,
        history: VecDeque<Checkpoint>,
        decisions: Vec<Decision>,
    ) -> Result<Transition, VmError> {
        let mut session = before;
        let story = Arc::clone(&self.story);
        let mut reducer = Reducer::new(&story, &mut session, &mut self.persistent, Staging::Settle);
        let stop = reducer.run(op)?;
        let notices = std::mem::take(&mut reducer.notices);
        let rolls = std::mem::take(&mut reducer.rolls);
        let audio = restore(&self.session.stage, &session.stage);
        self.session = session;
        self.history = history;
        self.decisions = decisions;
        self.decisions
            .extend(rolls.into_iter().map(Decision::Random));
        self.arrive(stop);
        Ok(Transition {
            notices,
            ..self.settled(audio)
        })
    }

    /// The current beat, shown at once.
    pub(crate) fn settled(&mut self, audio: Vec<AudioCommand>) -> Transition {
        self.pending = Pending::default();
        Transition {
            frames: vec![self.settled_frame(audio)],
            view: self.view.clone(),
            instant: true,
            notices: Vec::new(),
        }
    }

    /// Makes `stop` the current beat.
    fn arrive(&mut self, stop: Stop) {
        let mut visited = false;
        let beat = match stop {
            Stop::Ended(view) => {
                (self.at, self.recorded) = (None, false);
                Beat::Ended(view)
            }
            Stop::Roll { .. } => unreachable!("the VM's rolls are not asked for"),
            Stop::Beat { op, before, beat } => {
                self.at = Some(op);
                self.recorded = beat.is_kept();
                if self.recorded {
                    visited = before.fresh && self.story.project.manifest.flowchart.is_on();
                    let decisions = self.decisions.len();
                    self.history.push_back(Checkpoint {
                        op,
                        before,
                        decisions,
                    });
                    if self.history.len() > BACKLOG_LIMIT + 1 {
                        self.history.pop_front();
                    }
                }
                beat
            }
        };
        self.beat = beat;
        self.recall();
        self.view.rollback = self.history.len() - usize::from(self.recorded);
        self.view.mode = self.session.stage.mode;
        self.retell();
        if visited {
            self.mark_visit();
        }
    }

    /// Takes up what the player's profile knows of the current beat.
    pub(crate) fn recall(&mut self) {
        let keys: Vec<String> = match self.at {
            Some(op) => self.story.profile_keys(op).collect(),
            None => Vec::new(),
        };
        let PersistentStore {
            seen_beats, chosen, ..
        } = &self.persistent;
        self.view.seen = keys.iter().any(|key| seen_beats.contains(key));
        if let Beat::Choice(choice) = &mut self.beat {
            for option in &mut choice.options {
                let known = |key: &String| chosen.contains(&option_key(key, option.index));
                option.chosen = keys.iter().any(known);
            }
        }
    }

    pub(crate) fn teller(&self) -> Teller<'_> {
        Teller::new(&self.story, &self.persistent.preferences)
    }

    /// A title of the game, a scene, a label or an ending in the player's
    /// language.
    pub fn title(&self, title: &str) -> String {
        let mut title = title.to_owned();
        self.teller().title(&mut title);
        title
    }

    /// A character's name in the player's language.
    pub fn name(&self, name: &str) -> String {
        let mut name = name.to_owned();
        self.teller().name(&mut name);
        name
    }

    /// Puts what the player sees into the languages of their settings, after
    /// those changed. The story does not move.
    pub fn retell(&mut self) -> &View {
        let teller = self.teller();
        let value = |path: &str| shown(&self.session, &self.persistent, path);
        let beat = teller.beat(self.at, &self.beat, &value);
        let page = self.session.stage.page.iter();
        let page = page.map(|line| teller.page_line(line)).collect();
        let hud = self.hud(&teller);
        self.view.beat = beat;
        self.view.page = page;
        self.view.own.clone_from(&self.session.stage.own);
        self.view.hud = hud;
        &self.view
    }

    fn hud(&self, teller: &Teller<'_>) -> Option<Vec<HudValue>> {
        let value = |path: &str| lookup(&self.session, &self.persistent, path).cloned();
        self.session.stage.hud.then(|| {
            self.story
                .hud
                .iter()
                .filter_map(|(label, expr)| {
                    let value = kuroko_script::expr::evaluate(expr, &value).ok()?;
                    let mut label = label.clone();
                    teller.hud(&mut label);
                    Some(HudValue { label, value })
                })
                .collect()
        })
    }

    /// Whether the story is over.
    pub fn ending(&self) -> Option<&EndedView> {
        match &self.view.beat {
            Beat::Ended(ended) => Some(ended),
            _ => None,
        }
    }

    /// Every declared variable as scripts write it, `persistent.` ones included:
    /// what a custom HUD or an `@call` screen may read.
    pub fn variables(&self) -> BTreeMap<String, kuroko_script::Value> {
        let paths = self.story.project.manifest.variable_paths();
        paths
            .filter_map(|path| {
                let value = lookup(&self.session, &self.persistent, &path)?.clone();
                Some((path, value))
            })
            .collect()
    }
}
