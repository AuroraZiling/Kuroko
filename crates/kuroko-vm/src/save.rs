//! Saves.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use kuroko_project::{AssetKind, BeatAnchor, MatchLevel};
use kuroko_script::{Value, ast::DialogueMode};
use serde::{Deserialize, Serialize};

use crate::{
    compile::Op,
    dice::Dice,
    error::VmError,
    reduce::{Frame, Session},
    stage::StageState,
    story::Story,
    text::plain,
    vars::StoryVars,
    view::{Beat, Decision, Transition},
    vm::{Checkpoint, Vm},
};

/// The version of the save format.
///
/// Version 2 adds the calls that are not over, local values and the state of
/// chance; what a save of version 1 leaves out is as at the start of a game.
pub const SAVE_FORMAT: u32 = 2;
/// How many earlier beats a save holds, for going back right after loading.
const SAVED_HISTORY: usize = 32;
/// How much of the current line a slot shows.
const SUMMARY_LENGTH: usize = 60;

/// What the host knows about a save and the VM does not.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaveInfo {
    /// When it was made, in milliseconds since 1970.
    pub timestamp_ms: u64,
    /// A picture of the stage, as the host names it.
    pub thumbnail: Option<String>,
}

/// A save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveSlot {
    /// [`SAVE_FORMAT`].
    pub format: u32,
    /// The game's id.
    pub game: String,
    /// The game's version when it was made.
    pub game_version: String,
    /// When it was made, in milliseconds since 1970.
    pub timestamp_ms: u64,
    /// The scene's title, as the script has it.
    pub scene_title: String,
    /// The label's title, as the script has it.
    pub label_title: Option<String>,
    /// The beginning of the current line, in the player's language.
    pub summary: String,
    /// A picture of the stage, as the host names it.
    pub thumbnail: Option<String>,
    /// The beat it was made at.
    pub beat: SavedBeat,
    /// The beats before it, oldest first.
    pub history: Vec<SavedBeat>,
    /// What the player decided so far.
    pub decisions: Vec<Decision>,
}

/// A beat with the state it was entered from. A saved `@call` thus starts
/// over cleanly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedBeat {
    /// Where it is in the script.
    pub anchor: BeatAnchor,
    /// The variables.
    pub vars: StoryVars,
    /// The stage.
    pub stage: StageState,
    /// How many beats came before.
    pub beats: u32,
    /// How many of the save's decisions led to it.
    pub decisions: usize,
    /// How often assignments that count once in a playthrough were passed, by
    /// their place.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub passes: BTreeMap<String, u32>,
    /// The calls of labels it is in, the last one first to be over.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<SavedCall>,
    /// The values of its label, without `local.`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locals: BTreeMap<String, Value>,
    /// Where `@random` is.
    #[serde(default)]
    pub dice: Dice,
    /// Whether it is the first of its label that this visit there shows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
    /// Whether somebody who tests the game set a variable on the way there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
}

/// A call of a label that is not over, in terms that survive editing the
/// script.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedCall {
    /// The scene the call is in.
    pub scene: String,
    /// The label the call is in.
    pub label: String,
    /// Its position among the calls of its label.
    pub ordinal: usize,
    /// What it calls: `scene#label`.
    pub target: String,
    /// The values of the label the call is in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locals: BTreeMap<String, Value>,
    /// The mode to go back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<DialogueMode>,
    /// Whether the label the call is in has shown nothing before it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
}

impl SavedCall {
    fn new(story: &Story, frame: &Frame) -> Self {
        let program = &story.program;
        let place = program.calls.iter().find(|place| place.op == frame.call);
        let place = place.expect("a frame is of a call");
        Self {
            scene: program.scenes[place.scene].clone(),
            label: place.label.clone(),
            ordinal: place.ordinal,
            target: format!("{}#{}", place.target.0, place.target.1),
            locals: frame.locals.clone(),
            mode: frame.mode,
            fresh: frame.fresh,
        }
    }

    /// The call in the script as it is now: of its label's the one of the same
    /// label nearest to where it was, else the one in its place.
    fn frame(&self, story: &Story) -> Option<Frame> {
        let program = &story.program;
        let calls = program.calls.iter().filter(|place| {
            place.label == self.label
                && program.scenes[place.scene] == self.scene
                && matches!(program.ops[place.op], Op::Enter { .. })
        });
        let calls: Vec<_> = calls.collect();
        let same = calls.iter().filter(|place| {
            let (scene, label) = &place.target;
            self.target.split_once('#') == Some((scene, label))
        });
        let nearest = same.min_by_key(|place| place.ordinal.abs_diff(self.ordinal));
        let place = nearest.or_else(|| calls.get(self.ordinal).or(calls.last()))?;
        Some(Frame {
            call: place.op,
            locals: self.locals.clone(),
            mode: self.mode,
            fresh: self.fresh,
        })
    }
}

/// What loading a save gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoadOutcome {
    /// The beat, shown at once.
    #[serde(flatten)]
    pub transition: Transition,
    /// How the beat was found in the script. After
    /// [`LabelStart`](MatchLevel::LabelStart) the player should be told that
    /// the story changed since: the beat is gone, or a call it was made in.
    pub level: MatchLevel,
}

