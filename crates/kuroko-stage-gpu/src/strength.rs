//! How strong the effects on something are, and how they come and go.

use std::collections::BTreeMap;

use kuroko_vm::{EffectSnapshot, StageCue};

use crate::{
    scene::{How, seconds},
    tween::{Ease, Motion, Tween},
};

/// How long an effect takes to come where no cue says so.
const EFFECT: f64 = 0.4;

/// How strong one effect is.
#[derive(Debug, Clone, Copy)]
struct Strength {
    lasting: Tween,
    /// One that comes at once and goes slowly: its start, length and peak.
    burst: Option<(f64, f64, f64)>,
}

impl Strength {
    fn at(&self, now: f64) -> f64 {
        /// How much of a burst's time it takes to come.
        const RISE: f64 = 0.12;
        let burst = self.burst.map_or(0.0, |(start, duration, peak)| {
            let time = (now - start) / duration;
            match time {
                t if t >= 1.0 => 0.0,
                t if t < RISE => peak * Ease::Out.at(t / RISE),
                t => peak * (1.0 - (t - RISE) / (1.0 - RISE)),
            }
        });
        self.lasting.at(now).max(burst)
    }

    fn moving(&self, now: f64) -> bool {
        let bursting = |(start, duration, _): (f64, f64, f64)| now < start + duration;
        self.lasting.moving(now) || self.burst.is_some_and(bursting)
    }
}

/// The effects on the stage, or on one that is there, by name.
#[derive(Debug, Clone, Default)]
pub(crate) struct Effects(BTreeMap<String, Strength>);

impl Effects {
    /// Goes to `wanted` with the cues that are for `on`; `None` is the stage.
    pub(crate) fn change(
        &mut self,
        wanted: &[EffectSnapshot],
        cues: &[StageCue],
        on: Option<&str>,
        now: f64,
        how: How,
    ) {
        // One that is gone needs no place any more.
        self.0
            .retain(|_, effect| effect.moving(now) || effect.lasting.target() > 0.0);
        if how == How::AtOnce {
            self.0.clear();
            for effect in wanted {
                let lasting = Tween::still(effect.intensity);
                let burst = None;
                self.0
                    .insert(effect.name.clone(), Strength { lasting, burst });
            }
            return;
        }
        let bursts = cues.iter().filter_map(|cue| match cue {
            StageCue::Burst { name, on: at, .. } if at.as_deref() == on => Some(name),
            _ => None,
        });
        for name in wanted.iter().map(|effect| &effect.name).chain(bursts) {
            if !self.0.contains_key(name) {
                let lasting = Tween::still(0.0);
                let burst = None;
                self.0.insert(name.clone(), Strength { lasting, burst });
            }
        }
        for (name, strength) in &mut self.0 {
            for cue in cues {
                if let StageCue::Burst {
                    name: burst,
                    on: at,
                    intensity,
                    duration_ms,
                } = cue
                    && (burst, at.as_deref()) == (name, on)
                {
                    let peak = match (how, name.as_str()) {
                        (How::Calm, "flash") => intensity / 3.0,
                        (How::Calm, _) => 0.0,
                        _ => *intensity,
                    };
                    let duration = seconds(*duration_ms).max(0.001);
                    strength.burst = Some((now, duration, peak));
                }
            }
            let to = wanted.iter().find(|effect| effect.name == *name);
            let to = to.map_or(0.0, |effect| effect.intensity);
            if strength.lasting.target() != to {
                let duration = cues.iter().find_map(|cue| match cue {
                    StageCue::Effect {
                        name: changed,
                        on: at,
                        duration_ms,
                    } if (changed, at.as_deref()) == (name, on) => Some(seconds(*duration_ms)),
                    _ => None,
                });
                let motion = Motion::Timing(duration.unwrap_or(EFFECT), Ease::InOut);
                strength.lasting.go(to, now, motion);
            }
        }
    }

    pub(crate) fn moving(&self, now: f64) -> bool {
        self.0.values().any(|effect| effect.moving(now))
    }

    /// Those that are on, by name, and how strong they are.
    pub(crate) fn at(&self, now: f64) -> Vec<(&str, f32)> {
        let effects = self.0.iter();
        let effects = effects.map(|(name, effect)| (name.as_str(), effect.at(now) as f32));
        effects.filter(|(_, amount)| *amount > 0.0).collect()
    }
}

/// How strong `name` is among `effects`.
pub(crate) fn amount(effects: &[(&str, f32)], name: &str) -> f32 {
    let mut effects = effects.iter();
    effects
        .find(|effect| effect.0 == name)
        .map_or(0.0, |effect| effect.1)
}
