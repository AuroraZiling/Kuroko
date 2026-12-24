//! What swings: a weight on a rod, or on a spring.

use std::f32::consts::{PI, TAU};

use super::place::Place;

/// The longest step at once, in seconds.
const STEP: f32 = 0.01;
/// What takes longer than this is not followed all the way.
const LONGEST: f32 = 10.0;

/// How something swings.
#[derive(Debug, Clone)]
pub(super) struct Swing {
    pub(super) spring: bool,
    pub(super) map: Map,
    /// Pixels a second faster in every second.
    pub(super) gravity: f32,
    pub(super) length: f32,
    pub(super) frequency: f32,
    pub(super) angle_damping: f32,
    pub(super) length_damping: f32,
    pub(super) output_scale: [f32; 2],
    pub(super) local_only: bool,
}

/// What the parameter gets of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Map {
    AngleLength,
    LengthAngle,
    XY,
    YX,
}

impl Map {
    pub(super) fn named(name: &str) -> Self {
        match name {
            "xy" => Self::XY,
            "yx" => Self::YX,
            "length_angle" | "lengthangle" => Self::LengthAngle,
            _ => Self::AngleLength,
        }
    }
}

/// Where the weight is and how it moves.
#[derive(Debug, Clone, Default)]
pub(super) struct State {
    bob: [f32; 2],
    /// How fast it turns, on a rod.
    turning: f32,
    /// How fast it moves, on a spring.
    moving: [f32; 2],
    swung: bool,
}

impl Swing {
    /// What the parameter is after `passed` seconds; hanging still without.
    pub(super) fn follow(&self, state: &mut State, place: &Place, passed: Option<f32>) -> [f32; 2] {
        let anchor = place.middle();
        let length = self.length.max(0.01);
        match passed {
            Some(passed) if state.swung => {
                let mut rest = passed.clamp(0.0, LONGEST);
                while rest > 0.0 {
                    self.step(state, anchor, length, rest.min(STEP));
                    rest -= STEP;
                }
                if !(state.bob[0].is_finite() && state.bob[1].is_finite()) {
                    *state = Self::still(anchor, length);
                }
            }
            _ => *state = Self::still(anchor, length),
        }
        self.told(state, place, anchor, length)
    }

    fn still(anchor: [f32; 2], length: f32) -> State {
        State {
            bob: [anchor[0], anchor[1] + length],
            swung: true,
            ..Default::default()
        }
    }

    fn step(&self, state: &mut State, anchor: [f32; 2], length: f32, seconds: f32) {
        let gravity = self.gravity;
        if !self.spring {
            let hangs = [state.bob[0] - anchor[0], state.bob[1] - anchor[1]];
            let pull = gravity / length;
            // Damped by 1, it does not swing back at all.
            let damping = self.angle_damping * 2.0 * pull.max(0.0).sqrt();
            let rates =
                |[angle, turning]: [f32; 2]| [turning, -pull * angle.sin() - turning * damping];
            let now = [(-hangs[0]).atan2(hangs[1]), state.turning];
            let [angle, turning] = runge_kutta(now, seconds, rates);
            state.turning = turning;
            state.bob = [
                anchor[0] - angle.sin() * length,
                anchor[1] + angle.cos() * length,
            ];
            return;
        }
        let root = self.frequency.max(0.01) * TAU;
        let stiff = root * root;
        let rest = length - gravity / stiff;
        let turned = self.angle_damping * 2.0 * (gravity / length).max(0.0).sqrt();
        let stretched = self.length_damping * 2.0 * root;
        let rates = |[x, y, right, down]: [f32; 4]| {
            let way = [x - anchor[0], y - anchor[1]];
            let far = way[0].hypot(way[1]).max(1e-3);
            let to = [way[0] / far, way[1] / far];
            let pull = (far - rest) * stiff;
            // Across the spring, and along it.
            let across = (right * to[1] - down * to[0]) * turned;
            let along = (right * to[0] + down * to[1]) * stretched;
            [
                right,
                down,
                -to[0] * pull - across * to[1] - along * to[0],
                gravity - to[1] * pull + across * to[0] - along * to[1],
            ]
        };
        let [x, y] = state.bob;
        let [right, down] = state.moving;
        let [x, y, right, down] = runge_kutta([x, y, right, down], seconds, rates);
        state.bob = [x, y];
        state.moving = [right, down];
    }

