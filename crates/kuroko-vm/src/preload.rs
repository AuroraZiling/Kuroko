//! Which files the story needs next.

use std::{
    collections::{HashMap, VecDeque},
    rc::Rc,
};

use kuroko_project::{AssetKind, Dress, ModelKind};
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

/// A call of a label that is not over on a way.
struct Waiting {
    call: usize,
    /// The one that waits for this one.
    before: Option<Rc<Waiting>>,
}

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
        // Each way has the calls it goes back to, the last one first.
        let waiting = self.session.frames.iter().fold(None, |before, frame| {
            let call = frame.call;
            Some(Rc::new(Waiting { call, before }))
        });
        let mut ways: VecDeque<_> = start.map(|op| (op, beats, waiting)).into_iter().collect();
        while let Some((at, beats, calls)) = ways.pop_front() {
            let Some(op) = story.program.ops.get(at) else {
                continue;
            };
            // A label goes on elsewhere after each call of it.
            let place = (at, calls.as_ref().map(|waiting| waiting.call));
            if seen.get(&place).is_some_and(|before| *before <= beats) {
                continue;
            }
            seen.insert(place, beats);
            found.add(at, op);
            match op {
                Op::Goto(to) => ways.push_front((*to, beats, calls)),
                Op::Branch { otherwise, .. } => {
                    ways.push_front((*otherwise, beats, calls.clone()));
                    ways.push_front((at + 1, beats, calls));
                }
                Op::Stage(_) | Op::Set { .. } | Op::Random { .. } | Op::Uncalled(_) => {
                    ways.push_front((at + 1, beats, calls));
                }
                Op::Enter { target, .. } => {
                    let waiting = Waiting {
                        call: at,
                        before: calls,
                    };
                    ways.push_front((*target, beats, Some(Rc::new(waiting))));
                }
                Op::Return { .. } => {
                    if let Some(call) = calls {
                        ways.push_front((call.call + 1, beats, call.before.clone()));
                    }
                }
                Op::Dangling(_) | Op::Ending { .. } => {}
                Op::Beat { .. } if beats == BEATS_AHEAD => {}
                Op::Beat { stop, .. } => match stop {
                    StopOp::Choice { options, end, .. } => {
                        let targets = options.iter().map(|option| option.target);
                        let targets = targets.chain([*end]);
                        ways.extend(targets.map(|to| (to, beats + 1, calls.clone())));
                    }
                    _ => ways.push_back((at + 1, beats + 1, calls)),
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
        let value = |path: &str| shown(&vm.session, &vm.persistent, path);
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
                } => {
                    self.asset(AssetKind::Prop, key);
                    let frames = self.story.project.prop_frames(key);
                    for path in frames.map(|frames| frames.files).unwrap_or_default() {
                        self.push(path);
                    }
                }
                Directive::Fx {
                    effect,
                    clear: false,
                    ..
                } => {
                    let particles = self.story.project.particles().remove(effect);
                    for path in particles.map(|own| own.pictures).unwrap_or_default() {
                        self.push(path);
                    }
                }
                Directive::Bgm { key, next, .. } => {
                    self.asset(AssetKind::Bgm, key);
                    if let Some(next) = next {
                        self.asset(AssetKind::Bgm, next);
                    }
                }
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
                let expression = line.expression.as_deref();
                let expression = expression.map(|expression| fill_name(expression, value));
                if let Some(expression) = &expression {
                    self.sprite(&line.speaker, Some(expression));
                }
                self.face(&line.speaker, expression.as_deref());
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
        } else if let Some(op) = spoken
            && let Some(key) = self.story.auto_voice(op, self.teller.language())
        {
            self.asset(AssetKind::Voice, &key);
        }
    }

    /// The face beside the text, where it is a picture of its own.
    fn face(&mut self, speaker: &str, expression: Option<&str>) {
        let project = &self.story.project;
        let Some(card) = project.cast.resolve(speaker) else {
            return;
        };
        let stage = &self.vm.session.stage;
        let shown = stage.characters.iter().find(|shown| shown.id == card.id);
        let shown = shown.map(|shown| shown.expression.as_str());
        let expression = expression.or(shown).or(card.default_expression());
        let (outfit, pose) = self.worn.get(&card.id).cloned().unwrap_or_default();
        let dress = Dress {
            outfit: outfit.as_deref(),
            pose: pose.as_deref(),
        };
        let face = expression.and_then(|expression| project.face(&card.id, expression, dress));
        for path in face.map(|face| face.layers).unwrap_or_default() {
            self.push(path);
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
        let model = expression.and_then(|expression| project.model(&card.id, expression, dress));
        if let Some(model) = model {
            let kind = ModelKind::of(&model.file);
            self.push(model.file);
            // Its pictures are only for players that cannot show it.
            if kind.is_some_and(ModelKind::is_everywhere) {
                return;
            }
        }
        let sprite = expression.and_then(|expression| project.sprite(&card.id, expression, dress));
        let sprite = sprite.unwrap_or_default();
        let frames = sprite.frames.map(|frames| frames.files).unwrap_or_default();
        let steps = sprite.mouth.into_iter().chain(sprite.blink);
        for path in sprite.layers.into_iter().chain(frames).chain(steps) {
            self.push(path);
        }
    }

    fn push(&mut self, path: String) {
        if !self.paths.contains(&path) {
            self.paths.push(path);
        }
    }
}
