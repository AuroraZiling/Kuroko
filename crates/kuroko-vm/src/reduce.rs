//! The one reducer behind everything the VM does.

use std::{
    borrow::Cow,
    collections::{BTreeMap, VecDeque},
};

use kuroko_project::{
    ArgSpec, AssetKind, Dress, Key, Keyframes, LOCAL_PREFIX, PERSISTENT_PREFIX, Rest, Tint,
};
use kuroko_script::{
    Expr, Value,
    ast::{
        Action, Animation, AssignOp, CallDirective, ChoiceLimit, Dialogue, DialogueMode, Directive,
        Inline, Look, ModeChange, Placement, RULE, StopTarget, Subject, TRANSITIONS,
    },
    expr::{assign, evaluate},
    fill_name,
};

use crate::{
    audio::{AudioCommand, play_bgm, play_bgs, play_se},
    compile::{Op, OptionOp, StopOp},
    dice::Dice,
    error::VmError,
    language::{Teller, spoken_after},
    persistent::PersistentStore,
    snapshot::{PROP_PLACE, PROP_SIZE, StageCue, StageFrame, prop_id, snapshot},
    stage::{
        Bgm, Bgs, Blend, Camera, CharacterState, ImageState, LookState, NextBgm, PropState, SeLoop,
        StageState, VideoState,
    },
    story::Story,
    text::{TextRun, flatten},
    vars::StoryVars,
    view::{
        Beat, CallView, ChoiceView, EndedView, FaceView, LimitView, LineView, OptionView, PageLine,
        Speaker, VideoView, VoiceView, WaitView,
    },
};

/// Operations between two stops before the story counts as looping. No
/// script gets near it: a scene has some hundred lines.
const STEP_LIMIT: usize = 100_000;
/// Calls of labels that wait for one another. A story that has more never
/// comes back from them.
pub(crate) const CALL_LIMIT: usize = 100;

/// Durations of animations whose script gives none, in milliseconds.
mod default {
    pub(super) const TRANSITION: u32 = 500;
    pub(super) const ENTER: u32 = 300;
    pub(super) const EXIT: u32 = 300;
    pub(super) const MOVE: u32 = 400;
    pub(super) const CAMERA: u32 = 600;
    pub(super) const SHAKE: u32 = 500;
    pub(super) const EFFECT: u32 = 400;
    pub(super) const CROSSFADE: u32 = 500;
    pub(super) const STOP: u32 = 500;
}

/// The state that rolls back.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Session {
    pub(crate) vars: StoryVars,
    pub(crate) stage: StageState,
    /// How many beats were entered so far; it names suspended calls.
    pub(crate) beats: u32,
    /// How often each [`Op::Set::once`] was passed so far, by its place.
    pub(crate) passes: BTreeMap<String, u32>,
    /// The calls to go back to, the last one first to be over.
    pub(crate) frames: Vec<Frame>,
    /// The values of the label the story is in, without `local.`.
    pub(crate) locals: BTreeMap<String, Value>,
    pub(crate) dice: Dice,
    /// The story came into the label it is in, and nothing of that was shown yet.
    pub(crate) fresh: bool,
    /// Whether somebody who tests the game set a variable on the way here.
    pub(crate) by_hand: bool,
}

/// A call of a label that is not over.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    /// The [`Op::Enter`].
    pub(crate) call: usize,
    /// What was local where it is.
    pub(crate) locals: BTreeMap<String, Value>,
    /// The mode to go back to, if the label is of another scene.
    pub(crate) mode: Option<DialogueMode>,
    /// [`Session::fresh`] where it is.
    pub(crate) fresh: bool,
}

/// Where the results of `@random` come from.
#[derive(Debug, Clone, Default)]
pub(crate) enum Chance {
    /// The dice of the playthrough.
    #[default]
    Dice,
    /// These in turn, and then the lowest.
    Given(VecDeque<i64>),
    /// Whoever runs the story: it stops with [`Stop::Roll`].
    Ask,
}

/// What becomes of staging.
#[derive(Debug)]
pub(crate) enum Staging {
    /// Every step is recorded, for playing it.
    Record(Recorder),
    /// Only the settled stage is kept: `apply_beat_instant`.
    Settle,
    /// The stage is left alone, for exploring where the story can go.
    Ignore,
}

#[derive(Debug, Default)]
pub(crate) struct Recorder {
    pub(crate) frames: Vec<StageFrame>,
    pub(crate) cues: Vec<StageCue>,
    pub(crate) audio: Vec<AudioCommand>,
    /// Inside a line, a cue is one frame, however long its parts wait.
    cue_hold: Option<u32>,
}

impl Recorder {
    /// A recorder whose first frame starts with `audio`.
    pub(crate) fn leading(audio: Vec<AudioCommand>) -> Self {
        Self {
            audio,
            ..Self::default()
        }
    }
}

/// Where a run stopped.
#[derive(Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "moved once per beat, never stored"
)]
pub(crate) enum Stop {
    Beat {
        op: usize,
        /// The state from which entering `op` gives this beat again.
        before: Session,
        beat: Beat,
    },
    Ended(EndedView),
    /// At a `@random` whose result is to be [decided](Reducer::decide_roll).
    Roll {
        op: usize,
        low: i64,
        high: i64,
    },
}

pub(crate) struct Reducer<'a> {
    pub(crate) story: &'a Story,
    pub(crate) session: &'a mut Session,
    pub(crate) persistent: &'a mut PersistentStore,
    pub(crate) staging: Staging,
    pub(crate) chance: Chance,
    /// What `@random` gave on the way.
    pub(crate) rolls: Vec<i64>,
    pub(crate) notices: Vec<String>,
}

impl<'a> Reducer<'a> {
    pub(crate) fn new(
        story: &'a Story,
        session: &'a mut Session,
        persistent: &'a mut PersistentStore,
        staging: Staging,
    ) -> Self {
        Self {
            story,
            session,
            persistent,
            staging,
            chance: Chance::Dice,
            rolls: Vec::new(),
            notices: Vec::new(),
        }
    }

    /// The same, with the results of `@random` from elsewhere.
    pub(crate) fn with_chance(mut self, chance: Chance) -> Self {
        self.chance = chance;
        self
    }

