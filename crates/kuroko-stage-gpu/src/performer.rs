//! What a model does at a moment: its motions one over the other, what its
//! parameters hold, its eyes and its mouth.
//!
//! A look that was there at once, as when a story is read back in, is the same
//! as one that somebody watched coming, once that has come.

use std::collections::BTreeMap;

use kuroko_model::{About, Playing, Setting};
use kuroko_project::{ModelMotion, ModelState, MotionEnd, Slide};

use crate::{
    play,
    scene::Acting,
    tween::{Ease, Motion, Tween},
};

/// How long a motion, or what a parameter holds, takes to be there or to go.
const FADE: f64 = 0.3;

/// A motion that is on its way, or there.
#[derive(Debug, Clone)]
struct Doing {
    motion: ModelMotion,
    start: f64,
    /// How long it takes; nothing for one of the model's expressions, which
    /// are there as long as somebody looks like that.
    length: Option<f64>,
    /// How much of it is there.
    share: Tween,
}

impl Doing {
    fn weight(&self, alive: f64) -> f64 {
        let share = self.share.at(alive);
        match (self.length, self.motion.end) {
            // It gives way before it is over, for nothing to jump.
            (Some(length), MotionEnd::Rest) => {
                let left = self.start + length - alive;
                share * (left / FADE.min(length / 2.0).max(1e-3)).clamp(0.0, 1.0)
            }
            _ => share,
        }
    }

    fn over(&self, alive: f64) -> bool {
        let gone = self.share.target() == 0.0 && !self.share.moving(alive);
        let done = self.motion.end == MotionEnd::Rest
            && self
                .length
                .is_some_and(|length| alive >= self.start + length);
        gone || done
    }
}

/// What a parameter holds, and how much of it is there.
#[derive(Debug, Clone)]
struct Held {
    value: Tween,
    share: Tween,
}

/// Something that goes from one value to another with an eye or the mouth.
#[derive(Debug, Clone)]
struct Track {
    parameter: String,
    /// Where it begins, where the card says; else wherever it is.
    from: Option<f64>,
    to: f64,
}

impl Track {
    fn at(&self, way: f64) -> Setting {
        let (value, weight) = match self.from {
            Some(from) => (from + (self.to - from) * way, 1.0),
            None => (self.to, way),
        };
        Setting {
            parameter: self.parameter.clone(),
            value: value as f32,
            weight: weight as f32,
        }
    }
}

/// Plays one model for as long as it is on stage.
#[derive(Debug, Default)]
pub(crate) struct Performer {
    seed: u32,
    state: Option<ModelState>,
    idle: Vec<Doing>,
    doing: Vec<Doing>,
    holds: BTreeMap<String, Held>,
    mouth: Vec<Track>,
    blink: Vec<Track>,
    /// When it was seen last.
    seen: Option<f64>,
}

/// What a model is told for one moment.
#[derive(Debug, Default)]
pub(crate) struct Told {
    pub(crate) motions: Vec<Playing>,
    pub(crate) settings: Vec<Setting>,
    pub(crate) passed: Option<f32>,
}

impl Performer {
    pub(crate) fn new(id: &str) -> Self {
        Self {
            seed: play::seed(id),
            ..Self::default()
        }
    }