    fn told(&self, state: &State, place: &Place, anchor: [f32; 2], length: f32) -> [f32; 2] {
        let way = [state.bob[0] - anchor[0], state.bob[1] - anchor[1]];
        let stretch = way[0].hypot(way[1]) / length;
        // The angle is against the node, which may itself be turned.
        let back = place.back().filter(|_| !self.local_only);
        let local = back.map_or(way, |back| back.way(way));
        let far = local[0].hypot(local[1]).max(1e-6);
        let to = [local[0] / far, local[1] / far];
        let angle = (-to[0]).atan2(to[1]) / PI;
        let (across, along) = (to[0] * stretch, 1.0 - to[1] * stretch);
        let [x, y] = match self.map {
            Map::AngleLength => [angle, stretch],
            Map::LengthAngle => [stretch, angle],
            Map::XY => [across, along],
            Map::YX => [along, across],
        };
        [x * self.output_scale[0], y * self.output_scale[1]]
    }
}

fn runge_kutta<const N: usize>(
    now: [f32; N],
    seconds: f32,
    rates: impl Fn([f32; N]) -> [f32; N],
) -> [f32; N] {
    let on = |rate: &[f32; N], seconds: f32| {
        let mut then = now;
        for (value, rate) in then.iter_mut().zip(rate) {
            *value += rate * seconds;
        }
        then
    };
    let first = rates(now);
    let second = rates(on(&first, seconds / 2.0));
    let third = rates(on(&second, seconds / 2.0));
    let fourth = rates(on(&third, seconds));
    let mut then = now;
    for (at, value) in then.iter_mut().enumerate() {
        let rate = first[at] + 2.0 * second[at] + 2.0 * third[at] + fourth[at];
        *value += rate * seconds / 6.0;
    }
    then
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inochi::file::Transform;

    fn swing(spring: bool) -> Swing {
        Swing {
            spring,
            map: Map::AngleLength,
            gravity: 9800.0,
            length: 100.0,
            frequency: 2.0,
            angle_damping: 0.5,
            length_damping: 0.5,
            output_scale: [1.0; 2],
            local_only: false,
        }
    }

    fn at(x: f32) -> Place {
        Place::new(&Transform {
            trans: [x, 0.0, 0.0],
            ..Default::default()
        })
    }

    #[test]
    fn what_is_moved_swings_and_comes_to_rest() {
        for spring in [false, true] {
            let swing = swing(spring);
            let mut state = State::default();
            let rest = swing.follow(&mut state, &at(0.0), None);
            assert!(rest[0].abs() < 1e-6 && (rest[1] - 1.0).abs() < 1e-6);
            // The node jumps to the right, the weight stays behind.
            let [behind, _] = swing.follow(&mut state, &at(30.0), Some(0.01));
            assert!(behind > 0.05, "{behind}");
            let mut least = behind;
            for _ in 0..300 {
                least = least.min(swing.follow(&mut state, &at(30.0), Some(1.0 / 60.0))[0]);
            }
            assert!(least < -0.001, "it swings past the middle: {least}");
            let [angle, stretch] = swing.follow(&mut state, &at(30.0), Some(1.0 / 60.0));
            assert!(angle.abs() < 1e-2 && (stretch - 1.0).abs() < 1e-2);
        }
    }

    #[test]
    fn a_turned_node_has_its_angle_against_itself() {
        let turned = Place::new(&Transform {
            rot: [0.0, 0.0, 0.5],
            ..Default::default()
        });
        let mut state = State::default();
        let mut swing = swing(false);
        let [angle, _] = swing.follow(&mut state, &turned, None);
        assert!((angle * PI + 0.5).abs() < 1e-5, "{angle}");
        swing.local_only = true;
        assert!(swing.follow(&mut state, &turned, None)[0].abs() < 1e-6);
    }
}
