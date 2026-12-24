//! What lies beside a Live2D model: which files it has, its motions, its
//! expressions, what swings and which parts take turns.

use std::collections::HashMap;

use kuroko_model::ModelError;
use serde::{Deserialize, de::DeserializeOwned};

/// Reads one of the files.
pub(crate) fn parse<T: DeserializeOwned>(file: &str, content: &[u8]) -> Result<T, ModelError> {
    let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
    let parsed = serde_json::from_slice(content);
    parsed.map_err(|error| ModelError::Broken(format!("{file}: {error}")))
}

/// A `.model3.json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Settings {
    pub(crate) file_references: References,
    #[serde(default)]
    pub(crate) groups: Vec<Group>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct References {
    pub(crate) moc: String,
    #[serde(default)]
    pub(crate) textures: Vec<String>,
    #[serde(default)]
    pub(crate) physics: Option<String>,
    #[serde(default)]
    pub(crate) pose: Option<String>,
    #[serde(default)]
    pub(crate) expressions: Vec<ExpressionFile>,
    #[serde(default)]
    pub(crate) motions: std::collections::BTreeMap<String, Vec<MotionFile>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct ExpressionFile {
    pub(crate) name: String,
    pub(crate) file: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct MotionFile {
    #[serde(default)]
    pub(crate) file: String,
}

/// Parameters that go together: those of the eyes, and those of the mouth.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Group {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) ids: Vec<String>,
}

impl Settings {
    pub(crate) fn group(&self, name: &str) -> Vec<String> {
        let group = self.groups.iter().find(|group| group.name == name);
        group.map(|group| group.ids.clone()).unwrap_or_default()
    }
}

/// The motions, by the names a card gives them: those of their files, with
/// the group before those that more than one group has.
pub(crate) fn motion_names(references: &References) -> Vec<(String, String)> {
    let stem = |file: &str| {
        let name = file.rsplit('/').next().unwrap_or(file);
        let end = name.find(".motion3").unwrap_or(name.len());
        name[..end].to_owned()
    };
    let all = || {
        let groups = references.motions.iter();
        let motions = groups.flat_map(|(group, files)| files.iter().map(move |one| (group, one)));
        motions.filter(|(_, motion)| !motion.file.is_empty())
    };
    let mut files: HashMap<String, Vec<&str>> = HashMap::new();
    for (_, motion) in all() {
        let named = files.entry(stem(&motion.file)).or_default();
        if !named.contains(&motion.file.as_str()) {
            named.push(&motion.file);
        }
    }
    let mut names = Vec::new();
    for (group, motion) in all() {
        let name = stem(&motion.file);
        let name = match files[&name].len() {
            1 => name,
            _ => format!("{group}/{name}"),
        };
        if !names.iter().any(|(known, _)| *known == name) {
            names.push((name, motion.file.clone()));
        }
    }
    names
}

/// A `.exp3.json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Expression {
    #[serde(default)]
    pub(crate) parameters: Vec<ExpressionParameter>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct ExpressionParameter {
    pub(crate) id: String,
    pub(crate) value: f32,
    #[serde(default)]
    pub(crate) blend: Blend,
}

/// How an expression changes a parameter.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub(crate) enum Blend {
    #[default]
    Add,
    Multiply,
    Overwrite,
}

/// A `.motion3.json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Motion {
    pub(crate) meta: MotionMeta,
    #[serde(default)]
    pub(crate) curves: Vec<CurveFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct MotionMeta {
    pub(crate) duration: f32,
    /// The handles of its curves lie at thirds of the way.
    #[serde(default)]
    pub(crate) are_beziers_restricted: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct CurveFile {
    pub(crate) target: String,
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) segments: Vec<f32>,
}

/// How a value goes over the time of a motion.
#[derive(Debug, Clone, Default)]
pub(crate) struct Curve {
    start: [f32; 2],
    ways: Vec<Way>,
}

/// How it gets to its next point, given by time and value.
#[derive(Debug, Clone, Copy)]
enum Way {
    Straight([f32; 2]),
    Bent([[f32; 2]; 3], bool),
    /// It stays, and is there at once.
    Late([f32; 2]),
    /// It is there at once, and stays.
    Early([f32; 2]),
}

impl Way {
    fn end(&self) -> [f32; 2] {
        match *self {
            Way::Straight(end) | Way::Late(end) | Way::Early(end) => end,
            Way::Bent([_, _, end], _) => end,
        }
    }
}

impl Curve {
    /// The numbers a file has for it: the first point, then for each way its
    /// kind and its points.
    pub(crate) fn new(numbers: &[f32], restricted: bool) -> Option<Self> {
        let point = |at: usize| Some([*numbers.get(at)?, *numbers.get(at + 1)?]);
        let mut curve = Self {
            start: point(0)?,
            ways: Vec::new(),
        };
        let mut at = 2;
        while let Some(&kind) = numbers.get(at) {
            at += 1;
            let way = match kind as i32 {
                0 => Way::Straight(point(at)?),
                1 => {
                    let points = [point(at)?, point(at + 2)?, point(at + 4)?];
                    at += 4;
                    Way::Bent(points, restricted)
                }
                2 => Way::Late(point(at)?),
                3 => Way::Early(point(at)?),
                _ => return None,
            };
            at += 2;
            curve.ways.push(way);
        }
        Some(curve)
    }