    /// What the model does at this moment, looking as `state` says.
    pub(crate) fn play(&mut self, state: &ModelState, about: &About, acting: &Acting) -> Told {
        if self.state.as_ref() != Some(state) {
            self.change(state, about, acting);
        }
        let alive = acting.alive.unwrap_or_default();
        self.idle.retain(|doing| !doing.over(alive));
        self.doing.retain(|doing| !doing.over(alive));
        self.holds
            .retain(|_, held| held.share.target() > 0.0 || held.share.moving(alive));

        let motions = self.idle.iter().chain(&self.doing).map(|doing| Playing {
            name: doing.motion.name.clone(),
            seconds: (alive - doing.start).max(0.0) as f32,
            looped: doing.motion.end == MotionEnd::Repeat,
            weight: doing.weight(alive) as f32,
        });
        let motions = motions.collect();
        let mut settings: Vec<_> = self
            .holds
            .iter()
            .map(|(parameter, held)| Setting {
                parameter: parameter.clone(),
                value: held.value.at(alive) as f32,
                weight: held.share.at(alive) as f32,
            })
            .collect();
        let closed = acting
            .alive
            .map_or(0.0, |alive| play::lids(self.seed, alive));
        settings.extend(self.blink.iter().map(|track| track.at(closed)));
        let open = f64::from(acting.mouth);
        settings.extend(self.mouth.iter().map(|track| track.at(open)));
        let passed = self.seen.map(|seen| (alive - seen).max(0.0) as f32);
        self.seen = acting.alive;
        Told {
            motions,
            settings,
            passed: passed.filter(|_| acting.alive.is_some()),
        }
    }

    fn change(&mut self, state: &ModelState, about: &About, acting: &Acting) {
        let first = self.state.is_none();
        let alive = acting.alive.unwrap_or_default();
        let fade = match first || acting.settled {
            true => 0.0,
            false => FADE,
        };
        let goes = |from: f64, to: f64| {
            let motion = Motion::Timing(fade, Ease::InOut);
            Tween::new(from, to, alive, motion)
        };
        let length = |name: &str| about.motion(name).map(f64::from);
        let known =
            |name: &str| length(name).is_some() || about.expressions.iter().any(|one| one == name);

        let idle = state.idle.iter().filter(|name| known(name));
        let idle = idle.map(|name| ModelMotion {
            name: name.clone(),
            end: MotionEnd::Repeat,
        });
        // It has always been at it, so that everybody sees the same.
        change(&mut self.idle, idle.collect(), alive, &goes, |motion| {
            Doing {
                length: length(&motion.name),
                motion,
                start: 0.0,
                share: goes(0.0, 1.0),
            }
        });
        let motions = state.motions.iter().filter(|motion| known(&motion.name));
        // One that comes back from is over where the look was there at once.
        let motions = motions.filter(|motion| {
            let comes_back = motion.end == MotionEnd::Rest && length(&motion.name).is_some();
            !(acting.settled && comes_back)
        });
        let motions = motions.cloned().collect();
        change(&mut self.doing, motions, alive, &goes, |motion| {
            let length = length(&motion.name);
            let start = match (acting.settled, motion.end) {
                // It is where it stays, or at it since ever.
                (true, MotionEnd::Stay) => alive - length.unwrap_or_default(),
                (true, _) => 0.0,
                (false, _) => acting.since,
            };
            Doing {
                motion,
                start,
                length,
                share: goes(0.0, 1.0),
            }
        });

        for (name, held) in &mut self.holds {
            if !state.parameters.contains_key(name) && held.share.target() > 0.0 {
                held.share = goes(held.share.at(alive), 0.0);
            }
        }
        for (name, &value) in &state.parameters {
            let held = self.holds.entry(name.clone()).or_insert_with(|| Held {
                value: Tween::still(value),
                share: Tween::still(0.0),
            });
            if held.value.target() != value {
                held.value = goes(held.value.at(alive), value);
            }
            if held.share.target() < 1.0 {
                held.share = goes(held.share.at(alive), 1.0);
            }
        }

        self.mouth = tracks(&state.mouth, &about.mouth, about);
        self.blink = tracks(&state.blink, &about.blink, about);
        self.state = Some(state.clone());
    }
}

