//! `assets/particles/<name>.yaml`: what falls and floats over the stage.

use kuroko_script::{Code, Diagnostic, diagnostic::did_you_mean};
use serde::{Deserialize, Serialize};

use crate::{
    data::DataFile,
    keyframes::{Time, Tint},
};

pub(crate) const PARTICLE_FOLDER: &str = "assets/particles/";
pub(crate) const PARTICLE_SUFFIX: &str = ".yaml";
/// How many pictures the pieces of one kind can have: the stage has room for
/// so many at once.
const PICTURES: usize = 3;
/// How many pieces there can be.
const AMOUNT: u32 = 2000;

/// What a piece without a picture looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceShape {
    /// A thin line along its way, as rain.
    Streak,
    /// A soft round dot, as snow.
    #[default]
    Flake,
    /// A petal with a notch.
    Petal,
    /// A point of light.
    Mote,
}

/// What falls and floats over the stage. The place of each piece follows from
/// its number and the time, so two pictures of the same moment are the same.
///
/// Lengths are in heights of the stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Particles {
    /// The pictures the pieces have, in turn; `shape` without any.
    pub pictures: Vec<String>,
    /// What a piece without a picture looks like.
    pub shape: PieceShape,
    /// How many there are at full intensity.
    pub amount: u32,
    /// How far they go in a second, to the right and down.
    pub drift: (f64, f64),
    /// Between which factors the speed of each one is.
    pub speed: (f64, f64),
    /// How far they sway to both sides.
    pub sway: f64,
    /// How long it takes to sway to both sides and back, in milliseconds.
    pub sway_ms: u32,
    /// How fast the fastest ones turn, in degrees a second, either way.
    pub spin: f64,
    /// Whether they show their edges as they turn over.
    pub tumble: bool,
    /// How high the smallest and the largest are.
    pub size: (f64, f64),
    /// Between which depths they are: 0 is where the characters stand, 1 is at
    /// the reader and -1 as far behind.
    pub depth: (f64, f64),
    /// Between which colors theirs are.
    pub colors: (Tint, Tint),
    /// How opaque they are farthest from the characters, and beside them.
    pub opacity: (f64, f64),
    /// How much they twinkle, from 0 to 1.
    pub glint: f64,
    /// Whether they light what is behind them more than they cover it.
    pub glow: bool,
}

const fn tint(rgb: u32) -> Tint {
    Tint([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            pictures: Vec::new(),
            shape: PieceShape::Flake,
            amount: 120,
            drift: (0.0, 0.1),
            speed: (0.7, 1.3),
            sway: 0.02,
            sway_ms: 6000,
            spin: 0.0,
            tumble: false,
            size: (0.02, 0.03),
            depth: (-0.9, 0.5),
            colors: (Tint::NONE, Tint::NONE),
            opacity: (0.6, 1.0),
            glint: 0.0,
            glow: false,
        }
    }
}

impl Particles {
    /// The names of what every game has.
    pub const PRESETS: [&str; 4] = ["rain", "snow", "sakura", "dust"];

    /// What every game has: `rain`, `snow`, `sakura` and `dust`.
    pub fn preset(name: &str) -> Option<Self> {
        let preset = match name {
            "rain" => Self {
                shape: PieceShape::Streak,
                amount: 520,
                drift: (-0.235, 2.35),
                speed: (0.85, 1.15),
                sway: 0.0,
                size: (0.07, 0.12),
                depth: (-1.1, 0.35),
                colors: (tint(0xd1e0f5), tint(0xd1e0f5)),
                opacity: (0.24, 0.6),
                ..Self::default()
            },
            "snow" => Self {
                amount: 420,
                drift: (-0.018, 0.0875),
                speed: (0.63, 1.37),
                sway: 0.02,
                sway_ms: 7850,
                size: (0.0056, 0.0104),
                depth: (-1.0, 0.5),
                colors: (tint(0xf5faff), tint(0xf5faff)),
                opacity: (0.5, 0.95),
                ..Self::default()
            },
            "sakura" => Self {
                shape: PieceShape::Petal,
                amount: 110,
                drift: (-0.055, 0.08),
                speed: (0.75, 1.25),
                sway: 0.035,
                sway_ms: 6280,
                spin: 52.0,
                tumble: true,
                size: (0.019, 0.029),
                depth: (-0.9, 0.55),
                colors: (tint(0xffe6f0), tint(0xf7b5cc)),
                opacity: (0.62, 0.96),
                ..Self::default()
            },
            "dust" => Self {
                shape: PieceShape::Mote,
                amount: 180,
                drift: (0.006, -0.008),
                speed: (1.0, 1.0),
                sway: 0.05,
                sway_ms: 23_000,
                size: (0.006, 0.0116),
                depth: (-0.8, 0.55),
                colors: (tint(0xffebc2), tint(0xffebc2)),
                opacity: (0.35, 0.85),
                glint: 0.38,
                glow: true,
                ..Self::default()
            },
            _ => return None,
        };
        Some(preset)
    }

