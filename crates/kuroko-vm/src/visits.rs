//! What it was like at the last visit to each label, for going back there.

use kuroko_project::NodeId;
use serde::{Deserialize, Serialize};

use crate::{
    save::{SAVE_FORMAT, SaveInfo, SaveSlot},
    vars::StoryVars,
    vm::Vm,
};

/// The state at the last visit to each label, as saves without the beats
/// before. It is no part of a playthrough: going back does not change it.
///
/// Each has only the variables that are not as in the first, for there may be
/// thousands of them and hundreds of labels.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Visits {
    /// The variables that the others are told from.
    vars: StoryVars,
    /// By the time they were made, the oldest first.
    made: Vec<SaveSlot>,
    /// Goes up with every visit.
    #[serde(skip)]
    changes: u32,
}

impl Visits {
    /// Reads what [`serde_json`] wrote of them. `None` when it is damaged or a
    /// newer version made it.
    pub fn read(text: &[u8]) -> Option<Self> {
        let visits: Self = serde_json::from_slice(text).ok()?;
        let known = visits.made.iter().all(|visit| visit.format <= SAVE_FORMAT);
        known.then_some(visits)
    }

    /// How many labels there are.
    pub fn len(&self) -> usize {
        self.made.len()
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.made.is_empty()
    }

    /// How many visits there have been since these were read: whether there is
    /// anything new to keep.
    pub fn changes(&self) -> u32 {
        self.changes
    }

    /// Forgets the oldest ones, so that `count` are left.
    pub fn keep_newest(&mut self, count: usize) {
        self.made.drain(..self.made.len().saturating_sub(count));
    }

    /// The labels.
    pub(crate) fn labels(&self) -> impl Iterator<Item = (NodeId, &SaveSlot)> {
        self.made.iter().map(|visit| (label(visit), visit))
    }

    /// Takes a visit in the place of the last one to the same label.
    fn record(&mut self, mut visit: SaveSlot) {
        let place = label(&visit);
        self.made.retain(|made| label(made) != place);
        if self.made.is_empty() {
            self.vars = visit.beat.vars.clone();
        }
        let same = &self.vars.0;
        let vars = &mut visit.beat.vars.0;
        vars.retain(|name, value| same.get(name) != Some(value));
        self.made.push(visit);
        self.changes += 1;
    }

    /// The last visit to `place`, as a save.
    fn get(&self, place: &NodeId) -> Option<SaveSlot> {
        let mut visit = self.made.iter().find(|made| label(made) == *place)?.clone();
        for (name, value) in &self.vars.0 {
            let vars = &mut visit.beat.vars.0;
            vars.entry(name.clone()).or_insert_with(|| value.clone());
        }
        Some(visit)
    }
}

fn label(visit: &SaveSlot) -> NodeId {
    let anchor = &visit.beat.anchor;
    NodeId::new(&anchor.scene, &anchor.label)
}

impl Vm {
    /// Remembers the current beat as the last visit to its label.
    pub(crate) fn mark_visit(&mut self) {
        if let Ok(visit) = self.slot(SaveInfo::default(), 0) {
            self.persistent.visits.record(visit);
        }
    }

    /// The state at the last visit to `label`, as a save made there.
    pub fn visit(&self, label: &NodeId) -> Option<SaveSlot> {
        self.persistent.visits.get(label)
    }
}
