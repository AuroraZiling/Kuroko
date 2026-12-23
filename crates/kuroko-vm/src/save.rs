//! Saves.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use kuroko_project::{AssetKind, BeatAnchor, MatchLevel, Project};
use serde::{Deserialize, Serialize};

use crate::{
    error::VmError,
    reduce::Session,
    stage::StageState,
    story::Story,
    text::plain,
    vars::StoryVars,
    view::{Beat, Decision, Transition},
    vm::{Checkpoint, Vm},
};

/// The version of the save format.
pub const SAVE_FORMAT: u32 = 1;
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
}

/// What loading a save gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoadOutcome {
    /// The beat, shown at once.
    #[serde(flatten)]
    pub transition: Transition,
    /// How the beat was found in the script. After
    /// [`LabelStart`](MatchLevel::LabelStart) the player should be told that
    /// the story changed since.
    pub level: MatchLevel,
}

impl SavedBeat {
    fn new(story: &Story, checkpoint: &Checkpoint) -> Self {
        let Session {
            vars,
            stage,
            beats,
            passes,
        } = checkpoint.before.clone();
        let anchor = story.anchor(checkpoint.op);
        Self {
            anchor,
            vars,
            stage,
            beats,
            decisions: checkpoint.decisions,
            passes,
        }
    }

    fn session(&self, project: &Project) -> Session {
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
        Session {
            vars,
            stage,
            beats: self.beats,
            passes: self.passes.clone(),
        }
    }
}

impl Vm {
    /// Saves the current beat. During a pause or a video that is the last
    /// beat before it.
    pub fn save(&self, info: SaveInfo) -> Result<SaveSlot, VmError> {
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
                .skip(earlier.saturating_sub(SAVED_HISTORY))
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
                before: saved.session(project),
                decisions,
            })
        };
        let history: VecDeque<_> = slot.history.iter().filter_map(checkpoint).collect();
        let before = slot.beat.session(project);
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
            level: found.level,
        })
    }
}