/// Goes on with those of `now` that are in `next`, lets the others go, and
/// begins what is new.
fn change(
    now: &mut Vec<Doing>,
    next: Vec<ModelMotion>,
    alive: f64,
    goes: &impl Fn(f64, f64) -> Tween,
    begin: impl Fn(ModelMotion) -> Doing,
) {
    let mut last = std::mem::take(now);
    let mut after = Vec::new();
    for motion in next {
        let going = |doing: &Doing| doing.motion == motion && doing.share.target() > 0.0;
        match last.iter().position(going) {
            Some(at) => after.push(last.remove(at)),
            None => after.push(begin(motion)),
        }
    }
    for doing in &mut last {
        if doing.share.target() > 0.0 {
            doing.share = goes(doing.share.at(alive), 0.0);
        }
    }
    // What goes lies under what comes.
    last.append(&mut after);
    *now = last;
}

/// What the card says moves the mouth or the eyes, or what the model does.
fn tracks(slides: &[Slide], own: &[String], about: &About) -> Vec<Track> {
    let track = |parameter: &str, from: Option<f64>, to: Option<f64>| {
        let known = about.parameter(parameter)?;
        Some(Track {
            parameter: parameter.to_owned(),
            from,
            to: to.unwrap_or(f64::from(known.far_end())),
        })
    };
    if slides.is_empty() {
        let own = own.iter();
        return own.filter_map(|name| track(name, None, None)).collect();
    }
    let slides = slides.iter();
    slides
        .filter_map(|slide| track(&slide.parameter, slide.from, slide.to))
        .collect()
}

#[cfg(test)]
mod tests {
    use kuroko_model::{MotionInfo, Parameter};

    use super::*;

    fn about() -> About {
        let parameter = |name: &str, usual| Parameter {
            name: name.to_owned(),
            least: 0.0,
            usual,
            most: 1.0,
        };
        About {
            motions: ["breathe", "wave", "sit"]
                .map(|name| MotionInfo {
                    name: name.to_owned(),
                    seconds: 2.0,
                })
                .into(),
            expressions: vec!["shy".to_owned()],
            parameters: vec![parameter("Mouth", 0.0), parameter("Eye", 1.0)],
            mouth: vec!["Mouth".to_owned()],
            blink: vec!["Eye".to_owned()],
            ..About::default()
        }
    }

    fn look(motions: &[(&str, MotionEnd)], parameters: &[(&str, f64)]) -> ModelState {
        let motions = motions.iter().map(|(name, end)| ModelMotion {
            name: (*name).to_owned(),
            end: *end,
        });
        let parameters = parameters.iter();
        ModelState {
            file: "rin.inp".to_owned(),
            idle: Some("breathe".to_owned()),
            motions: motions.collect(),
            parameters: parameters
                .map(|(name, value)| ((*name).to_owned(), *value))
                .collect(),
            ..ModelState::default()
        }
    }

    fn at(alive: f64, since: f64, settled: bool) -> Acting {
        Acting {
            since,
            settled,
            alive: Some(alive),
            mouth: 0.0,
        }
    }

    fn seen(told: &Told) -> Vec<(&str, f32, f32)> {
        let motions = told.motions.iter();
        let motions = motions.map(|one| (&one.name[..], one.seconds, one.weight));
        motions.collect()
    }

    #[test]
    fn a_motion_comes_and_gives_way_again() {
        let about = about();
        let mut performer = Performer::new("rin");
        let rest = look(&[], &[]);
        let told = performer.play(&rest, &about, &at(10.0, 10.0, false));
        assert_eq!(seen(&told), [("breathe", 10.0, 1.0)]);
        assert_eq!(told.passed, None);
        let wave = look(
            &[("wave", MotionEnd::Rest), ("nothing", MotionEnd::Rest)],
            &[],
        );
        let mut then = |alive| performer.play(&wave, &about, &at(alive, 11.0, false));
        assert_eq!(seen(&then(11.0))[1], ("wave", 0.0, 0.0));
        let told = then(12.0);
        assert_eq!(seen(&told)[1], ("wave", 1.0, 1.0));
        assert_eq!(told.passed, Some(1.0));
        let leaving = seen(&then(12.85))[1].2;
        assert!((leaving - 0.5).abs() < 1e-3, "{leaving}");
        assert_eq!(seen(&then(13.0)).len(), 1);
        // Speaking or a click later, it is not done again.
        assert_eq!(seen(&then(20.0)).len(), 1);
    }