    pub(crate) fn at(&self, time: f32) -> f32 {
        let mut from = self.start;
        for way in &self.ways {
            let end = way.end();
            if time >= end[0] {
                from = end;
                continue;
            }
            if time <= from[0] {
                return match way {
                    Way::Early(_) if time == from[0] => end[1],
                    _ => from[1],
                };
            }
            let share = (time - from[0]) / (end[0] - from[0]).max(1e-6);
            return match *way {
                Way::Straight(_) => from[1] + (end[1] - from[1]) * share,
                Way::Late(_) => from[1],
                Way::Early(_) => end[1],
                Way::Bent([a, b, _], restricted) => {
                    let along = |side: usize, t: f32| {
                        let back = 1.0 - t;
                        from[side] * back * back * back
                            + 3.0 * a[side] * back * back * t
                            + 3.0 * b[side] * back * t * t
                            + end[side] * t * t * t
                    };
                    if restricted {
                        return along(1, share);
                    }
                    // Time only goes on, so that halving finds the place.
                    let (mut low, mut high) = (0.0, 1.0);
                    for _ in 0..20 {
                        let middle = (low + high) / 2.0;
                        if along(0, middle) < time {
                            low = middle;
                        } else {
                            high = middle;
                        }
                    }
                    along(1, (low + high) / 2.0)
                }
            };
        }
        from[1]
    }
}

/// A `.pose3.json`: of the parts in each group, one is to be seen.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Pose {
    #[serde(default)]
    pub(crate) fade_in_time: Option<f32>,
    #[serde(default)]
    pub(crate) groups: Vec<Vec<PosePart>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PosePart {
    pub(crate) id: String,
    /// Those that are as opaque as it is.
    #[serde(default)]
    pub(crate) link: Vec<String>,
}

/// A `.physics3.json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Physics {
    #[serde(default)]
    pub(crate) meta: PhysicsMeta,
    #[serde(default)]
    pub(crate) physics_settings: Vec<PhysicsSetting>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PhysicsMeta {
    #[serde(default)]
    pub(crate) effective_forces: Forces,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(crate) struct Forces {
    pub(crate) wind: Point,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(crate) struct Point {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PhysicsSetting {
    pub(crate) input: Vec<PhysicsInput>,
    pub(crate) output: Vec<PhysicsOutput>,
    pub(crate) vertices: Vec<PhysicsVertex>,
    pub(crate) normalization: Normalization,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Named {
    pub(crate) id: String,
}

/// What a number of a string is about.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub(crate) enum Kind {
    X,
    Y,
    Angle,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PhysicsInput {
    pub(crate) source: Named,
    pub(crate) weight: f32,
    #[serde(rename = "Type")]
    pub(crate) kind: Kind,
    #[serde(default)]
    pub(crate) reflect: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PhysicsOutput {
    pub(crate) destination: Named,
    pub(crate) vertex_index: usize,
    pub(crate) scale: f32,
    pub(crate) weight: f32,
    #[serde(rename = "Type")]
    pub(crate) kind: Kind,
    #[serde(default)]
    pub(crate) reflect: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct PhysicsVertex {
    pub(crate) mobility: f32,
    pub(crate) delay: f32,
    pub(crate) acceleration: f32,
    pub(crate) radius: f32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Normalization {
    pub(crate) position: Range,
    pub(crate) angle: Range,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Range {
    pub(crate) minimum: f32,
    pub(crate) default: f32,
    pub(crate) maximum: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_goes_as_its_file_says() {
        let numbers = [
            0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0, 5.0, 3.0, 3.0, -1.0, 1.0, 3.0, 0.0, 4.0, 1.0, 4.0,
            1.0,
        ];
        let curve = Curve::new(&numbers, false).expect("a curve");
        let seen = [0.0, 0.5, 1.5, 2.0, 2.5, 3.0, 4.0, 9.0].map(|time| curve.at(time));
        assert_eq!(seen, [0.0, 1.0, 2.0, -1.0, -1.0, -1.0, 1.0, 1.0]);
        // Both ways of reading a bent one meet where its handles are at thirds.
        let bent = [0.0, 0.0, 1.0, 1.0, 0.0, 2.0, 6.0, 3.0, 6.0];
        let [free, bound] = [false, true].map(|bound| Curve::new(&bent, bound).expect("a curve"));
        assert!((free.at(1.5) - 3.0).abs() < 1e-3 && (bound.at(1.5) - 3.0).abs() < 1e-3);
        assert!(Curve::new(&[0.0, 0.0, 7.0], false).is_none());
    }

    #[test]
    fn motions_have_the_names_of_their_files() {
        let references = r#"{ "Moc": "a.moc3", "Motions": {
            "Idle": [{ "File": "motions/idle.motion3.json" }, { "File": "a/hit.motion3.json" }],
            "Tap": [{ "File": "b/hit.motion3.json" }, { "File": "motions/idle.motion3.json" }]
        } }"#;
        let names = motion_names(&parse("a", references.as_bytes()).expect("references"));
        let names: Vec<_> = names.iter().map(|(name, _)| &name[..]).collect();
        assert_eq!(names, ["idle", "Idle/hit", "Tap/hit"]);
    }
}
