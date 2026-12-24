//! What swings on a Live2D model, such as hair: strings that hang from one
//! another, moved by some parameters and moving others.
//!
//! The strings are Kuroko's own. They take the numbers of a `.physics3.json`
//! as Live2D describes them, and swing much like Live2D's, not just the same.

use crate::files::{Kind, Physics, PhysicsVertex, Range};

/// The time a string is computed for at once, in seconds.
const STEP: f32 = 1.0 / 60.0;
/// The numbers of the files are for this many pictures in a second.
const RATE: f32 = 30.0;

/// Strings that hang from each other, and what they have to do with the
/// parameters, given by their places.
#[derive(Debug)]
pub(crate) struct Swing {
    inputs: Vec<(usize, f32, Kind)>,
    outputs: Vec<Output>,
    points: Vec<PhysicsVertex>,
    position: Range,
    angle: Range,
    wind: [f32; 2],
}

#[derive(Debug)]
struct Output {
    parameter: usize,
    point: usize,
    scale: f32,
    weight: f32,
    kind: Kind,
}

/// How the strings hang now.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hanging {
    points: Vec<[f32; 2]>,
    speeds: Vec<[f32; 2]>,
    /// The time that was not enough for another step.
    rest: f32,
}

impl Swing {
    pub(crate) fn all(physics: &Physics, place: impl Fn(&str) -> Option<usize>) -> Vec<Self> {
        let wind = physics.meta.effective_forces.wind;
        let sign = |reflect: bool| if reflect { -1.0 } else { 1.0 };
        let settings = physics.physics_settings.iter();
        settings
            .map(|setting| Self {
                inputs: setting
                    .input
                    .iter()
                    .filter_map(|input| {
                        let weight = input.weight / 100.0 * sign(input.reflect);
                        Some((place(&input.source.id)?, weight, input.kind))
                    })
                    .collect(),
                outputs: setting
                    .output
                    .iter()
                    .filter(|output| (1..setting.vertices.len()).contains(&output.vertex_index))
                    .filter_map(|output| {
                        Some(Output {
                            parameter: place(&output.destination.id)?,
                            point: output.vertex_index,
                            scale: output.scale * sign(output.reflect),
                            weight: output.weight / 100.0,
                            kind: output.kind,
                        })
                    })
                    .collect(),
                points: setting.vertices.clone(),
                position: setting.normalization.position,
                angle: setting.normalization.angle,
                wind: [wind.x, -wind.y],
            })
            .collect()
    }

    /// Lets the strings hang for `passed` seconds, or until they are still, and
    /// changes the parameters they move.
    pub(crate) fn hang(
        &self,
        hanging: &mut Hanging,
        values: &mut [f32],
        ranges: &[[f32; 3]],
        passed: Option<f32>,
    ) {
        let (mut root, mut angle) = ([0.0_f32; 2], 0.0_f32);
        for &(parameter, weight, kind) in &self.inputs {
            let (value, range) = (values[parameter], ranges[parameter]);
            match kind {
                Kind::X => root[0] += moved(value, range, self.position) * weight,
                Kind::Y => root[1] += moved(value, range, self.position) * weight,
                Kind::Angle => angle += moved(value, range, self.angle) * weight,
            }
        }
        // Where down is for whom the strings hang from.
        let (sin, cos) = angle.to_radians().sin_cos();
        let down = [sin, cos];
        let root = [root[0] * cos + root[1] * sin, root[1] * cos - root[0] * sin];

        if hanging.points.len() != self.points.len() || passed.is_none() {
            let mut at = root;
            hanging.points.clear();
            for (index, point) in self.points.iter().enumerate() {
                if index > 0 {
                    at = [
                        at[0] + down[0] * point.radius,
                        at[1] + down[1] * point.radius,
                    ];
                }
                hanging.points.push(at);
            }
            hanging.speeds = vec![[0.0; 2]; self.points.len()];
            hanging.rest = 0.0;
        }
        // After a long pause it need not catch up.
        hanging.rest += passed.unwrap_or_default().min(0.25);
        while hanging.rest >= STEP {
            hanging.rest -= STEP;
            self.step(hanging, root, down);
        }

        for output in &self.outputs {
            let points = &hanging.points;
            let way = |to: usize| {
                let (from, to) = (points[to - 1], points[to]);
                [to[0] - from[0], to[1] - from[1]]
            };
            let hangs = way(output.point);
            let moved = match output.kind {
                Kind::X => hangs[0],
                Kind::Y => hangs[1],
                Kind::Angle => {
                    let before = match output.point {
                        1 => [0.0, 1.0],
                        point => way(point - 1),
                    };
                    turned(before, hangs)
                }
            };
            let [least, _, most] = ranges[output.parameter];
            let to = (moved * output.scale).clamp(least, most.max(least));
            let value = &mut values[output.parameter];
            *value += (to - *value) * output.weight;
        }
    }