    /// Runs from `pc` to the next beat, and enters it.
    pub(crate) fn run(&mut self, mut pc: usize) -> Result<Stop, VmError> {
        let story = self.story;
        for _ in 0..STEP_LIMIT {
            self.session.fresh |= story.program.starts[pc];
            pc = match &story.program.ops[pc] {
                Op::Goto(target) => *target,
                Op::Branch {
                    condition,
                    otherwise,
                } => {
                    if self.condition(condition, pc) {
                        pc + 1
                    } else {
                        *otherwise
                    }
                }
                Op::Dangling(target) => {
                    self.notice(pc, &format!("the jump target `{target}` does not exist"));
                    return Ok(self.end(None, None));
                }
                Op::Ending { id, title } => {
                    self.persistent.endings.insert(id.clone());
                    return Ok(self.end(Some(id.clone()), title.clone()));
                }
                Op::Enter { target, .. } => {
                    if self.session.frames.len() >= CALL_LIMIT {
                        return Err(VmError::TooDeep(story.location(pc)));
                    }
                    self.call_label(pc);
                    *target
                }
                Op::Return { value } => match self.go_back(value.as_ref(), pc) {
                    Some(next) => next,
                    None => return Ok(self.end(None, None)),
                },
                Op::Random { .. } => {
                    if let Some((low, high)) = self.range(pc) {
                        let result = match &mut self.chance {
                            Chance::Ask => return Ok(Stop::Roll { op: pc, low, high }),
                            Chance::Dice => self.session.dice.roll(low, high),
                            Chance::Given(results) => {
                                self.session.dice.pass();
                                let given = results.pop_front().unwrap_or(low);
                                let result = given.clamp(low, high);
                                if given != result {
                                    let message =
                                        format!("{given} is not between {low} and {high}");
                                    self.notice(pc, &message);
                                }
                                result
                            }
                        };
                        self.rolls.push(result);
                        self.store_roll(pc, result);
                    }
                    pc + 1
                }
                Op::Beat { stop, .. } => {
                    let before = self.session.clone();
                    match self.enter(pc, stop) {
                        Entered::Beat(beat) => {
                            self.session.fresh &= !beat.is_kept();
                            return Ok(Stop::Beat {
                                op: pc,
                                before,
                                beat,
                            });
                        }
                        Entered::Passed(next) => next,
                    }
                }
                Op::Stage(_) | Op::Set { .. } | Op::Uncalled(_) => {
                    self.apply(pc);
                    pc + 1
                }
            };
        }
        Err(VmError::InfiniteLoop(story.location(pc)))
    }

    /// Enters the beat at `op`, if it is one and stops here, and returns the
    /// state before it too.
    pub(crate) fn stop_at(&mut self, op: usize) -> Option<(Session, Beat)> {
        let Op::Beat { stop, .. } = &self.story.program.ops[op] else {
            return None;
        };
        let before = self.session.clone();
        match self.enter(op, stop) {
            Entered::Beat(beat) => Some((before, beat)),
            Entered::Passed(_) => None,
        }
    }

    /// Applies an op that neither stops nor moves the story.
    pub(crate) fn apply(&mut self, pc: usize) {
        match &self.story.program.ops[pc] {
            Op::Stage(directive) => self.stage(directive, pc),
            Op::Set {
                var,
                op,
                value,
                once,
            } => {
                let counted = once.as_ref().is_some_and(|place| !self.first_time(place));
                if !counted && let Some(value) = self.evaluate(value, pc) {
                    self.assign(var, *op, value, pc);
                }
            }
            Op::Uncalled(target) => {
                self.notice(pc, &format!("there is no label `{target}` to call"));
            }
            _ => {}
        }
    }

    /// Goes from the call at `pc` into its label.
    pub(crate) fn call_label(&mut self, pc: usize) {
        let Op::Enter { args, mode, .. } = &self.story.program.ops[pc] else {
            return;
        };
        let mut locals = BTreeMap::new();
        for (name, value) in args {
            if let Some(value) = self.evaluate(value, pc) {
                locals.insert(name.clone(), value);
            }
        }
        let before = self.session.stage.mode;
        self.session.frames.push(Frame {
            call: pc,
            locals: std::mem::replace(&mut self.session.locals, locals),
            mode: mode.map(|_| before),
            fresh: std::mem::take(&mut self.session.fresh),
        });
        if let Some(mode) = mode {
            self.switch(*mode);
        }
    }

    /// Goes back to the call the story is in, with what `value` gives: where it
    /// goes on. `None` when it is in none.
    fn go_back(&mut self, value: Option<&Expr>, pc: usize) -> Option<usize> {
        if self.session.frames.is_empty() {
            return None;
        }
        let given = value.and_then(|value| self.evaluate(value, pc));
        let Frame {
            call,
            locals,
            mode,
            fresh,
        } = self.session.frames.pop()?;
        (self.session.locals, self.session.fresh) = (locals, fresh);
        if let Some(mode) = mode {
            self.switch(mode);
        }
        if let Op::Enter {
            bind: Some(var), ..
        } = &self.story.program.ops[call]
        {
            match given {
                Some(value) => self.assign(var, AssignOp::Set, value, pc),
                None if value.is_none() => {
                    self.notice(pc, &format!("nothing is returned here for `{var}`"));
                }
                None => {}
            }
        }
        Some(call + 1)
    }

    /// Changes the mode, unless it is that already.
    fn switch(&mut self, mode: DialogueMode) {
        let stage = &mut self.session.stage;
        if stage.mode != mode {
            stage.mode = mode;
            stage.page.clear();
        }
    }

    /// The ends of the range of the `@random` at `pc`; `None` when it gives
    /// nothing.
    pub(crate) fn range(&mut self, pc: usize) -> Option<(i64, i64)> {
        let Op::Random { low, high, .. } = &self.story.program.ops[pc] else {
            return None;
        };
        let (low, high) = (self.evaluate(low, pc)?, self.evaluate(high, pc)?);
        match (low, high) {
            (Value::Int(low), Value::Int(high)) if low <= high => Some((low, high)),
            (low, high) => {
                let message = format!("there is no whole number from {low} to {high}");
                self.notice(pc, &message);
                None
            }
        }
    }

    /// Goes on from [`Stop::Roll`] at `pc` with `result`.
    pub(crate) fn decide_roll(&mut self, pc: usize, result: i64) {
        self.session.dice.pass();
        self.store_roll(pc, result);
    }

    fn store_roll(&mut self, pc: usize, result: i64) {
        if let Op::Random { var, .. } = &self.story.program.ops[pc] {
            self.assign(var, AssignOp::Set, Value::Int(result), pc);
        }
    }

    /// Whether the playthrough comes to `place` for the first time, or once more
    /// than ever before: a loop passes it several times without going back.
    fn first_time(&mut self, place: &str) -> bool {
        let passes = self.session.passes.entry(place.to_owned()).or_default();
        *passes += 1;
        let counted = self.persistent.counted.entry(place.to_owned()).or_default();
        let first = *passes > *counted;
        *counted = (*counted).max(*passes);
        first
    }

