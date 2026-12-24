//! `animations/<name>.yaml`: how a character, a prop or the camera moves by
//! itself.

use std::fmt::Write as _;

use kuroko_script::{Code, Diagnostic, ast::EASINGS, duration_ms, format_duration};
use serde::{Deserialize, Serialize};

use crate::data::DataFile;

/// The folder of a project's animations.
pub const ANIMATIONS: &str = "animations/";
pub(crate) const ANIMATION_SUFFIX: &str = ".yaml";
/// The curve to a key that names none, in a file that names none.
const EASE: &str = "ease_in_out";

/// A color a picture is multiplied by, written `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Tint(pub [u8; 3]);

impl Tint {
    /// The one that changes nothing.
    pub const NONE: Self = Self([255; 3]);

    /// Reads `#rrggbb`.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
        let channel = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
        Some(Self([channel(0)?, channel(2)?, channel(4)?]))
    }

    /// Both, one through the other.
    pub fn over(self, other: Self) -> Self {
        let channel = |i: usize| {
            let both = u32::from(self.0[i]) * u32::from(other.0[i]);
            ((both + 127) / 255) as u8
        };
        Self([channel(0), channel(1), channel(2)])
    }
}

impl std::fmt::Display for Tint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}

impl From<Tint> for String {
    fn from(tint: Tint) -> Self {
        tint.to_string()
    }
}

impl TryFrom<String> for Tint {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text).ok_or_else(|| format!("`{text}` is not a color such as `#ffcc88`"))
    }
}

/// A value at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Key<T> {
    /// In milliseconds from the start.
    pub at: u32,
    /// What it is then.
    pub value: T,
    /// The curve that leads to it from the key before: one of [`EASINGS`]
    /// but `spring`, whose end is not its own to choose.
    pub ease: String,
}

/// An animation of the project's: what is added to where something stands,
/// and what its size, its opacity and its colors are multiplied by, over time.
///
/// A track that says nothing about the start begins with what changes
/// nothing. After its last key a track stays where it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Keyframes {
    /// How long it takes, or one round of one that repeats.
    pub duration_ms: u32,
    /// Whether it repeats until something else is asked for.
    #[serde(rename = "loop", skip_serializing_if = "std::ops::Not::not")]
    pub looped: bool,
    /// To the right, in widths of the stage.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub x: Vec<Key<f64>>,
    /// Downwards, in heights of the stage.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub y: Vec<Key<f64>>,
    /// A factor on its size, or on the zoom of the camera.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scale: Vec<Key<f64>>,
    /// How far it turns, in degrees; clockwise is positive.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rotate: Vec<Key<f64>>,
    /// A factor on its opacity.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opacity: Vec<Key<f64>>,
    /// A color over it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tint: Vec<Key<Tint>>,
}

/// Where a [`Keyframes`] leaves what it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// Added to the place, in widths of the stage.
    pub x: f64,
    /// Added to the place, in heights of the stage.
    pub y: f64,
    /// A factor on the size.
    pub scale: f64,
    /// Added to the angle, in degrees.
    pub rotate: f64,
    /// A factor on the opacity.
    pub opacity: f64,
    /// A color over it.
    pub tint: Tint,
}

impl Keyframes {
    /// Where it ends.
    pub fn rest(&self) -> Rest {
        let last = |track: &[Key<f64>], rest| track.last().map_or(rest, |key| key.value);
        Rest {
            x: last(&self.x, 0.0),
            y: last(&self.y, 0.0),
            scale: last(&self.scale, 1.0),
            rotate: last(&self.rotate, 0.0),
            opacity: last(&self.opacity, 1.0),
            tint: self.tint.last().map_or(Tint::NONE, |key| key.value),
        }
    }

    /// Reads the text of a file.
    pub fn parse(path: &str, text: &str) -> Result<Self, Vec<Diagnostic>> {
        let mut diagnostics = Vec::new();
        let file = DataFile::new(path, text.to_owned());
        match Self::read(&file, &mut diagnostics) {
            Some(read) if diagnostics.is_empty() => Ok(read),
            _ => Err(diagnostics),
        }
    }