    fn step(&self, hanging: &mut Hanging, root: [f32; 2], down: [f32; 2]) {
        let before = hanging.points.clone();
        if let Some(first) = hanging.points.first_mut() {
            *first = root;
        }
        for (index, point) in self.points.iter().enumerate().skip(1) {
            let time = (STEP * RATE * point.delay).max(1e-4);
            let holder = hanging.points[index - 1];
            let speed = hanging.speeds[index];
            let mut way = [0.0; 2];
            for side in 0..2 {
                let force = down[side] * point.acceleration + self.wind[side];
                let free = before[index][side] + speed[side] * time + force * time * time;
                way[side] = free - holder[side];
            }
            let length = way[0].hypot(way[1]);
            let way = match length > 1e-6 {
                true => way.map(|side| side / length),
                false => down,
            };
            for side in 0..2 {
                let at = holder[side] + way[side] * point.radius;
                hanging.points[index][side] = at;
                hanging.speeds[index][side] = (at - before[index][side]) / time * point.mobility;
            }
        }
    }
}

/// How far a parameter moves something, in the measure of the strings.
fn moved(value: f32, [least, usual, most]: [f32; 3], to: Range) -> f32 {
    let (room, way) = match value >= usual {
        true => (most - usual, to.maximum - to.default),
        false => (usual - least, to.default - to.minimum),
    };
    to.default + ((value - usual) / room.max(1e-6)).clamp(-1.0, 1.0) * way
}

/// How far `to` is turned from `from`.
fn turned(from: [f32; 2], to: [f32; 2]) -> f32 {
    let angle = to[1].atan2(to[0]) - from[1].atan2(from[0]);
    let whole = std::f32::consts::TAU;
    (angle + whole / 2.0).rem_euclid(whole) - whole / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::parse;

    #[test]
    fn hair_swings_after_a_head_and_comes_to_rest() {
        let physics = br#"{ "PhysicsSettings": [{
            "Input": [{ "Source": { "Target": "Parameter", "Id": "Head" }, "Weight": 100,
                "Type": "Angle", "Reflect": false }],
            "Output": [{ "Destination": { "Target": "Parameter", "Id": "Hair" }, "VertexIndex": 1,
                "Scale": 2, "Weight": 100, "Type": "Angle", "Reflect": true }],
            "Vertices": [
                { "Position": { "X": 0, "Y": 0 }, "Mobility": 1, "Delay": 1, "Acceleration": 1, "Radius": 0 },
                { "Position": { "X": 0, "Y": 10 }, "Mobility": 0.9, "Delay": 0.9, "Acceleration": 1.2, "Radius": 10 }
            ],
            "Normalization": {
                "Position": { "Minimum": -10, "Default": 0, "Maximum": 10 },
                "Angle": { "Minimum": -30, "Default": 0, "Maximum": 30 }
            }
        }] }"#;
        let physics = parse("a", physics).expect("physics");
        let place = |name: &str| ["Head", "Hair"].iter().position(|one| *one == name);
        let swing = &Swing::all(&physics, place)[0];
        let ranges = [[-30.0, 0.0, 30.0], [-3.0, 0.0, 3.0]];
        let mut hanging = Hanging::default();
        let mut hair = |head: f32, passed: Option<f32>| {
            let mut values = [head, 0.0];
            swing.hang(&mut hanging, &mut values, &ranges, passed);
            values[1]
        };
        assert!(hair(0.0, None).abs() < 1e-5);
        let there = 15_f32.to_radians() * 2.0;
        let first = hair(15.0, Some(1.0 / 60.0));
        assert!(
            (0.0..there * 0.5).contains(&first),
            "it lags behind: {first}"
        );
        let swings: Vec<_> = (0..600).map(|_| hair(15.0, Some(1.0 / 60.0))).collect();
        let most = swings.iter().copied().fold(0.0, f32::max);
        assert!(most > there * 1.02, "it swings over: {most}");
        let last = swings[599];
        assert!((last - there).abs() < 0.02, "it hangs still: {last}");
        assert!((hair(15.0, None) - there).abs() < 1e-4);
    }
}