    fn end(&mut self, ending: Option<String>, title: Option<String>) -> Stop {
        self.session.frames.clear();
        self.close(0);
        Stop::Ended(EndedView { ending, title })
    }

    fn notice(&mut self, op: usize, message: &str) {
        self.notices
            .push(format!("{}: {message}", self.story.location(op)));
    }

    // Variables

    fn lookup(&self, path: &str) -> Option<Value> {
        lookup(self.session, self.persistent, path).cloned()
    }

    /// The text of `{{path}}` in a line.
    fn shown(&self, path: &str) -> String {
        shown(self.session, self.persistent, path)
    }

    /// The story in the player's languages.
    fn teller(&self) -> Teller<'a> {
        Teller::new(self.story, &self.persistent.preferences)
    }

    fn evaluate(&mut self, expr: &Expr, op: usize) -> Option<Value> {
        match evaluate(expr, &|path| self.lookup(path)) {
            Ok(value) => Some(value),
            Err(error) => {
                self.notice(op, &error.message);
                None
            }
        }
    }

    /// Whether a condition holds; one that fails to evaluate does not.
    fn condition(&mut self, expr: &Expr, op: usize) -> bool {
        matches!(self.evaluate(expr, op), Some(Value::Bool(true)))
    }

    pub(crate) fn assign(&mut self, var: &str, op: AssignOp, value: Value, at: usize) {
        if let Some(name) = var.strip_prefix(LOCAL_PREFIX) {
            return self.assign_local(name, op, value, at);
        }
        let declared = self.story.project.manifest.variable_type(var);
        let (Some(declared), Some(current)) = (declared, self.lookup(var)) else {
            return self.notice(at, &format!("undeclared variable `{var}`"));
        };
        let result = match assign(op, current, value, Default::default()) {
            Ok(result) => result,
            Err(error) => return self.notice(at, &format!("`{var}` is unchanged: {error}")),
        };
        let found = result.value_type();
        let Some(result) = result.coerce(declared) else {
            let message = format!("`{var}` is unchanged: it is {declared}, this is {found}");
            return self.notice(at, &message);
        };
        match var.strip_prefix(PERSISTENT_PREFIX) {
            Some(name) => self.persistent.vars.insert(name.to_owned(), result),
            None => self.session.vars.0.insert(var.to_owned(), result),
        };
    }

    /// What is local has the type of what it is given.
    fn assign_local(&mut self, name: &str, op: AssignOp, value: Value, at: usize) {
        let result = match (op, self.session.locals.get(name)) {
            (AssignOp::Set, _) => Ok(value),
            (op, Some(current)) => assign(op, current.clone(), value, Default::default()),
            (_, None) => {
                let message = format!("`{LOCAL_PREFIX}{name}` has no value to change");
                return self.notice(at, &message);
            }
        };
        match result {
            Ok(result) => _ = self.session.locals.insert(name.to_owned(), result),
            Err(error) => {
                let message = format!("`{LOCAL_PREFIX}{name}` is unchanged: {error}");
                self.notice(at, &message);
            }
        }
    }

    // Recording

    fn cue(&mut self, cue: impl FnOnce() -> StageCue) {
        if let Staging::Record(recorder) = &mut self.staging {
            recorder.cues.push(cue());
        }
    }

    fn audio(&mut self, command: impl FnOnce() -> AudioCommand) {
        if let Staging::Record(recorder) = &mut self.staging {
            recorder.audio.push(command());
        }
    }

    /// Ends a frame that holds for `hold_ms`.
    fn close(&mut self, hold_ms: u32) {
        if let Staging::Record(recorder) = &mut self.staging {
            recorder.frames.push(StageFrame {
                snapshot: snapshot(&self.story.project, &self.session.stage),
                cues: std::mem::take(&mut recorder.cues),
                audio: std::mem::take(&mut recorder.audio),
                hold_ms,
            });
        }
    }

    /// `wait`: what follows starts once `duration_ms` have passed.
    fn wait(&mut self, wait: bool, duration_ms: u32) {
        if !wait {
            return;
        }
        if let Staging::Record(Recorder {
            cue_hold: Some(hold),
            ..
        }) = &mut self.staging
        {
            *hold = (*hold).max(duration_ms);
        } else {
            self.close(duration_ms);
        }
    }

    /// The staging of a `{do: ...}` cue as one frame.
    fn cue_frame(&mut self, actions: &[Action], op: usize) -> Option<StageFrame> {
        if let Staging::Record(recorder) = &mut self.staging {
            recorder.cue_hold = Some(0);
        }
        for part in actions.iter().flat_map(|action| action.directive.parts()) {
            self.stage(part, op);
        }
        let Staging::Record(recorder) = &mut self.staging else {
            return None;
        };
        let hold = recorder.cue_hold.take().unwrap_or_default();
        self.close(hold);
        let Staging::Record(recorder) = &mut self.staging else {
            return None;
        };
        recorder.frames.pop()
    }

    // Beats

    fn enter(&mut self, op: usize, stop: &StopOp) -> Entered {
        let beat = match stop {
            StopOp::Dialogue(dialogue) => self.line(op, Some(dialogue), &dialogue.text),
            StopOp::Narration(text) => self.line(op, None, text),
            StopOp::Choice {
                options,
                limit,
                end,
            } => match self.choice(op, options, limit.as_ref()) {
                Some(choice) => Beat::Choice(choice),
                None => return Entered::Passed(*end),
            },
            StopOp::Call(call) => match self.call(op, call) {
                Some(call) => Beat::Call(call),
                None => return Entered::Passed(op + 1),
            },
            StopOp::Wait {
                duration_ms,
                locked,
            } => {
                self.close(0);
                Beat::Wait(WaitView {
                    duration_ms: *duration_ms,
                    locked: *locked,
                })
            }
            StopOp::Video { key, skippable } => {
                self.close(0);
                let key = fill_name(key, |path| self.shown(path));
                let path = self.path(AssetKind::Video, &key);
                Beat::Video(VideoView {
                    key: key.into_owned(),
                    path,
                    skippable: *skippable,
                })
            }
        };
        self.session.beats += 1;
        Entered::Beat(beat)
    }

    fn line(&mut self, op: usize, dialogue: Option<&Dialogue>, text: &[Inline]) -> Beat {
        let mut view = LineView {
            speaker: None,
            runs: Vec::new(),
            subtitle: None,
            marks: Vec::new(),
            cues: Vec::new(),
            voice: None,
            face: None,
            auto_advance: false,
        };
        if matches!(self.staging, Staging::Ignore) {
            return Beat::Line(view);
        }
        let id = dialogue.and_then(|dialogue| self.resolve(&dialogue.speaker));
        if let Some(dialogue) = dialogue {
            view.speaker = Some(self.speaker(dialogue, id.as_deref()));
            if let Some(id) = &id
                && let Some(expression) = &dialogue.expression
            {
                let expression = fill_name(expression, |path| self.shown(path));
                if let Some(character) = on_stage(&mut self.session.stage, id) {
                    character.expression = expression.into_owned();
                }
            }
            if let Some(key) = &dialogue.voice {
                self.voice(key, id.clone(), Some(op));
            }
        }
        if self.session.stage.voice.is_none()
            && let Some(key) = self.own_voice(op)
        {
            self.voice(&key, id.clone(), None);
        }
        if let (Some(dialogue), Some(id)) = (dialogue, &id) {
            let named = dialogue.expression.as_deref();
            let named = named.map(|expression| fill_name(expression, |path| self.shown(path)));
            view.face = self.face(id, named);
        }
        self.session.stage.focus = id;
        view.voice = self.session.stage.voice.take();
        self.close(0);

        let flat = flatten(text, &mut |path| self.shown(path));
        for term in flat.runs.iter().filter_map(|run| run.term.as_ref()) {
            if !self.persistent.seen_terms.contains(term) {
                self.persistent.seen_terms.insert(term.clone());
            }
        }
        view.cues = flat
            .cues
            .iter()
            .filter_map(|cue| self.cue_frame(cue, op))
            .collect();
        view.marks = flat.marks;
        view.auto_advance = flat.no_wait;
        view.runs = flat.runs;

        let story = self.story;
        let line = PageLine {
            speaker: view.speaker.clone(),
            runs: view.runs.clone(),
            subtitle: None,
            origin: story
                .languages
                .origin(story, op, text, &|path| self.shown(path)),
            expression: view.face.as_ref().map(|face| face.expression.clone()),
        };
        let stage = &mut self.session.stage;
        if matches!(stage.mode, DialogueMode::Nvl | DialogueMode::Chat) {
            stage.page.push(line.clone());
        }
        stage.last_line = Some(line);
        Beat::Line(view)
    }

    /// The voice of a line whose script gives it none: it can have one in one
    /// language only, or a file that is named after it.
    fn own_voice(&self, op: usize) -> Option<String> {
        let teller = self.teller();
        if let Some(key) = teller.voice(op) {
            return Some(key.to_owned());
        }
        self.story.auto_voice(op, teller.language())
    }

    /// The face of the character `id`, on stage or not. Without an expression
    /// `named` for it, it has that of the stage.
    fn face(&self, id: &str, named: Option<Cow<'_, str>>) -> Option<FaceView> {
        let project = &self.story.project;
        let card = project.cast.get(id)?;
        let stage = &self.session.stage;
        let on_stage = stage.characters.iter().find(|shown| shown.id == *id);
        let expression = named
            .or_else(|| Some(Cow::Borrowed(on_stage?.expression.as_str())))
            .or_else(|| card.default_expression().map(Cow::Borrowed))
            .unwrap_or(Cow::Borrowed("normal"));
        let dress = Dress {
            outfit: stage.outfits.get(id).map(String::as_str),
            pose: on_stage.and_then(|shown| shown.pose.as_deref()),
        };
        let face = project.face(id, &expression, dress)?;
        Some(FaceView {
            character: id.to_owned(),
            expression: expression.into_owned(),
            layers: face.layers,
            offsets: face.offsets,
            cut: face.cut,
        })
    }

    fn speaker(&self, dialogue: &Dialogue, id: Option<&str>) -> Speaker {
        let card = id.and_then(|id| self.story.project.cast.get(id));
        let name = dialogue.display_as.as_ref().or(card.map(|card| &card.name));
        Speaker {
            id: card.map(|card| card.id.clone()),
            name: name.unwrap_or(&dialogue.speaker).clone(),
            color: card.map(|card| card.theme_color.clone()),
        }
    }

    /// The menu, or `None` when no option can be chosen.
    fn choice(
        &mut self,
        op: usize,
        options: &[OptionOp],
        limit: Option<&ChoiceLimit>,
    ) -> Option<ChoiceView> {
        let mut shown = Vec::new();
        for (index, option) in options.iter().enumerate() {
            if let Some(condition) = &option.condition
                && !self.condition(condition, op)
            {
                continue;
            }
            let disabled = option.disabled_if.as_ref();
            let disabled = disabled.filter(|disabled| self.condition(&disabled.condition, op));
            shown.push(OptionView {
                index,
                runs: self.runs(&option.label),
                subtitle: None,
                enabled: disabled.is_none(),
                hint: disabled.and_then(|disabled| disabled.hint.clone()),
                // What the profile knows of it is for the VM to say.
                chosen: false,
            });
        }
        let enabled = |option: &&OptionView| option.enabled;
        let first = shown.iter().find(enabled)?.index;
        let limit = limit.map(|limit| {
            // What cannot be chosen is not what happens by itself either.
            let mut options = shown.iter().filter(enabled);
            let given = options.any(|option| option.index == limit.default);
            LimitView {
                timeout_ms: limit.timeout_ms,
                default: if given { limit.default } else { first },
            }
        });
        self.close(0);
        let prompt = self.session.stage.last_line.clone();
        let face = prompt.as_ref().and_then(|line| {
            let speaker = line.speaker.as_ref()?.id.as_deref()?;
            self.face(speaker, line.expression.as_deref().map(Cow::Borrowed))
        });
        Some(ChoiceView {
            prompt,
            face,
            options: shown,
            limit,
        })
    }

    fn runs(&self, text: &[Inline]) -> Vec<TextRun> {
        if matches!(self.staging, Staging::Ignore) {
            return Vec::new();
        }
        let value = |path: &str| self.lookup(path).map(|value| value.to_string());
        flatten(text, &mut |path| value(path).unwrap_or_default()).runs
    }

    fn call(&mut self, op: usize, call: &CallDirective) -> Option<CallView> {
        let target = &call.target;
        let Some(spec) = self.story.project.extensions.calls.get(target) else {
            self.notice(
                op,
                &format!("`{target}` is not registered in ui/extensions.json"),
            );
            return None;
        };
        let mut args = std::collections::BTreeMap::new();
        for (name, value) in &call.args {
            if let Some(value) = self.evaluate(value, op) {
                let declared = spec.args_schema.get(name).map(ArgSpec::value_type);
                let coerced = declared.and_then(|declared| value.clone().coerce(declared));
                args.insert(name.clone(), coerced.unwrap_or(value));
            }
        }
        self.close(0);
        Some(CallView {
            id: self.session.beats,
            target: target.clone(),
            kind: spec.kind,
            module: spec.module_path(),
            args,
        })
    }

    // Staging

    fn resolve(&self, name: &str) -> Option<String> {
        self.story
            .project
            .cast
            .resolve(name)
            .map(|character| character.id.clone())
    }

    /// The character a directive names, on stage.
    fn known(&mut self, name: &str, op: usize) -> Option<String> {
        let id = self.resolve(name);
        if id.is_none() {
            self.notice(op, &format!("there is no character `{name}`"));
        }
        id
    }

    fn path(&self, kind: AssetKind, key: &str) -> Option<String> {
        self.story.project.asset(kind, key).map(str::to_owned)
    }

    /// Plays `key`, or what the player's language has for it at the line
    /// `spoken`.
    fn voice(&mut self, key: &str, character: Option<String>, spoken: Option<usize>) {
        let teller = self.teller();
        let key = spoken.and_then(|op| teller.voice(op)).unwrap_or(key);
        let path = self.path(AssetKind::Voice, key);
        let voice = VoiceView {
            key: key.to_owned(),
            path,
            character,
        };
        let card = voice
            .character
            .as_ref()
            .and_then(|id| self.story.project.cast.get(id));
        let gain = card.map_or(1.0, |card| card.voice_gain);
        self.audio(|| AudioCommand::PlayVoice {
            key: voice.key.clone(),
            path: voice.path.clone(),
            character: voice.character.clone(),
            gain,
        });
        self.session.stage.voice = Some(voice);
    }

    fn backdrop(&mut self, transition: Option<&Animation>, wait: bool) {
        let (name, duration_ms) = animation(transition, "dissolve", default::TRANSITION);
        let mask = transition.and_then(|transition| transition.mask.as_deref());
        let mask = mask.and_then(|key| self.story.project.asset(AssetKind::Mask, key));
        let mask = mask.map(str::to_owned);
        let own = self.story.project.transitions();
        let name = match name.as_ref() {
            RULE if mask.is_none() => "dissolve".to_owned(),
            name if !TRANSITIONS.contains(&name) && !own.contains_key(name) => {
                "dissolve".to_owned()
            }
            _ => name.into_owned(),
        };
        self.cue(|| StageCue::Backdrop {
            transition: name,
            mask,
            duration_ms,
        });
        self.wait(wait, duration_ms);
    }

    fn stage(&mut self, directive: &Directive, op: usize) {
        if matches!(self.staging, Staging::Ignore) {
            return;
        }
        let filled = directive.filled(|path| self.shown(path));
        let directive = filled.as_ref();
        match directive {
            Directive::Bg {
                key,
                description,
                transition,
                wait,
            } => {
                let stage = &mut self.session.stage;
                stage.background = Some(ImageState {
                    key: key.clone(),
                    description: description.clone(),
                });
                stage.cg = None;
                stage.video = None;
                for character in &mut stage.characters {
                    character.behind_cg = false;
                }
                for prop in &mut stage.props {
                    prop.behind_cg = false;
                }
                self.backdrop(transition.as_ref(), *wait);
            }
            Directive::Cg {
                key,
                description,
                transition,
                unlock,
                wait,
            } => {
                let stage = &mut self.session.stage;
                stage.cg = Some(ImageState {
                    key: key.clone(),
                    description: description.clone(),
                });
                stage.video = None;
                for character in &mut stage.characters {
                    character.behind_cg = true;
                }
                for prop in &mut stage.props {
                    prop.behind_cg = true;
                }
                if *unlock != Some(false) {
                    self.persistent.unlocked_cgs.insert(key.clone());
                }
                self.backdrop(transition.as_ref(), *wait);
            }
            Directive::Video { key, .. } => {
                self.session.stage.video = Some(VideoState { key: key.clone() });
            }
            Directive::Show {
                character, wait, ..
            } => {
                if let Some(id) = self.known(character, op) {
                    let duration = self.show(id, directive);
                    self.wait(*wait, duration);
                }
            }
            Directive::Move {
                character,
                at,
                scale,
                look,
                duration_ms,
                ease,
                wait,
            } => {
                let Some(id) = self.known(character, op) else {
                    return;
                };
                let Some(character) = on_stage(&mut self.session.stage, &id) else {
                    return self.notice(op, &format!("`{id}` is not on stage"));
                };
                character.at = at.or(character.at);
                character.scale = scale.unwrap_or(character.scale);
                apply(&mut character.look, look);
                let duration_ms = duration_ms.unwrap_or(default::MOVE);
                let ease = ease.clone().unwrap_or_else(|| "ease_in_out".to_owned());
                self.cue(|| StageCue::Move {
                    character: id,
                    duration_ms,
                    ease,
                });
                self.wait(*wait, duration_ms);
            }
            Directive::Hide {
                character,
                exit,
                wait,
            } => {
                let leaving = match character {
                    None => self
                        .session
                        .stage
                        .characters
                        .iter()
                        .map(|c| c.id.clone())
                        .collect(),
                    Some(name) => self.known(name, op).into_iter().collect::<Vec<_>>(),
                };
                let duration = self.hide(&leaving, exit.as_ref());
                self.wait(*wait, duration);
            }
            Directive::Prop {
                key, clear, wait, ..
            } => {
                let duration = match key {
                    Some(key) if !clear => self.prop(key, directive),
                    key => self.clear_props(key.as_deref(), directive, op),
                };
                self.wait(*wait, duration);
            }
            Directive::Animate {
                on,
                animation,
                wait,
            } => {
                let duration = self.animate(on, animation.as_deref(), op);
                self.wait(*wait, duration);
            }
            Directive::Camera {
                zoom,
                pan,
                roll,
                shake,
                duration_ms,
                reset,
                wait,
            } => {
                let camera = &mut self.session.stage.camera;
                let before = *camera;
                if *reset {
                    *camera = Camera::default();
                    self.session.stage.camera_animation = None;
                }
                let camera = &mut self.session.stage.camera;
                camera.zoom = zoom.unwrap_or(camera.zoom);
                (camera.x, camera.y) = pan.unwrap_or((camera.x, camera.y));
                camera.roll = roll.unwrap_or(camera.roll);
                let moved = *camera != before;
                let mut longest = 0;
                if moved {
                    let duration_ms = duration_ms.unwrap_or(default::CAMERA);
                    longest = duration_ms;
                    self.cue(|| StageCue::Camera { duration_ms });
                }
                if let Some((intensity, shake)) = *shake {
                    let duration_ms = shake.or(*duration_ms).unwrap_or(default::SHAKE);
                    longest = longest.max(duration_ms);
                    self.cue(|| StageCue::Shake {
                        intensity,
                        duration_ms,
                    });
                }
                self.wait(*wait, longest);
            }
            Directive::Fx {
                effect,
                intensity,
                duration_ms,
                clear,
                on,
            } => {
                let on = match on {
                    None => None,
                    Some(on) => match self.sprite(on, op) {
                        Some(id) => Some(id),
                        None => return,
                    },
                };
                self.effect(on, effect, intensity.unwrap_or(1.0), *duration_ms, *clear);
            }
            Directive::Hud { visible } => self.session.stage.hud = *visible,
            Directive::Mode { mode, own } => {
                let own = own
                    .as_ref()
                    .map(|name| self.known(name, op).unwrap_or_else(|| name.clone()));
                let stage = &mut self.session.stage;
                // Only `nvl` goes on with a page, and only with one of its own.
                if *mode != ModeChange::Nvl || stage.mode != DialogueMode::Nvl {
                    stage.page.clear();
                }
                stage.mode = mode.mode();
                stage.own = own;
            }
            Directive::Voice { key, character } => {
                let character = character.as_ref().and_then(|name| self.known(name, op));
                let spoken = spoken_after(&self.story.program, op);
                self.voice(key, character, spoken);
            }
            Directive::Bgm { .. }
            | Directive::Bgs { .. }
            | Directive::Se { .. }
            | Directive::Stop { .. } => self.sound(directive),
            Directive::Wait { .. }
            | Directive::Set { .. }
            | Directive::Local { .. }
            | Directive::Random { .. }
            | Directive::Jump(_)
            | Directive::Call(_)
            | Directive::CallLabel(_)
            | Directive::Custom(_)
            | Directive::Ending { .. }
            | Directive::Return { .. } => {}
        }
    }

    /// The id of a character or a prop that is on stage.
    fn sprite(&mut self, on: &Subject, op: usize) -> Option<String> {
        let id = match on {
            Subject::Character(name) => self.known(name, op)?,
            Subject::Prop(key) => prop_id(key),
            Subject::Camera => return None,
        };
        if look_of(&mut self.session.stage, &id).is_none() {
            self.notice(op, &format!("`{on}` is not on stage"));
            return None;
        }
        Some(id)
    }

    /// `@animate`; returns how long it takes. One that repeats takes no time.
    fn animate(&mut self, on: &Subject, name: Option<&str>, op: usize) -> u32 {
        let story = self.story;
        let animation = name.map(|name| story.project.animations().get(name).ok_or(name));
        let animation = match animation.transpose() {
            Ok(animation) => animation,
            Err(name) => {
                self.notice(op, &format!("there is no animation `{name}`"));
                return 0;
            }
        };
        let id = match on {
            Subject::Camera => None,
            on => match self.sprite(on, op) {
                Some(id) => Some(id),
                None => return 0,
            },
        };
        let once = animation.filter(|animation| !animation.looped);
        let Some(once) = once else {
            let repeats = name.map(str::to_owned);
            let stage = &mut self.session.stage;
            match &id {
                None => stage.camera_animation = repeats,
                Some(id) => {
                    if let Some(look) = look_of(stage, id) {
                        look.animation = repeats;
                    }
                }
            }
            return 0;
        };
        let rest = once.rest();
        let before = match &id {
            None => {
                let camera = &mut self.session.stage.camera;
                camera.x = tidy(camera.x + rest.x);
                camera.y = tidy(camera.y + rest.y);
                camera.zoom = tidy(camera.zoom * rest.scale);
                camera.roll = tidy(camera.roll + rest.rotate);
                LookState::default()
            }
            Some(id) => self.leave(id, rest),
        };
        self.cue(|| StageCue::Animate {
            on: id.unwrap_or_else(|| "camera".to_owned()),
            keyframes: against_its_end(once, &before),
        });
        once.duration_ms
    }

    /// Leaves the character or the prop `id` where an animation ends; returns
    /// how it was drawn before.
    fn leave(&mut self, id: &str, rest: Rest) -> LookState {
        let moved = (rest.x, rest.y) != (0.0, 0.0);
        // Where the formation has put them is known only with all of them.
        let place = moved.then(|| snapshot(&self.story.project, &self.session.stage));
        let place = place.and_then(|stage| {
            let mut sprites = stage.sprites();
            let sprite = sprites.find(|sprite| sprite.id == *id)?;
            Some(Placement::Point(
                tidy(sprite.x + rest.x),
                tidy(sprite.y + rest.y),
            ))
        });
        let stage = &mut self.session.stage;
        if let Some(character) = on_stage(stage, id) {
            character.at = place.or(character.at);
            character.scale = tidy(character.scale * rest.scale);
        } else if let Some(prop) = stage
            .props
            .iter_mut()
            .find(|prop| prop_id(&prop.key) == *id)
        {
            prop.at = place.unwrap_or(prop.at);
            prop.size = tidy(prop.size * rest.scale);
        }
        let Some(look) = look_of(stage, id) else {
            return LookState::default();
        };
        let before = look.clone();
        look.rotate = tidy(look.rotate + rest.rotate);
        look.opacity = tidy(look.opacity * rest.opacity);
        let tint = look.tint.unwrap_or(Tint::NONE).over(rest.tint);
        look.tint = (tint != Tint::NONE).then_some(tint);
        before
    }

    /// `@show`; returns how long the entrance takes.
    fn show(&mut self, id: String, directive: &Directive) -> u32 {
        let Directive::Show {
            expression,
            outfit,
            pose,
            at,
            scale,
            flip,
            z,
            look,
            enter,
            ..
        } = directive
        else {
            return 0;
        };
        let card = self.story.project.cast.get(&id);
        let stage = &mut self.session.stage;
        let entering = on_stage(stage, &id).is_none_or(|character| character.behind_cg);
        if on_stage(stage, &id).is_none() {
            let expression = card
                .and_then(|card| card.default_expression())
                .unwrap_or("normal");
            stage.characters.push(CharacterState {
                id: id.clone(),
                expression: expression.to_owned(),
                pose: None,
                at: None,
                scale: 1.0,
                flip: false,
                z: 0,
                behind_cg: false,
                look: LookState::default(),
            });
        }
        if let Some(outfit) = outfit {
            stage.outfits.insert(id.clone(), outfit.clone());
        }
        if let Some(character) = on_stage(stage, &id) {
            character.behind_cg = false;
            character.pose = pose.clone().or(character.pose.take());
            if let Some(expression) = expression {
                character.expression.clone_from(expression);
            }
            character.at = at.or(character.at);
            character.scale = scale.unwrap_or(character.scale);
            character.flip = flip.unwrap_or(character.flip);
            character.z = z.unwrap_or(character.z);
            apply(&mut character.look, look);
        }
        if !entering && enter.is_none() {
            return 0;
        }
        let (animation, duration_ms) = animation(enter.as_ref(), "fade", default::ENTER);
        let animation = animation.into_owned();
        self.cue(|| StageCue::Enter {
            character: id,
            animation,
            duration_ms,
        });
        duration_ms
    }

    /// `@hide`; returns how long the exit takes.
    fn hide(&mut self, leaving: &[String], exit: Option<&Animation>) -> u32 {
        let (animation, duration_ms) = animation(exit, "fade", default::EXIT);
        let mut visible = Vec::new();
        if matches!(self.staging, Staging::Record(_)) {
            visible = snapshot(&self.story.project, &self.session.stage).characters;
            visible.retain(|character| leaving.contains(&character.id));
        }
        let stage = &mut self.session.stage;
        stage
            .characters
            .retain(|character| !leaving.contains(&character.id));
        if stage
            .focus
            .as_ref()
            .is_some_and(|focus| leaving.contains(focus))
        {
            stage.focus = None;
        }
        for character in visible {
            let animation = animation.clone().into_owned();
            let character = Box::new(character);
            self.cue(|| StageCue::Exit {
                character,
                animation,
                duration_ms,
            });
        }
        duration_ms
    }

    /// `@prop` that places one; returns how long that takes.
    fn prop(&mut self, key: &str, directive: &Directive) -> u32 {
        let Directive::Prop {
            description,
            at,
            size,
            flip,
            z,
            look,
            enter,
            duration_ms,
            ease,
            ..
        } = directive
        else {
            return 0;
        };
        let props = &mut self.session.stage.props;
        let found = props.iter().position(|prop| prop.key == key);
        let entering = found.is_none_or(|i| props[i].behind_cg);
        let i = found.unwrap_or_else(|| {
            props.push(PropState {
                key: key.to_owned(),
                description: None,
                at: PROP_PLACE,
                size: PROP_SIZE,
                flip: false,
                z: 0,
                behind_cg: false,
                look: LookState::default(),
            });
            props.len() - 1
        });
        let prop = &mut props[i];
        let before = (prop.at, prop.size, prop.look.clone());
        prop.behind_cg = false;
        if description.is_some() {
            prop.description.clone_from(description);
        }
        prop.at = at.unwrap_or(prop.at);
        prop.size = size.unwrap_or(prop.size);
        prop.flip = flip.unwrap_or(prop.flip);
        prop.z = z.unwrap_or(prop.z);
        apply(&mut prop.look, look);
        let moved = (prop.at, prop.size, &prop.look) != (before.0, before.1, &before.2);

        let mut longest = 0;
        if moved && !entering {
            longest = duration_ms.unwrap_or(default::MOVE);
            self.cue(|| StageCue::Move {
                character: prop_id(key),
                duration_ms: longest,
                ease: ease.clone().unwrap_or_else(|| "ease_in_out".to_owned()),
            });
        }
        if entering || enter.is_some() {
            let (animation, duration_ms) = animation(enter.as_ref(), "fade", default::ENTER);
            longest = longest.max(duration_ms);
            self.cue(|| StageCue::Enter {
                character: prop_id(key),
                animation: animation.into_owned(),
                duration_ms,
            });
        }
        longest
    }

    /// `@prop ... clear`, of one or of all; returns how long the exit takes.
    fn clear_props(&mut self, key: Option<&str>, directive: &Directive, op: usize) -> u32 {
        let Directive::Prop { exit, .. } = directive else {
            return 0;
        };
        let (animation, duration_ms) = animation(exit.as_ref(), "fade", default::EXIT);
        let leaves = |known: &str| key.is_none_or(|key| key == known);
        if let Some(key) = key
            && !self.session.stage.props.iter().any(|prop| prop.key == key)
        {
            self.notice(op, &format!("the prop `{key}` is not on stage"));
            return 0;
        }
        let mut visible = Vec::new();
        if matches!(self.staging, Staging::Record(_)) {
            visible = snapshot(&self.story.project, &self.session.stage).props;
            visible.retain(|prop| leaves(&prop.name));
        }
        let props = &mut self.session.stage.props;
        let before = props.len();
        props.retain(|prop| !leaves(&prop.key));
        if props.len() == before {
            return 0;
        }
        for prop in visible {
            let animation = animation.clone().into_owned();
            self.cue(|| StageCue::Exit {
                character: Box::new(prop),
                animation,
                duration_ms,
            });
        }
        duration_ms
    }

    /// `@fx`, on the whole stage or on one that is there.
    fn effect(
        &mut self,
        on: Option<String>,
        effect: &str,
        intensity: f64,
        duration_ms: Option<u32>,
        clear: bool,
    ) {
        let name = effect.to_owned();
        let stage = &mut self.session.stage;
        let effects = match &on {
            None => &mut stage.effects,
            Some(id) => match look_of(stage, id) {
                Some(look) => &mut look.effects,
                None => return,
            },
        };
        // A flash is over by itself, and so is a glitch of a given length.
        let burst = effect == "flash" || (effect == "glitch" && duration_ms.is_some());
        let duration_ms = duration_ms.unwrap_or(default::EFFECT);
        if clear {
            if effects.remove(effect).is_some() {
                self.cue(|| StageCue::Effect {
                    name,
                    on,
                    duration_ms,
                });
            }
        } else if burst {
            self.cue(|| StageCue::Burst {
                name,
                on,
                intensity,
                duration_ms,
            });
        } else {
            effects.insert(name.clone(), intensity);
            self.cue(|| StageCue::Effect {
                name,
                on,
                duration_ms,
            });
        }
    }

    fn sound(&mut self, directive: &Directive) {
        match directive {
            Directive::Bgm {
                key,
                next,
                fade_ms,
                volume,
                tone,
                loop_start,
                loop_end,
            } => {
                let bgm = Bgm {
                    key: key.clone(),
                    path: self.path(AssetKind::Bgm, key),
                    volume: volume.unwrap_or(1.0),
                    loop_start: *loop_start,
                    loop_end: *loop_end,
                    tone: *tone,
                    next: next.as_ref().map(|key| NextBgm {
                        key: key.clone(),
                        path: self.path(AssetKind::Bgm, key),
                    }),
                };
                let before = self.session.stage.bgm.replace(bgm.clone());
                let default = if before.is_some() {
                    default::CROSSFADE
                } else {
                    0
                };
                let heard = [Some(key), next.as_ref()].into_iter().flatten();
                self.persistent.heard_bgm.extend(heard.cloned());
                self.audio(|| play_bgm(&bgm, fade_ms.unwrap_or(default)));
            }
            Directive::Bgs {
                id,
                key,
                fade_ms,
                volume,
                tone,
            } => {
                let bgs = Bgs {
                    key: key.clone(),
                    path: self.path(AssetKind::Bgs, key),
                    volume: volume.unwrap_or(1.0),
                    tone: *tone,
                };
                self.session.stage.bgs.insert(id.clone(), bgs.clone());
                self.audio(|| play_bgs(id, &bgs, fade_ms.unwrap_or(default::CROSSFADE)));
            }
            Directive::Se {
                key,
                volume,
                rate,
                tone,
                looped,
                fade_ms,
            } => {
                let se = SeLoop {
                    path: self.path(AssetKind::Se, key),
                    volume: volume.unwrap_or(1.0),
                    rate: rate.unwrap_or(1.0),
                    tone: *tone,
                };
                if *looped {
                    self.session.stage.se.insert(key.clone(), se.clone());
                    self.audio(|| play_se(key, &se, fade_ms.unwrap_or(0)));
                    return;
                }
                self.audio(|| AudioCommand::PlaySe {
                    key: key.clone(),
                    path: se.path,
                    volume: se.volume,
                    rate: se.rate,
                    tone: se.tone,
                    repeat: None,
                });
            }
            Directive::Stop { target, fade_ms } => {
                let fade_ms = fade_ms.unwrap_or(default::STOP);
                let stage = &mut self.session.stage;
                let command = match target {
                    StopTarget::Bgm => {
                        stage.bgm = None;
                        AudioCommand::StopBgm { fade_ms }
                    }
                    StopTarget::Bgs(id) => {
                        stage
                            .bgs
                            .retain(|name, _| id.as_ref().is_some_and(|id| id != name));
                        AudioCommand::StopBgs {
                            id: id.clone(),
                            fade_ms,
                        }
                    }
                    StopTarget::Se(key) => {
                        let stays = |known: &String| key.as_ref().is_some_and(|key| key != known);
                        stage.se.retain(|known, _| stays(known));
                        AudioCommand::StopSe {
                            key: key.clone(),
                            fade_ms,
                        }
                    }
                    StopTarget::Voice => {
                        stage.voice = None;
                        AudioCommand::StopVoice { fade_ms }
                    }
                    StopTarget::All => {
                        stage.bgm = None;
                        stage.bgs.clear();
                        stage.se.clear();
                        stage.voice = None;
                        AudioCommand::StopAll { fade_ms }
                    }
                };
                self.audio(|| command);
            }
            _ => {}
        }
    }
}

