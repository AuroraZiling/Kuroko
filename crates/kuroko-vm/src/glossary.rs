//! The words of the story that the player can look up.

use kuroko_project::GlossaryEntry;
use serde::Serialize;

use crate::{
    reduce::shown,
    text::{TextRun, flatten},
    vm::Vm,
};

/// An entry of the glossary, in the player's language.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EntryView {
    /// What scripts and [`TextRun::term`] call it.
    pub key: String,
    /// Its title.
    pub title: String,
    /// What it says; nothing while it is still to be written.
    pub paragraphs: Vec<Vec<TextRun>>,
}

impl Vm {
    /// The entry `key`. One that is not there has its key as its title, and
    /// says nothing.
    pub fn term(&self, key: &str) -> EntryView {
        let project = &self.story.project;
        let Some(entry) = project.term(key) else {
            return EntryView {
                key: key.to_owned(),
                title: key.to_owned(),
                paragraphs: Vec::new(),
            };
        };
        let text = self.teller().entry(key).unwrap_or(&entry.text);
        let paragraphs = GlossaryEntry::paragraphs(text, &project.shorthands);
        let value = |path: &str| shown(&self.session, &self.persistent, path);
        let paragraphs = paragraphs.iter();
        let paragraphs = paragraphs.map(|text| flatten(text, &mut |path| value(path)).runs);
        EntryView {
            key: key.to_owned(),
            title: self.title(&entry.title),
            paragraphs: paragraphs.collect(),
        }
    }

    /// The entries of the words the player has met, in any playthrough, by
    /// title.
    pub fn glossary(&self) -> Vec<EntryView> {
        let entries = self.story.project.glossary.iter();
        let met = entries.filter(|entry| self.persistent.seen_terms.contains(&entry.key));
        let mut met: Vec<_> = met.map(|entry| self.term(&entry.key)).collect();
        met.sort_by(|a, b| a.title.cmp(&b.title));
        met
    }
}