    pub(crate) fn read(file: &DataFile, diagnostics: &mut Vec<Diagnostic>) -> Option<Self> {
        let written: Written = match file.yaml() {
            Ok(written) => written,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                return None;
            }
        };
        let mut report = |key: &str, message: String, help: Option<String>| {
            let mut found = file.at_key(Code::Syntax, key, message);
            found.help = help;
            diagnostics.push(found);
        };
        let base = match written.like.as_deref() {
            None => Self::default(),
            Some(name) => Self::preset(name).unwrap_or_else(|| {
                let meant = did_you_mean(name, Self::PRESETS);
                let help = match meant {
                    Some(known) => format!("did you mean `{known}`?"),
                    None => format!("use one of {}", Self::PRESETS.join(", ")),
                };
                report(
                    "like",
                    format!("there are no particles `{name}`"),
                    Some(help),
                );
                Self::default()
            }),
        };
        let folder = |picture: &String| match picture.starts_with("assets/") {
            true => picture.clone(),
            false => format!("{PARTICLE_FOLDER}{picture}"),
        };
        let pictures: Vec<_> = written.pictures.iter().map(folder).collect();
        if pictures.len() > PICTURES {
            let message = format!("particles have at most {PICTURES} `pictures`");
            report("pictures", message, None);
        }
        let sway_ms = match &written.sway_time {
            None => base.sway_ms,
            Some(time) => time.ms().filter(|ms| *ms > 0).unwrap_or_else(|| {
                let message = "`sway_time` is a duration such as `6s`".to_owned();
                report("sway_time", message, None);
                base.sway_ms
            }),
        };
        let read = Self {
            shape: written.shape.unwrap_or(base.shape),
            amount: written.amount.unwrap_or(base.amount),
            drift: written.drift.unwrap_or(base.drift),
            speed: written.speed.map_or(base.speed, Pair::both),
            sway: written.sway.unwrap_or(base.sway),
            sway_ms,
            spin: written.spin.unwrap_or(base.spin),
            tumble: written.tumble.unwrap_or(base.tumble),
            size: written.size.map_or(base.size, Pair::both),
            depth: written.depth.map_or(base.depth, Pair::both),
            // A picture has its own colors.
            colors: match written.color {
                Some(color) => color.both(),
                None if !pictures.is_empty() => (Tint::NONE, Tint::NONE),
                None => base.colors,
            },
            opacity: written.opacity.map_or(base.opacity, Pair::both),
            glint: written.glint.unwrap_or(base.glint),
            glow: written.glow.unwrap_or(base.glow),
            pictures,
        };
        let within = |(one, other): (f64, f64), low: f64, high: f64| {
            (low..=high).contains(&one) && (low..=high).contains(&other)
        };
        for (key, fine, what) in [
            (
                "amount",
                (1..=AMOUNT).contains(&read.amount),
                "between 1 and 2000",
            ),
            (
                "move",
                within(read.drift, -10.0, 10.0),
                "heights of the stage a second, to the right and down, up to 10",
            ),
            ("speed", within(read.speed, 0.0, 10.0), "between 0 and 10"),
            ("sway", (0.0..=2.0).contains(&read.sway), "between 0 and 2"),
            (
                "spin",
                (0.0..=3600.0).contains(&read.spin),
                "degrees a second, up to 3600",
            ),
            (
                "size",
                within(read.size, 0.001, 1.0),
                "heights of the stage, between 0.001 and 1",
            ),
            ("depth", within(read.depth, -3.0, 0.9), "between -3 and 0.9"),
            ("opacity", within(read.opacity, 0.0, 1.0), "between 0 and 1"),
            (
                "glint",
                (0.0..=1.0).contains(&read.glint),
                "between 0 and 1",
            ),
        ] {
            if !fine {
                report(key, format!("`{key}` is {what}"), None);
            }
        }
        Some(read)
    }
}

/// The file as it is written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    /// One of what every game has: what the file leaves out is as there.
    like: Option<String>,
    #[serde(default)]
    pictures: Vec<String>,
    shape: Option<PieceShape>,
    amount: Option<u32>,
    #[serde(rename = "move")]
    drift: Option<(f64, f64)>,
    speed: Option<Pair<f64>>,
    sway: Option<f64>,
    sway_time: Option<Time>,
    spin: Option<f64>,
    tumble: Option<bool>,
    size: Option<Pair<f64>>,
    depth: Option<Pair<f64>>,
    color: Option<Pair<Tint>>,
    opacity: Option<Pair<f64>>,
    glint: Option<f64>,
    glow: Option<bool>,
}

/// One value for all, or two that the pieces are between.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Pair<T> {
    One(T),
    Two(T, T),
}

impl<T: Copy> Pair<T> {
    fn both(self) -> (T, T) {
        match self {
            Pair::One(one) => (one, one),
            Pair::Two(one, other) => (one, other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Option<Particles>, Vec<String>) {
        let mut found = Vec::new();
        let file = DataFile::new("assets/particles/leaves.yaml", text.to_owned());
        let read = Particles::read(&file, &mut found);
        (read, found.into_iter().map(|found| found.message).collect())
    }

    #[test]
    fn a_file_starts_from_what_every_game_has() {
        let (leaves, found) = read(
            "like: sakura\npictures: [leaf.png, assets/props/twig.png]\namount: 40\n\
             size: 0.05\nmove: [0.1, 0.2]\nopacity: [0.5, 1]\n",
        );
        assert_eq!(found, [""; 0]);
        let leaves = leaves.unwrap();
        let pictures = ["assets/particles/leaf.png", "assets/props/twig.png"];
        assert_eq!(leaves.pictures, pictures);
        assert_eq!((leaves.amount, leaves.size), (40, (0.05, 0.05)));
        assert_eq!((leaves.tumble, leaves.colors.0), (true, Tint::NONE));
    }

    #[test]
    fn mistakes_are_told() {
        for (text, message) in [
            ("like: snwo", "there are no particles `snwo`"),
            ("amount: 9000", "`amount` is between 1 and 2000"),
            ("pictures: [a, b, c, d]", "at most 3"),
            ("colour: \"#ffffff\"", "unknown field `colour`"),
        ] {
            let (_, found) = read(text);
            assert!(found.join("\n").contains(message), "{text}: {found:?}");
        }
    }
}