    pub(crate) fn read(file: &DataFile, diagnostics: &mut Vec<Diagnostic>) -> Option<Self> {
        let written: Written = match file.yaml() {
            Ok(written) => written,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                return None;
            }
        };
        let mut reader = Reader {
            file,
            ease: written.ease.as_deref().unwrap_or(EASE),
            last: 0,
            diagnostics,
        };
        reader.curve("ease", reader.ease);
        let tracks = written.tracks;
        let near = -3.0..=3.0;
        let mut read = Self {
            duration_ms: 0,
            looped: written.looped,
            x: reader.track("x", tracks.x, 0.0, Some(near.clone())),
            y: reader.track("y", tracks.y, 0.0, Some(near)),
            scale: reader.track("scale", tracks.scale, 1.0, Some(0.01..=10.0)),
            rotate: reader.track("rotate", tracks.rotate, 0.0, Some(-3600.0..=3600.0)),
            opacity: reader.track("opacity", tracks.opacity, 1.0, Some(0.0..=1.0)),
            tint: reader.track("tint", tracks.tint, Tint::NONE, None::<RangeOf<Tint>>),
        };
        let last = reader.last;
        let duration = match &written.duration {
            Some(time) => time.ms().unwrap_or_else(|| {
                reader.report("duration", "a `duration` is written `1.5s` or `800ms`");
                last
            }),
            None => last,
        };
        if duration < last {
            reader.report("duration", "a key comes after the end of the `duration`");
        } else if duration == 0 {
            reader.report("tracks", "an animation has a key after its start");
        }
        read.duration_ms = duration.max(last).max(1);
        Some(read)
    }

    /// The text of a file that reads as this one.
    pub fn write(&self) -> String {
        let mut text = String::new();
        if self.looped {
            text.push_str("loop: true\n");
        }
        let _ = writeln!(text, "duration: {}", format_duration(self.duration_ms));
        text.push_str("tracks:\n");
        write_track(&mut text, "x", &self.x, &0.0);
        write_track(&mut text, "y", &self.y, &0.0);
        write_track(&mut text, "scale", &self.scale, &1.0);
        write_track(&mut text, "rotate", &self.rotate, &0.0);
        write_track(&mut text, "opacity", &self.opacity, &1.0);
        let tint: Vec<Key<String>> = self.tint.iter().map(quoted).collect();
        write_track(&mut text, "tint", &tint, &format!("\"{}\"", Tint::NONE));
        text
    }
}

fn quoted(key: &Key<Tint>) -> Key<String> {
    Key {
        at: key.at,
        value: format!("\"{}\"", key.value),
        ease: key.ease.clone(),
    }
}

fn write_track<T: std::fmt::Display + PartialEq>(
    text: &mut String,
    name: &str,
    keys: &[Key<T>],
    rest: &T,
) {
    if keys.is_empty() {
        return;
    }
    let _ = writeln!(text, "  {name}:");
    for (i, Key { at, value, ease }) in keys.iter().enumerate() {
        // The start that changes nothing is there anyway.
        if i == 0 && *at == 0 && value == rest && keys.len() > 1 {
            continue;
        }
        let at = format_duration(*at);
        let ease = match ease.as_str() {
            EASE => String::new(),
            ease => format!(", ease: {ease}"),
        };
        let _ = writeln!(text, "    - {{ at: {at}, value: {value}{ease} }}");
    }
}

/// The file as it is written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    duration: Option<Time>,
    #[serde(rename = "loop", default)]
    looped: bool,
    ease: Option<String>,
    tracks: Tracks,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Tracks {
    x: Vec<WrittenKey<f64>>,
    y: Vec<WrittenKey<f64>>,
    scale: Vec<WrittenKey<f64>>,
    rotate: Vec<WrittenKey<f64>>,
    opacity: Vec<WrittenKey<f64>>,
    tint: Vec<WrittenKey<Tint>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenKey<T> {
    at: Time,
    value: T,
    ease: Option<String>,
}

/// `0.5s`, `500ms`, or a plain `0`.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum Time {
    Number(f64),
    Text(String),
}

impl Time {
    pub(crate) fn ms(&self) -> Option<u32> {
        match self {
            Time::Number(number) => (*number == 0.0).then_some(0),
            Time::Text(text) => duration_ms(text),
        }
    }
}

type RangeOf<T> = std::ops::RangeInclusive<T>;

