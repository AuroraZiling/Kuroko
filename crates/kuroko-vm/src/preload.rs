//! Which files the story needs next.

use std::collections::{HashMap, VecDeque};

use kuroko_project::{AssetKind, Dress};
use kuroko_script::{
    ast::{Animation, Directive},
    fill_name,
};

use crate::{
    compile::{Op, StopOp},
    language::{Teller, spoken_after},
    reduce::shown,
    story::Story,
    vm::Vm,
};

/// How many beats ahead files are looked for, on every way the story can
/// take: enough for them to be there in time, and few enough that no picture
/// is loaded for a scene the reader may never see.
const BEATS_AHEAD: usize = 5;

impl Vm {
    /// The files the next five beats use, whichever way the story goes, nearest
    /// first: backgrounds and their masks, sprites, music, sounds, and voice
    /// clips in the player's language. Hosts load them ahead of time, so that a
    /// transition finds them; the list is a hint and may leave files out.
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
        let stage = &self.session.stage;
        let mut worn: HashMap<_, _> = stage
            .outfits
            .iter()
            .map(|(id, outfit)| (id.clone(), (Some(outfit.clone()), None)))
            .collect();
        for character in &stage.characters {
            worn.entry(character.id.clone()).or_default().1 = character.pose.clone();
        }
        let mut found = Files {
            vm: self,
            story,
            teller: self.teller(),
            worn,
            paths: Vec::new(),
        };
        // The beats nearer than any other come first, so an op is seen at the
        // fewest beats it can be reached with.
        let mut seen = HashMap::new();
        // Before the story starts, its first beat is ahead too.
        let beats = usize::from(self.at.is_none());
        let mut ways: VecDeque<_> = start.map(|op| (op, beats)).into_iter().collect();
        while let Some((at, beats)) = ways.pop_front() {
            let Some(op) = story.program.ops.get(at) else {
                continue;
            };
            if seen.get(&at).is_some_and(|before| *before <= beats) {
                continue;
            }
            seen.insert(at, beats);
            found.add(at, op);
            match op {
                Op::Goto(to) => ways.push_front((*to, beats)),
                Op::Branch { otherwise, .. } => {
                    ways.push_front((*otherwise, beats));
                    ways.push_front((at + 1, beats));
                }
                Op::Stage(_) | Op::Set { .. } => ways.push_front((at + 1, beats)),
                Op::Dangling(_) | Op::Ending { .. } | Op::End => {}
                Op::Beat { .. } if beats == BEATS_AHEAD => {}
                Op::Beat { stop, .. } => match stop {
                    StopOp::Choice { options, end } => {
                        let targets = options.iter().map(|option| option.target);
                        ways.extend(targets.chain([*end]).map(|to| (to, beats + 1)));
                    }
                    _ => ways.push_back((at + 1, beats + 1)),
                },
            }
        }
        found.paths
    }
}

struct Files<'a> {
    /// Names with variables in them are read with the values of now: they are
    /// often chosen long before.
    vm: &'a Vm,
    story: &'a Story,
    teller: Teller<'a>,
    /// The outfit and the pose of characters, by id, as far as they are seen.
    worn: HashMap<String, (Option<String>, Option<String>)>,
    paths: Vec<String>,
}

impl Files<'_> {
    fn add(&mut self, at: usize, op: &Op) {
        let vm = self.vm;
        let value = |path: &str| shown(&vm.session.vars, &vm.persistent, path);
        match op {
            Op::Stage(directive) => match directive.filled(value).as_ref() {
                Directive::Bg {
                    key, transition, ..
                } => {
                    self.asset(AssetKind::Bg, key);
                    self.mask(transition.as_ref());
                }
                Directive::Cg {
                    key, transition, ..
                } => {
                    self.asset(AssetKind::Cg, key);
                    self.mask(transition.as_ref());
                }
                Directive::Show {
                    character,
                    expression,
                    outfit,
                    pose,
                    ..
                } => {
                    if let Some(card) = self.story.project.cast.resolve(character) {
                        let worn = self.worn.entry(card.id.clone()).or_default();
                        worn.0 = outfit.clone().or(worn.0.take());
                        worn.1 = pose.clone().or(worn.1.take());
                    }
                    self.sprite(character, expression.as_deref());
                }
                Directive::Prop {
                    key: Some(key),
                    clear: false,
                    ..
                } => self.asset(AssetKind::Prop, key),
                Directive::Bgm { key, .. } => self.asset(AssetKind::Bgm, key),
                Directive::Bgs { key, .. } => self.asset(AssetKind::Bgs, key),
                Directive::Se { key, .. } => self.asset(AssetKind::Se, key),
                Directive::Voice { key, .. } => {
                    self.voice(spoken_after(&self.story.program, at), Some(key));
                }
                _ => {}
            },
            Op::Beat {
                stop: StopOp::Dialogue(line),
                ..
            } => {
                if let Some(expression) = &line.expression {
                    let expression = fill_name(expression, value);
                    self.sprite(&line.speaker, Some(&expression));
                }
                self.voice(Some(at), line.voice.as_deref());
            }
            Op::Beat {
                stop: StopOp::Narration(_),
                ..
            } => self.voice(Some(at), None),
            _ => {}
        }
    }

    fn asset(&mut self, kind: AssetKind, key: &str) {
        if let Some(path) = self.story.project.asset(kind, key) {
            self.push(path.to_owned());
        }
    }

    fn mask(&mut self, transition: Option<&Animation>) {
        if let Some(mask) = transition.and_then(|transition| transition.mask.as_deref()) {
            self.asset(AssetKind::Mask, mask);
        }
    }

    /// The clip of the line at `spoken`, which `key` is without a translation.
    fn voice(&mut self, spoken: Option<usize>, key: Option<&str>) {
        let told = spoken.and_then(|op| self.teller.voice(op));
        if let Some(key) = told.or(key) {
            self.asset(AssetKind::Voice, key);
        }
    }

    fn sprite(&mut self, character: &str, expression: Option<&str>) {
        let project = &self.story.project;
        let Some(card) = project.cast.resolve(character) else {
            return;
        };
        let expression = expression.or(card.default_expression());
        let (outfit, pose) = self.worn.get(&card.id).cloned().unwrap_or_default();
        let dress = Dress {
            outfit: outfit.as_deref(),
            pose: pose.as_deref(),
        };
        let sprite = expression.and_then(|expression| project.sprite(&card.id, expression, dress));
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
