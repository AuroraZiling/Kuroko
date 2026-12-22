//! Which files the story needs next.

use std::collections::{BTreeSet, VecDeque};

use kuroko_project::AssetKind;
use kuroko_script::ast::Directive;

use crate::{
    compile::{Op, StopOp},
    story::Story,
    vm::Vm,
};

/// How many ops ahead files are looked for, on all ways together.
const HORIZON: usize = 120;

impl Vm {
    /// The files the next beats use, whichever way the story goes, nearest
    /// first. Hosts load them ahead of time, so that a transition finds its
    /// images; the list is a hint and may leave files out.
    pub fn upcoming_assets(&self) -> Vec<String> {
        let story = &self.story;
        let start = match self.at {
            Some(op) => Some(op),
            None => {
                let manifest = &story.project.manifest;
                story
                    .program
                    .label(&manifest.entry_scene, &manifest.entry_label)
            }
        };
        let mut found = Files {
            story,
            paths: Vec::new(),
        };
        let mut seen = BTreeSet::new();
        let mut ways: VecDeque<usize> = start.into_iter().collect();
        while let Some(at) = ways.pop_front() {
            let Some(op) = story.program.ops.get(at).filter(|_| seen.insert(at)) else {
                continue;
            };
            if seen.len() > HORIZON {
                break;
            }
            found.add(op);
            match op {
                Op::Goto(to) => ways.push_back(*to),
                Op::Branch { otherwise, .. } => ways.extend([at + 1, *otherwise]),
                Op::Dangling(_) | Op::Ending { .. } | Op::End => {}
                Op::Beat {
                    stop: StopOp::Choice { options, end },
                    ..
                } => {
                    ways.extend(options.iter().map(|option| option.target));
                    ways.push_back(*end);
                }
                Op::Stage(_) | Op::Set { .. } | Op::Beat { .. } => ways.push_back(at + 1),
            }
        }
        found.paths
    }
}

struct Files<'a> {
    story: &'a Story,
    paths: Vec<String>,
}

impl Files<'_> {
    fn add(&mut self, op: &Op) {
        match op {
            Op::Stage(directive) => match directive {
                Directive::Bg { key, .. } => self.asset(AssetKind::Bg, key),
                Directive::Cg { key, .. } => self.asset(AssetKind::Cg, key),
                Directive::Show {
                    character,
                    expression,
                    ..
                } => self.sprite(character, expression.as_deref()),
                Directive::Bgm { key, .. } => self.asset(AssetKind::Bgm, key),
                Directive::Bgs { key, .. } => self.asset(AssetKind::Bgs, key),
                Directive::Se { key, .. } => self.asset(AssetKind::Se, key),
                Directive::Voice { key, .. } => self.asset(AssetKind::Voice, key),
                _ => {}
            },
            Op::Beat {
                stop: StopOp::Dialogue(line),
                ..
            } => {
                if let Some(expression) = &line.expression {
                    self.sprite(&line.speaker, Some(expression));
                }
                if let Some(voice) = &line.voice {
                    self.asset(AssetKind::Voice, voice);
                }
            }
            _ => {}
        }
    }

    fn asset(&mut self, kind: AssetKind, key: &str) {
        if let Some(path) = self.story.project.asset(kind, key) {
            self.push(path.to_owned());
        }
    }

    fn sprite(&mut self, character: &str, expression: Option<&str>) {
        let project = &self.story.project;
        let Some(card) = project.cast.resolve(character) else {
            return;
        };
        let expression = expression.or(card.default_expression());
        let sprite = expression.and_then(|expression| project.sprite(&card.id, expression));
        for path in sprite.unwrap_or_default().layers {
            self.push(path);
        }
    }

    fn push(&mut self, path: String) {
        if !self.paths.contains(&path) {
            self.paths.push(path);
        }
    }
}