struct Reader<'a> {
    file: &'a DataFile,
    ease: &'a str,
    /// The time of the last key so far.
    last: u32,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Reader<'_> {
    fn report(&mut self, key: &str, message: impl Into<String>) {
        let found = self.file.at_key(Code::Syntax, key, message);
        self.diagnostics.push(found);
    }

    fn curve(&mut self, key: &str, ease: &str) {
        let known = EASINGS.iter().filter(|name| **name != "spring");
        if !known.clone().any(|known| *known == ease) {
            let known: Vec<_> = known.copied().collect();
            let message = format!("`{ease}` is no curve; use one of {}", known.join(", "));
            self.report(key, message);
        }
    }

    fn track<T: Clone + PartialOrdOrNot + std::fmt::Display>(
        &mut self,
        name: &str,
        keys: Vec<WrittenKey<T>>,
        rest: T,
        range: Option<RangeOf<T>>,
    ) -> Vec<Key<T>> {
        let mut read: Vec<Key<T>> = Vec::with_capacity(keys.len() + 1);
        for WrittenKey { at, value, ease } in keys {
            let Some(at) = at.ms() else {
                self.report(
                    name,
                    format!("in `{name}`: `at` is written `1.5s` or `800ms`"),
                );
                continue;
            };
            if let Some(range) = &range
                && !value.within(range)
            {
                let (low, high) = (range.start(), range.end());
                let message = format!("in `{name}`: {value} is not between {low} and {high}");
                self.report(name, message);
            }
            if let Some(ease) = &ease {
                self.curve(name, ease);
            }
            if read.last().is_some_and(|before| before.at >= at) {
                self.report(
                    name,
                    format!("in `{name}`: each key is later than the one before"),
                );
                continue;
            }
            if read.is_empty() && at > 0 {
                read.push(Key {
                    at: 0,
                    value: rest.clone(),
                    ease: self.ease.to_owned(),
                });
            }
            self.last = self.last.max(at);
            read.push(Key {
                at,
                value,
                ease: ease.unwrap_or_else(|| self.ease.to_owned()),
            });
        }
        read
    }
}

/// What a track can hold: numbers have ends, colors have none.
trait PartialOrdOrNot: Sized {
    fn within(&self, range: &RangeOf<Self>) -> bool;
}

impl PartialOrdOrNot for f64 {
    fn within(&self, range: &RangeOf<Self>) -> bool {
        range.contains(self)
    }
}

impl PartialOrdOrNot for Tint {
    fn within(&self, _: &RangeOf<Self>) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOD: &str = "\
ease: ease_out
tracks:
  y:
    - { at: 0.2s, value: 0.02 }
    - { at: 500ms, value: 0, ease: ease_in }
  rotate:
    - { at: 0, value: 4 }
    - { at: 0.5s, value: -4 }
  tint:
    - { at: 0.4s, value: \"#ff8800\" }
";

    #[test]
    fn a_track_starts_with_what_changes_nothing() {
        let nod = Keyframes::parse("animations/nod.yaml", NOD).unwrap();
        assert_eq!((nod.duration_ms, nod.looped), (500, false));
        let y: Vec<_> = nod
            .y
            .iter()
            .map(|key| (key.at, key.value, &*key.ease))
            .collect();
        assert_eq!(
            y,
            [
                (0, 0.0, "ease_out"),
                (200, 0.02, "ease_out"),
                (500, 0.0, "ease_in")
            ]
        );
        assert_eq!(nod.rotate[0].value, 4.0);
        let rest = nod.rest();
        assert_eq!((rest.y, rest.rotate, rest.scale), (0.0, -4.0, 1.0));
        assert_eq!(rest.tint, Tint([255, 136, 0]));
    }

    #[test]
    fn what_is_written_reads_the_same() {
        let nod = Keyframes::parse("a.yaml", NOD).unwrap();
        let again = Keyframes::parse("a.yaml", &nod.write()).unwrap();
        // Curves at the start lead nowhere.
        let ends = |read: &Keyframes| (read.y[1..].to_vec(), read.tint[1..].to_vec());
        assert_eq!(ends(&again), ends(&nod));
        assert_eq!(again.rotate, nod.rotate);
        assert_eq!(again.duration_ms, nod.duration_ms);
    }

    #[test]
    fn mistakes_are_told() {
        for (text, message) in [
            (
                "tracks: { y: [{ at: 1, value: 2 }] }",
                "`at` is written `1.5s`",
            ),
            (
                "tracks: { y: [{ at: 1s, value: 9 }] }",
                "not between -3 and 3",
            ),
            (
                "tracks: { y: [{ at: 1s, value: 1 }, { at: 0.5s, value: 1 }] }",
                "later than",
            ),
            (
                "tracks: { y: [{ at: 1s, value: 1, ease: spring }] }",
                "is no curve",
            ),
            (
                "tracks: { tint: [{ at: 1s, value: red }] }",
                "is not a color",
            ),
            ("tracks: { z: [] }", "unknown field `z`"),
            (
                "tracks: { y: [{ at: 0s, value: 1 }] }",
                "a key after its start",
            ),
            (
                "duration: 1s\ntracks: { y: [{ at: 2s, value: 1 }] }",
                "after the end",
            ),
        ] {
            let found = Keyframes::parse("a.yaml", text).unwrap_err();
            let found: Vec<_> = found.iter().map(|found| &*found.message).collect();
            assert!(found.join("\n").contains(message), "{text}: {found:?}");
        }
    }
}
