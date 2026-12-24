//! Parameters: numbers that move and bend many nodes at once.

use std::collections::HashMap;

use serde_json::Value;

use super::file;

/// How a value between two points is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Between {
    Nearest,
    Linear,
    Cubic,
}

/// What of a node a parameter moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Depth,
    Move(usize),
    Turn(usize),
    Stretch(usize),
    Bend,
    Opacity,
    Tint(usize),
    Screen(usize),
    Threshold,
    Gravity,
    Length,
    Frequency,
    AngleDamping,
    LengthDamping,
    OutputScale(usize),
}

impl Target {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "zSort" => Self::Depth,
            "transform.t.x" => Self::Move(0),
            "transform.t.y" => Self::Move(1),
            "transform.t.z" => Self::Move(2),
            "transform.r.x" => Self::Turn(0),
            "transform.r.y" => Self::Turn(1),
            "transform.r.z" => Self::Turn(2),
            "transform.s.x" => Self::Stretch(0),
            "transform.s.y" => Self::Stretch(1),
            "deform" => Self::Bend,
            "opacity" => Self::Opacity,
            "tint.r" => Self::Tint(0),
            "tint.g" => Self::Tint(1),
            "tint.b" => Self::Tint(2),
            "screenTint.r" => Self::Screen(0),
            "screenTint.g" => Self::Screen(1),
            "screenTint.b" => Self::Screen(2),
            "alphaThreshold" => Self::Threshold,
            "gravity" => Self::Gravity,
            "length" => Self::Length,
            "frequency" => Self::Frequency,
            "angleDamping" => Self::AngleDamping,
            "lengthDamping" => Self::LengthDamping,
            "outputScale.x" => Self::OutputScale(0),
            "outputScale.y" => Self::OutputScale(1),
            _ => return None,
        })
    }

    /// Whether it changes where nodes are.
    fn places(self) -> bool {
        matches!(self, Self::Move(_) | Self::Turn(_) | Self::Stretch(_))
    }
}

/// What a parameter does to one node.
#[derive(Debug, Clone)]
pub(super) struct Binding {
    pub(super) node: usize,
    pub(super) target: Target,
    between: Between,
    /// By the points of the first axis, then by those of the second.
    values: Vec<Moved>,
}

#[derive(Debug, Clone)]
enum Moved {
    By(f32),
    Corners(Vec<[f32; 2]>),
}

/// A number with one axis or two.
#[derive(Debug, Clone)]
pub(super) struct Param {
    pub(super) uuid: u64,
    pub(super) name: String,
    pub(super) two: bool,
    pub(super) least: [f32; 2],
    pub(super) most: [f32; 2],
    pub(super) usual: [f32; 2],
    /// Where the points of each axis are, from 0 to 1.
    points: [Vec<f32>; 2],
    pub(super) bindings: Vec<Binding>,
}

impl Param {
    pub(super) fn new(param: file::Param, nodes: &HashMap<u64, usize>) -> Self {
        let mut axes = param.axis_points.into_iter();
        let mut axis = || {
            let points = axes.next().unwrap_or_default();
            if points.is_empty() { vec![0.0] } else { points }
        };
        let points = [axis(), axis()];
        let sizes = [points[0].len(), points[1].len()];
        let bindings = param.bindings.into_iter();
        let bindings = bindings.filter_map(|binding| Binding::new(binding, nodes, sizes));
        Self {
            uuid: param.uuid,
            name: param.name,
            two: param.is_vec2,
            least: param.min,
            most: param.max,
            usual: param.defaults,
            bindings: bindings.collect(),
            points,
        }
    }

    /// Whether it changes where nodes are.
    pub(super) fn places(&self) -> bool {
        self.bindings.iter().any(|binding| binding.target.places())
    }

    /// Where a value is between the points of its axis: the one before, and how
    /// far it is to the next.
    fn between(&self, axis: usize, value: f32) -> (usize, f32) {
        let points = &self.points[axis];
        let (least, most) = (self.least[axis], self.most[axis]);
        let at = match most > least {
            true => ((value - least) / (most - least)).clamp(0.0, 1.0),
            false => 0.0,
        };
        let next = points.iter().skip(1).position(|&point| point >= at);
        let Some(before) = next else {
            return (points.len() - 1, 0.0);
        };
        let (from, to) = (points[before], points[before + 1]);
        let part = if to > from {
            (at - from) / (to - from)
        } else {
            0.0
        };
        (before, part.clamp(0.0, 1.0))
    }

    /// Where the parameter stands with this value.
    pub(super) fn stand(&self, value: [f32; 2]) -> Stand {
        Stand {
            at: [self.between(0, value[0]), self.between(1, value[1])],
            sizes: [self.points[0].len(), self.points[1].len()],
        }
    }
}

/// Where a parameter is among its points.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stand {
    at: [(usize, f32); 2],
    sizes: [usize; 2],
}

/// How much each of up to four points of an axis counts.
type Shares = [(usize, f32); 4];

