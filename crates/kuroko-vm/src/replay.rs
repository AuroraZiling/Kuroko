//! Scenes that can be read again from the gallery.
//!
//! A replay is a story of its own: the labels it goes through, compiled so that
//! it is over where the player would leave them. So it plays, goes back and is
//! playtested like any other, and the playthrough it comes from knows nothing
//! of it.

use std::{collections::BTreeSet, sync::Arc};

use kuroko_project::{Flowchart, NodeId, Replay};

use serde::Serialize;

use crate::{
    audio::restore,
    compile::{Op, Program},
    map::MapPicture,
    persistent::PersistentStore,
    story::Story,
    view::Transition,
    vm::Vm,
};

/// A scene that the gallery plays again. One that is not open yet tells
/// nothing of itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayView {
    /// Its title.
    pub title: Option<String>,
    /// What is behind everyone where it starts.
    pub picture: Option<MapPicture>,
    /// Whether the player has read it to its end.
    pub open: bool,
}

/// The labels a replay goes through.
#[derive(Debug)]
pub(crate) struct Within {
    parts: BTreeSet<NodeId>,
    last: NodeId,
}

impl Within {
    pub(crate) fn has(&self, label: &NodeId) -> bool {
        self.parts.contains(label)
    }

    /// Whether the replay is over where the story goes from one label to
    /// another. In those it calls the story goes as always.
    pub(crate) fn ends(&self, from: &NodeId, to: &NodeId) -> bool {
        self.has(from) && (!self.has(to) || (*from == self.last && *to != self.last))
    }
}

/// When a [`Replay`] opens.
#[derive(Debug)]
pub(crate) struct Unlock {
    /// What the profile remembers it by.
    pub(crate) id: String,
    /// The beats it can begin with; none when its first label has none.
    first: Vec<usize>,
    /// The beats after which it can be over.
    last: Vec<usize>,
}

impl Story {
    /// The replay at this place of the manifest's, as a story that starts and
    /// ends with it. `None` when no way leads to its end.
    pub fn replay(&self, replay: usize) -> Option<Self> {
        let replay = self.project.manifest.replays.get(replay)?;
        let (first, last) = (replay.start(), replay.end());
        let parts = self.graph.between(&first, &last);
        if parts.is_empty() {
            return None;
        }
        let mut project = self.project.clone();
        let manifest = &mut project.manifest;
        (manifest.entry_scene, manifest.entry_label) = (first.scene, first.label);
        for (name, value) in &replay.variables {
            if let Some(declared) = manifest.variables.get_mut(name) {
                declared.default = value.clone();
            }
        }
        manifest.flowchart = Flowchart::default();
        manifest.replays.clear();
        let within = Within { parts, last };
        Some(Self::compiled(project, Some(&within)))
    }

    /// When each of the manifest's replays opens.
    pub(crate) fn unlocks(&self) -> &[Unlock] {
        self.unlocks.get_or_init(|| {
            let replays = self.project.manifest.replays.iter();
            replays.map(|replay| self.unlock(replay)).collect()
        })
    }

    fn unlock(&self, replay: &Replay) -> Unlock {
        let beats = |label: &NodeId| -> Vec<usize> {
            let Program { beats, scenes, .. } = &self.program;
            let own = beats
                .iter()
                .filter(|beat| scenes[beat.scene] == label.scene && beat.label == label.label);
            own.map(|beat| beat.op).collect()
        };
        let (first, last) = (replay.start(), replay.end());
        let closing = beats(&last)
            .into_iter()
            .filter(|beat| self.leaves_label(*beat));
        Unlock {
            id: format!("{first}..{}", last.label),
            last: closing.collect(),
            first: beats(&first),
        }
    }

    /// Whether the story can go on from `beat` to another label, or be over,
    /// without a beat in between.
    fn leaves_label(&self, beat: usize) -> bool {
        let mut passed = BTreeSet::from([beat]);
        let mut pending = Vec::new();
        self.program
            .successors(beat, &mut |next| pending.push(next));
        while let Some(op) = pending.pop() {
            let over = matches!(
                self.program.ops[op],
                Op::Ending { .. } | Op::Return { .. } | Op::Dangling(_)
            );
            if over || self.program.starts[op] {
                return true;
            }
            if passed.insert(op) && !matches!(self.program.ops[op], Op::Beat { .. }) {
                self.program.successors(op, &mut |next| pending.push(next));
            }
        }
        false
    }

    /// Whether a player with this profile has read the replay at this place of
    /// the manifest's from its first label to its end.
    pub fn replay_opens(&self, replay: usize, profile: &PersistentStore) -> bool {
        let Some(unlock) = self.unlocks().get(replay) else {
            return false;
        };
        let read = |beats: &[usize]| {
            let mut beats = beats.iter();
            beats.any(|beat| {
                let mut keys = self.profile_keys(*beat);
                keys.any(|key| profile.seen_beats.contains(&key))
            })
        };
        let begun = || unlock.first.is_empty() || read(&unlock.first);
        profile.replays.contains(&unlock.id) || (read(&unlock.last) && begun())
    }
}

impl Vm {
    /// The scenes the gallery plays again, in the player's language.
    pub fn replays(&self) -> Vec<ReplayView> {
        let replays = self.story.project.manifest.replays.iter().enumerate();
        let view = |(at, replay): (usize, &Replay)| {
            let open = self.story.replay_opens(at, &self.persistent);
            let start = self.story.graph.node(&replay.start()).filter(|_| open);
            ReplayView {
                title: open.then(|| self.title(&replay.title)),
                picture: start.and_then(|start| self.scenery(start)),
                open,
            }
        };
        replays.map(view).collect()
    }

    /// A playthrough of the replay at this place of the manifest's, for a player
    /// who has read it to its end. It begins with what plays here now, and what
    /// happens in it does not come back.
    pub fn replay(&self, replay: usize) -> Option<Self> {
        if !self.story.replay_opens(replay, &self.persistent) {
            return None;
        }
        let story = self.story.replay(replay)?;
        let mut vm = Self::new(Arc::new(story), self.persistent.for_replay());
        vm.hear(self);
        Some(vm)
    }

    /// Takes over what plays for `other`, for a command that puts this one
    /// somewhere else.
    pub fn hear(&mut self, other: &Self) {
        self.session.stage = other.session.stage.clone();
    }

    /// The beat this playthrough is at, shown at once, after `replay` ran in its
    /// place.
    pub fn come_back(&mut self, replay: &Self) -> Transition {
        let audio = restore(&replay.session.stage, &self.session.stage);
        self.settled(audio)
    }
}

impl PersistentStore {
    /// Remembers the replays that open now that the beat at `op` has been read.
    /// An edited script may no longer know that it was.
    pub(crate) fn open_replays(&mut self, story: &Story, op: usize) {
        for (replay, unlock) in story.unlocks().iter().enumerate() {
            if unlock.last.contains(&op) && story.replay_opens(replay, self) {
                self.replays.insert(unlock.id.clone());
            }
        }
    }

    /// The profile for reading a scene again: what the player knows, without
    /// what it was like where.
    pub(crate) fn for_replay(&self) -> Self {
        Self {
            visits: Default::default(),
            ..self.clone()
        }
    }
}