#[allow(
    clippy::large_enum_variant,
    reason = "moved once per beat, never stored"
)]
enum Entered {
    Beat(Beat),
    /// The beat has nothing to stop for; the story goes on at this op.
    Passed(usize),
}

pub(crate) fn lookup<'v>(
    session: &'v Session,
    persistent: &'v PersistentStore,
    path: &str,
) -> Option<&'v Value> {
    if let Some(name) = path.strip_prefix(PERSISTENT_PREFIX) {
        return persistent.vars.get(name);
    }
    match path.strip_prefix(LOCAL_PREFIX) {
        Some(name) => session.locals.get(name),
        None => session.vars.get(path),
    }
}

/// The text of `{{path}}` in a line.
pub(crate) fn shown(session: &Session, persistent: &PersistentStore, path: &str) -> String {
    lookup(session, persistent, path)
        .map_or_else(|| format!("{{{{{path}}}}}"), |value| value.to_string())
}

fn on_stage<'s>(stage: &'s mut StageState, id: &str) -> Option<&'s mut CharacterState> {
    stage
        .characters
        .iter_mut()
        .find(|character| character.id == id)
}

/// How the character or the prop `id` is drawn.
fn look_of<'s>(stage: &'s mut StageState, id: &str) -> Option<&'s mut LookState> {
    let props = stage.props.iter_mut().find(|prop| prop_id(&prop.key) == id);
    if let Some(prop) = props {
        return Some(&mut prop.look);
    }
    let mut characters = stage.characters.iter_mut();
    let character = characters.find(|character| character.id == id)?;
    Some(&mut character.look)
}