    #[test]
    fn what_was_there_at_once_looks_as_if_it_had_come() {
        let about = about();
        let looks = [
            look(&[("wave", MotionEnd::Rest)], &[("Eye", 0.4)]),
            look(&[("sit", MotionEnd::Stay)], &[]),
            look(
                &[("wave", MotionEnd::Repeat), ("shy", MotionEnd::Rest)],
                &[],
            ),
        ];
        for state in looks {
            let mut came = Performer::new("rin");
            came.play(&look(&[], &[]), &about, &at(0.0, 0.0, false));
            came.play(&state, &about, &at(2.0, 2.0, false));
            let came = came.play(&state, &about, &at(30.0, 2.0, false));
            let mut read = Performer::new("rin");
            let read = read.play(&state, &about, &at(30.0, 30.0, true));
            let shown = |told: &Told| -> Vec<_> {
                let motions = told.motions.iter();
                // One that stays is at its end, whenever it came.
                let end = |one: &Playing| {
                    if one.looped {
                        0.0
                    } else {
                        one.seconds.min(2.0)
                    }
                };
                motions
                    .map(|one| (one.name.clone(), end(one), one.weight))
                    .collect()
            };
            assert_eq!(shown(&came), shown(&read), "{state:?}");
            assert_eq!(came.settings, read.settings);
        }
    }

    #[test]
    fn parameters_go_from_look_to_look() {
        let about = about();
        let mut performer = Performer::new("rin");
        performer.play(&look(&[], &[]), &about, &at(0.0, 0.0, false));
        let mut told = |value: Option<f64>, alive| {
            let state = value.map_or(look(&[], &[]), |value| look(&[], &[("Arm", value)]));
            let told = performer.play(&state, &about, &at(alive, alive, false));
            let arm = told.settings.iter().find(|one| one.parameter == "Arm");
            arm.map(|arm| (arm.value, arm.weight))
        };
        assert_eq!(told(Some(1.0), 1.0), Some((1.0, 0.0)));
        assert_eq!(told(Some(1.0), 2.0), Some((1.0, 1.0)));
        assert_eq!(told(Some(3.0), 2.0), Some((1.0, 1.0)));
        assert_eq!(told(Some(3.0), 3.0), Some((3.0, 1.0)));
        assert_eq!(told(None, 3.0), Some((3.0, 1.0)));
        assert_eq!(told(None, 4.0), None);
    }

    #[test]
    fn a_mouth_opens_from_where_it_is_or_from_where_the_card_says() {
        let about = about();
        let mut state = look(&[], &[]);
        let speaks = Acting {
            mouth: 0.5,
            ..at(0.0, 0.0, true)
        };
        let mouth = |state: &ModelState| {
            let told = Performer::new("rin").play(state, &about, &speaks);
            let mouth = told.settings.iter().find(|one| one.parameter == "Mouth");
            mouth.map(|mouth| (mouth.value, mouth.weight)).unwrap()
        };
        assert_eq!(mouth(&state), (1.0, 0.5));
        state.mouth = vec![Slide {
            parameter: "Mouth".to_owned(),
            from: Some(0.2),
            to: Some(0.8),
        }];
        assert_eq!(mouth(&state), (0.5, 1.0));
        // Without a clock the eyes are open, and nothing swings.
        let still = Acting {
            alive: None,
            ..speaks
        };
        let told = Performer::new("rin").play(&state, &about, &still);
        assert!(
            told.settings
                .iter()
                .any(|one| one.parameter == "Eye" && one.weight == 0.0)
        );
        assert_eq!(told.passed, None);
    }
}
