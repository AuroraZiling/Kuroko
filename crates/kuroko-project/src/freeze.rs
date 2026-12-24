//! Writing frozen beat ids into a script.

use std::collections::BTreeSet;

use kuroko_script::{
    Shorthands,
    ast::{Block, BlockKind},
    parse_scene_with,
};

use crate::project::Project;

/// A script with an id on every beat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenScene {
    /// The new text; everything but the added lines is as it was.
    pub source: String,
    /// The ids that were added, in order.
    pub added: Vec<String>,
}

impl Project {
    /// The scenes that lack ids, by their files, with the ids they need: see
    /// [`freeze_ids`].
    pub fn freeze_ids(&self) -> Vec<(String, FrozenScene)> {
        let mut taken: BTreeSet<String> = self
            .scenes()
            .flat_map(|scene| scene.beats())
            .flat_map(|label| &label.beats)
            .filter_map(|beat| beat.id.clone())
            .collect();
        let mut changed = Vec::new();
        for scene in self.scenes() {
            let frozen = freeze_ids(&scene.id, &scene.source, &taken, &self.shorthands);
            if !frozen.added.is_empty() {
                taken.extend(frozen.added.iter().cloned());
                changed.push((scene.file.clone(), frozen));
            }
        }
        changed
    }
}

/// Writes `<!-- @id <scene>_<NNN> -->` above every beat of `source` that has
/// no id yet. `taken` holds the ids used elsewhere in the project, and
/// `shorthands` the project's own directives. Existing
/// ids never change, and new numbers go on after the highest one, so ids
/// handed to translators and voice actors stay valid.
pub fn freeze_ids(
    scene_id: &str,
    source: &str,
    taken: &BTreeSet<String>,
    shorthands: &Shorthands,
) -> FrozenScene {
    let ast = parse_scene_with("", source, shorthands).ast;
    let mut starts = Vec::new();
    let mut existing = BTreeSet::new();
    for label in &ast.labels {
        collect(&label.body, &mut starts, &mut existing);
    }
    let mut number = existing
        .iter()
        .chain(taken)
        .filter_map(|id| {
            id.strip_prefix(scene_id)?
                .strip_prefix('_')?
                .parse::<u32>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut frozen = FrozenScene {
        source: String::with_capacity(source.len()),
        added: Vec::new(),
    };
    let mut copied = 0;
    for start in starts {
        let line = source[..start].rfind('\n').map_or(0, |newline| newline + 1);
        let indent = &source[line..start];
        number += 1;
        let id = format!("{scene_id}_{number:03}");
        frozen.source.push_str(&source[copied..line]);
        frozen
            .source
            .push_str(&format!("{indent}<!-- @id {id} -->{newline}"));
        frozen.added.push(id);
        copied = line;
    }
    frozen.source.push_str(&source[copied..]);
    frozen
}

fn collect(blocks: &[Block], starts: &mut Vec<usize>, existing: &mut BTreeSet<String>) {
    for block in blocks {
        match &block.id {
            Some(id) => {
                existing.insert(id.id.clone());
            }
            None if block.is_beat() => starts.push(block.span.start),
            None => {}
        }
        if let BlockKind::If(block) = &block.kind {
            for branch in &block.branches {
                collect(&branch.body, starts, existing);
            }
        }
    }
}