/// Changes what a directive says of how something is drawn.
fn apply(state: &mut LookState, look: &Look) {
    state.rotate = look.rotate.unwrap_or(state.rotate);
    state.opacity = look.opacity.unwrap_or(state.opacity);
    if let Some(tint) = &look.tint {
        // What is no color is none, which is what `none` is.
        state.tint = Tint::parse(tint).filter(|tint| *tint != Tint::NONE);
    }
    if let Some(blend) = &look.blend {
        state.blend = Blend::named(blend);
    }
}

/// A number as a script could have it: sums of fractions have long tails.
fn tidy(number: f64) -> f64 {
    (number * 1e6).round() / 1e6
}

/// An animation that plays once, as a [`StageCue::Animate`] has it.
fn against_its_end(animation: &Keyframes, before: &LookState) -> Keyframes {
    fn each<T: Copy>(track: &[Key<T>], value: impl Fn(T) -> T) -> Vec<Key<T>> {
        let key = |key: &Key<T>| Key {
            at: key.at,
            value: value(key.value),
            ease: key.ease.clone(),
        };
        track.iter().map(key).collect()
    }
    let rest = animation.rest();
    let tint = before.tint.unwrap_or(Tint::NONE);
    Keyframes {
        duration_ms: animation.duration_ms,
        looped: false,
        x: each(&animation.x, |x| tidy(x - rest.x)),
        y: each(&animation.y, |y| tidy(y - rest.y)),
        scale: each(&animation.scale, |scale| tidy(scale / rest.scale)),
        rotate: each(&animation.rotate, |angle| tidy(angle - rest.rotate)),
        opacity: each(&animation.opacity, |opacity| tidy(opacity * before.opacity)),
        tint: each(&animation.tint, |color| tint.over(color)),
    }
}

/// The name and duration of an animation; `none` takes no time.
fn animation<'n>(
    given: Option<&'n Animation>,
    name: &'n str,
    duration_ms: u32,
) -> (Cow<'n, str>, u32) {
    match given {
        Some(given) if given.name == "none" => (Cow::Borrowed("none"), 0),
        Some(given) => (
            Cow::Borrowed(given.name.as_str()),
            given.duration_ms.unwrap_or(duration_ms),
        ),
        None => (Cow::Borrowed(name), duration_ms),
    }
}
