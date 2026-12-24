//! Animations: what parameters are, frame by frame.

use std::collections::HashMap;

use super::{file, param::Param};

/// How a lane goes from one of its frames to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Between {
    Nearest,
    Stepped,
    Linear,
    Cubic,
    Bezier,
}

/// How a lane changes its parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Merge {
    Set,
    Add,
    Multiply,
}

#[derive(Debug, Clone)]
struct Lane {
    param: usize,
    axis: usize,
    between: Between,
    merge: Merge,
    frames: Vec<file::Frame>,
}

/// An animation of a puppet.
#[derive(Debug, Clone)]
pub(super) struct Motion {
    /// Seconds for each frame.
    step: f32,
    last: f32,
    /// Where it begins again, and from where on.
    round: (f32, f32),
    weight: f32,
    lanes: Vec<Lane>,
}

impl Motion {
    pub(super) fn new(animation: file::Animation, params: &[Param]) -> Self {
        let places: HashMap<_, _> = params
            .iter()
            .enumerate()
            .map(|(at, param)| (param.uuid, at))
            .collect();
        let lanes = animation.lanes.into_iter().filter_map(|lane| {
            let mut frames = lane.keyframes;
            frames.sort_by_key(|frame| frame.frame);
            Some(Lane {
                param: *places.get(&lane.uuid)?,
                axis: (lane.target < 2).then_some(lane.target)?,
                between: match lane.interpolation.as_str() {
                    "nearest" => Between::Nearest,
                    "stepped" => Between::Stepped,
                    "cubic" => Between::Cubic,
                    "bezier" => Between::Bezier,
                    _ => Between::Linear,
                },
                merge: match lane.merge_mode.as_str() {
                    "additive" => Merge::Add,
                    "multiplicative" | "multiply" => Merge::Multiply,
                    _ if animation.additive => Merge::Add,
                    _ => Merge::Set,
                },
                frames: (!frames.is_empty()).then_some(frames)?,
            })
        });
        let length = animation.length.max(1);
        let inside = |lead: i32| (lead > 0 && lead + 1 < length).then_some(lead);
        let from = inside(animation.lead_in).unwrap_or(0);
        let to = inside(animation.lead_out).unwrap_or(length - 1);
        Self {
            step: animation.timestep.max(1e-4),
            last: (length - 1) as f32,
            round: match from < to {
                true => (from as f32, to as f32),
                false => (0.0, (length - 1) as f32),
            },
            weight: animation.weight,
            lanes: lanes.collect(),
        }
    }

    pub(super) fn seconds(&self) -> f32 {
        self.last * self.step
    }

    /// Changes the parameters to what they are after `seconds`.
    pub(super) fn play(&self, seconds: f32, looped: bool, weight: f32, values: &mut [[f32; 2]]) {
        let mut frame = seconds.max(0.0) / self.step;
        let (from, to) = self.round;
        if looped && frame > to {
            frame = match to > from {
                true => from + (frame - to) % (to - from),
                false => to,
            };
        }
        let frame = frame.min(self.last);
        let weight = weight * self.weight;
        for lane in &self.lanes {
            let value = &mut values[lane.param][lane.axis];
            let told = lane.at(frame);
            *value += match lane.merge {
                Merge::Set => (told - *value) * weight,
                Merge::Add => told * weight,
                Merge::Multiply => (*value * told - *value) * weight,
            };
        }
    }
}

impl Lane {
    fn at(&self, frame: f32) -> f32 {
        let next = self
            .frames
            .partition_point(|one| (one.frame as f32) <= frame);
        let Some(before) = next.checked_sub(1) else {
            return self.frames[0].value;
        };
        let one = self.frames[before];
        let Some(&other) = self.frames.get(next) else {
            return one.value;
        };
        let part = (frame - one.frame as f32) / (other.frame - one.frame).max(1) as f32;
        let (from, to) = (one.value, other.value);
        match self.between {
            Between::Stepped => from,
            Between::Nearest => {
                if part > 0.5 {
                    to
                } else {
                    from
                }
            }
            Between::Linear => from + (to - from) * part,
            Between::Cubic => {
                let earlier = self.frames[before.saturating_sub(1)].value;
                let later = self.frames[(next + 1).min(self.frames.len() - 1)].value;
                let (two, three) = (part * part, part * part * part);
                0.5 * (2.0 * from
                    + (to - earlier) * part
                    + (2.0 * earlier - 5.0 * from + 4.0 * to - later) * two
                    + (3.0 * from - earlier - 3.0 * to + later) * three)
            }
            Between::Bezier => {
                // From 0 to 1, leaving and coming in as steeply as its frames say.
                let (leaves, comes) = (one.tension * 2.0, other.tension * 2.0);
                let (two, three) = (part * part, part * part * part);
                let eased = (three - 2.0 * two + part) * leaves
                    + (3.0 * two - 2.0 * three)
                    + (three - two) * comes;
                from + (to - from) * eased.clamp(0.0, 1.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motion(more: &str, lane: &str) -> Motion {
        let json = format!(
            r#"{{"timestep":0.1,"length":11{more},"lanes":[{{"uuid":5,"target":1{lane},
            "keyframes":[{{"frame":0,"value":0}},{{"frame":10,"value":10}}]}}]}}"#
        );
        let param = serde_json::from_str(r#"{"uuid":5,"name":"P"}"#).unwrap();
        let params = [Param::new(param, &HashMap::new())];
        Motion::new(serde_json::from_str(&json).unwrap(), &params)
    }

    fn at(motion: &Motion, seconds: f32, looped: bool, weight: f32) -> f32 {
        let mut values = [[7.0, 2.0]];
        motion.play(seconds, looped, weight, &mut values);
        assert_eq!(values[0][0], 7.0, "the other axis stays");
        values[0][1]
    }

    #[test]
    fn an_animation_goes_on_or_stays_at_its_end() {
        let motion = motion("", r#","interpolation":"Linear""#);
        assert!((motion.seconds() - 1.0).abs() < 1e-6);
        assert!((at(&motion, 0.5, false, 1.0) - 5.0).abs() < 1e-4);
        assert!((at(&motion, 3.5, false, 1.0) - 10.0).abs() < 1e-4);
        assert!((at(&motion, 3.5, true, 1.0) - 5.0).abs() < 1e-3);
        // Half of it is half the way from what the parameter was.
        assert!((at(&motion, 0.5, false, 0.5) - 3.5).abs() < 1e-4);
    }

    #[test]
    fn what_leads_in_is_played_once() {
        let motion = motion(r#","leadIn":4,"leadOut":8"#, "");
        assert!((at(&motion, 0.2, true, 1.0) - 2.0).abs() < 1e-4);
        assert!((at(&motion, 0.9, true, 1.0) - 5.0).abs() < 1e-3);
        assert!((at(&motion, 1.3, true, 1.0) - 5.0).abs() < 1e-3);
    }

    #[test]
    fn lanes_know_other_ways_between_their_frames() {
        let way = |name: &str| motion("", &format!(r#","interpolation":"{name}""#));
        assert_eq!(at(&way("Stepped"), 0.9, false, 1.0), 0.0);
        assert_eq!(at(&way("nearest"), 0.6, false, 1.0), 10.0);
        let bezier = at(&way("Bezier"), 0.5, false, 1.0);
        assert!((bezier - 5.0).abs() < 1e-4, "{bezier}");
        let added = motion(r#","additive":true"#, "");
        assert!((at(&added, 1.0, false, 1.0) - 12.0).abs() < 1e-4);
    }
}