impl SavedBeat {
    fn new(story: &Story, checkpoint: &Checkpoint) -> Self {
        let Session {
            vars,
            stage,
            beats,
            passes,
            frames,
            locals,
            dice,
            fresh,
            by_hand,
        } = checkpoint.before.clone();
        let anchor = story.anchor(checkpoint.op);
        Self {
            anchor,
            vars,
            stage,
            beats,
            decisions: checkpoint.decisions,
            passes,
            calls: frames.iter().map(|f| SavedCall::new(story, f)).collect(),
            locals,
            dice,
            fresh,
            by_hand,
        }
    }

    /// The state it holds, and whether every call it was in is still there.
    fn session(&self, story: &Story) -> (Session, bool) {
        let project = &story.project;
        let mut stage = self.stage.clone();
        // Assets may have come or gone since.
        let path = |kind, key: &str| project.asset(kind, key).map(str::to_owned);
        if let Some(bgm) = &mut stage.bgm {
            bgm.path = path(AssetKind::Bgm, &bgm.key);
        }
        for bgs in stage.bgs.values_mut() {
            bgs.path = path(AssetKind::Bgs, &bgs.key);
        }
        stage
            .characters
            .retain(|character| project.cast.get(&character.id).is_some());
        let vars = StoryVars::restored(&project.manifest.variables, &self.vars);
        let frames = self.calls.iter().filter_map(|call| call.frame(story));
        let frames: Vec<_> = frames.collect();
        let whole = frames.len() == self.calls.len();
        let session = Session {
            vars,
            stage,
            beats: self.beats,
            passes: self.passes.clone(),
            frames,
            locals: self.locals.clone(),
            dice: self.dice,
            fresh: self.fresh,
            by_hand: self.by_hand,
        };
        (session, whole)
    }
}

impl Vm {
    /// Saves the current beat. During a pause or a video that is the last
    /// beat before it.
    pub fn save(&self, info: SaveInfo) -> Result<SaveSlot, VmError> {
        self.slot(info, SAVED_HISTORY)
    }

    /// A save with at most `beats` earlier ones to go back to.
    pub(crate) fn slot(&self, info: SaveInfo, beats: usize) -> Result<SaveSlot, VmError> {
        let playing = !matches!(self.view.beat, Beat::Ready | Beat::Ended(_));
        let Some(current) = self.history.back().filter(|_| playing) else {
            let state = self.view.beat.state();
            return Err(VmError::WrongState {
                command: "save",
                state,
            });
        };
        let story = &self.story;
        let manifest = &story.project.manifest;
        let (scene, label, _) = story.beat_at(current.op);
        let line = self.session.stage.last_line.as_ref();
        let teller = self.teller();
        let text = line.map(|line| plain(&teller.page_line(line).runs));
        let text = text.unwrap_or_default();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let earlier = self.history.len() - 1;
        Ok(SaveSlot {
            format: SAVE_FORMAT,
            game: manifest.id.clone(),
            game_version: manifest.version.clone(),
            timestamp_ms: info.timestamp_ms,
            scene_title: scene.title().to_owned(),
            label_title: scene.label(label).and_then(|label| label.title.clone()),
            summary: text.chars().take(SUMMARY_LENGTH).collect(),
            thumbnail: info.thumbnail,
            beat: SavedBeat::new(story, current),
            history: self
                .history
                .iter()
                .take(earlier)
                .skip(earlier.saturating_sub(beats))
                .map(|checkpoint| SavedBeat::new(story, checkpoint))
                .collect(),
            decisions: self.decisions[..current.decisions].to_vec(),
        })
    }

    /// Loads a save, also one made before the script was edited.
    pub fn load(&mut self, slot: &SaveSlot) -> Result<LoadOutcome, VmError> {
        let story = Arc::clone(&self.story);
        let project = &story.project;
        if slot.format > SAVE_FORMAT {
            let message = "it was made by a newer version of the engine";
            return Err(VmError::IncompatibleSave(message.to_owned()));
        }
        if slot.game != project.manifest.id {
            return Err(VmError::IncompatibleSave(format!(
                "it belongs to `{}`",
                slot.game
            )));
        }
        let anchor = &slot.beat.anchor;
        let gone = || VmError::UnknownAnchor(format!("{}#{}", anchor.scene, anchor.label));
        let found = project.find_beat(anchor).ok_or_else(gone)?;
        let op = match found.ordinal {
            Some(ordinal) => story.program.beat(&found.scene, &found.label, ordinal),
            None => story.program.label(&found.scene, &found.label),
        };
        let op = op.ok_or_else(gone)?;
        let checkpoint = |saved: &SavedBeat| {
            let found = project.find_beat(&saved.anchor)?;
            let op = story
                .program
                .beat(&found.scene, &found.label, found.ordinal?)?;
            let decisions = saved.decisions.min(slot.decisions.len());
            Some(Checkpoint {
                op,
                before: saved.session(&story).0,
                decisions,
            })
        };
        let history: VecDeque<_> = slot.history.iter().filter_map(checkpoint).collect();
        let (before, whole) = slot.beat.session(&story);
        // What the save has passed was counted when it was.
        let passes = before.passes.clone();
        let counted = std::mem::replace(&mut self.persistent.counted, passes);
        let settled = self.settle(op, before, history, slot.decisions.clone());
        if settled.is_err() {
            self.persistent.counted = counted;
        }
        let transition = settled?;
        Ok(LoadOutcome {
            transition,
            // Without a call, the story ends where it would have gone back.
            level: match whole {
                true => found.level,
                false => MatchLevel::LabelStart,
            },
        })
    }
}