impl Stand {
    fn shares(&self, axis: usize, between: Between) -> Shares {
        let ((at, part), last) = (self.at[axis], self.sizes[axis] - 1);
        let next = (at + 1).min(last);
        let none = (at, 0.0);
        match between {
            Between::Nearest => {
                let near = if part >= 0.5 { next } else { at };
                [(near, 1.0), none, none, none]
            }
            Between::Linear => [(at, 1.0 - part), (next, part), none, none],
            Between::Cubic => {
                let (one, two, three) = (part, part * part, part * part * part);
                [
                    (at.saturating_sub(1), 0.5 * (2.0 * two - three - one)),
                    (at, 0.5 * (2.0 - 5.0 * two + 3.0 * three)),
                    (next, 0.5 * (one + 4.0 * two - 3.0 * three)),
                    ((at + 2).min(last), 0.5 * (three - two)),
                ]
            }
        }
    }
}

impl Binding {
    fn new(
        binding: file::Binding,
        nodes: &HashMap<u64, usize>,
        [wide, high]: [usize; 2],
    ) -> Option<Self> {
        let target = Target::named(&binding.param_name)?;
        let node = *nodes.get(&binding.node)?;
        let Value::Array(columns) = binding.values else {
            return None;
        };
        let mut values = Vec::with_capacity(wide * high);
        for column in columns {
            let Value::Array(column) = column else {
                return None;
            };
            if column.len() != high {
                return None;
            }
            for value in column {
                values.push(match target {
                    Target::Bend => Moved::Corners(serde_json::from_value(value).ok()?),
                    _ => Moved::By(value.as_f64()? as f32),
                });
            }
        }
        let between = match binding.interpolate_mode.as_str() {
            "nearest" | "stepped" => Between::Nearest,
            "cubic" => Between::Cubic,
            _ => Between::Linear,
        };
        (values.len() == wide * high).then_some(Self {
            node,
            target,
            between,
            values,
        })
    }

    /// Tells how much of each point counts.
    fn each(&self, stand: &Stand, mut tell: impl FnMut(&Moved, f32)) {
        let across = stand.shares(0, self.between);
        let along = stand.shares(1, self.between);
        for (x, share) in across.into_iter().filter(|(_, share)| *share != 0.0) {
            for (y, other) in along.into_iter().filter(|(_, share)| *share != 0.0) {
                if let Some(value) = self.values.get(x * stand.sizes[1] + y) {
                    tell(value, share * other);
                }
            }
        }
    }

    /// How far it moves its node.
    pub(super) fn by(&self, stand: &Stand) -> f32 {
        let mut by = 0.0;
        self.each(stand, |value, share| {
            if let Moved::By(value) = value {
                by += value * share;
            }
        });
        by
    }

    /// Moves the corners of its node.
    pub(super) fn bend(&self, stand: &Stand, corners: &mut [[f32; 2]]) {
        self.each(stand, |value, share| {
            let Moved::Corners(moved) = value else { return };
            for (corner, moved) in corners.iter_mut().zip(moved) {
                corner[0] += moved[0] * share;
                corner[1] += moved[1] * share;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(points: &str, values: &str, mode: &str) -> Param {
        let json = format!(
            r#"{{"uuid":1,"name":"P","is_vec2":true,"min":[-1,0],"max":[1,2],"axis_points":{points},
            "bindings":[{{"node":7,"param_name":"transform.t.x","values":{values},
            "interpolate_mode":"{mode}"}}]}}"#
        );
        let param = serde_json::from_str(&json).unwrap();
        Param::new(param, &HashMap::from([(7, 0)]))
    }

    #[test]
    fn a_value_lies_between_four_points() {
        let param = param("[[0,0.5,1],[0,1]]", "[[0,10],[20,30],[40,50]]", "Linear");
        let by = |value| param.bindings[0].by(&param.stand(value));
        assert_eq!(by([-1.0, 0.0]), 0.0);
        assert_eq!(by([0.0, 0.0]), 20.0);
        assert_eq!(by([0.5, 1.0]), 35.0);
        // What is out of its range stays at the end.
        assert_eq!(by([9.0, 9.0]), 50.0);
    }

    #[test]
    fn points_are_met_by_every_way_of_finding_what_is_between() {
        for mode in ["Nearest", "Linear", "Cubic", "cubic"] {
            let param = param("[[0,0.25,1],[0]]", "[[1],[5],[-3]]", mode);
            let by = |x| param.bindings[0].by(&param.stand([x, 0.0]));
            assert_eq!((by(-1.0), by(-0.5), by(1.0)), (1.0, 5.0, -3.0), "{mode}");
        }
        let curve = param("[[0,0.25,1],[0]]", "[[1],[5],[-3]]", "Cubic");
        let middle = curve.bindings[0].by(&curve.stand([0.25, 0.0]));
        assert!(middle > 1.0, "it is no straight line: {middle}");
    }

    #[test]
    fn a_binding_that_does_not_fit_its_points_is_left_out() {
        assert!(
            param("[[0,1],[0]]", "[[1],[2],[3]]", "Linear")
                .bindings
                .is_empty()
        );
        assert!(
            param("[[0,1],[0]]", "[[1],[\"a\"]]", "Linear")
                .bindings
                .is_empty()
        );
    }
}
