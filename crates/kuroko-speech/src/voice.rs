//! Whose voice it is, and how it speaks.

use serde::{Deserialize, Serialize};

/// A voice this system has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voice {
    /// What the system calls it by.
    pub id: String,
    /// What people call it.
    pub name: String,
    /// The language it speaks, such as `en-GB`.
    pub language: String,
}

/// How a text is said.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Manner {
    /// The language of the text, such as `en`.
    pub language: String,
    /// The [`Voice::id`] the listener prefers. One of another language than
    /// the text does not read it.
    #[serde(default)]
    pub voice: Option<String>,
    /// How fast, as a multiple of what is usual.
    #[serde(default = "usual")]
    pub speed: f32,
    /// How loud, from 0 to 1.
    #[serde(default = "usual")]
    pub volume: f32,
}

fn usual() -> f32 {
    1.0
}

/// How well a voice of the language `of` reads the language `text`: 0 for not
/// at all, 2 for the same.
fn fit(of: &str, text: &str) -> u8 {
    let plain = |tag: &str| tag.replace('_', "-").to_ascii_lowercase();
    let (of, text) = (plain(of), plain(text));
    let first = |tag: &str| tag.split('-').next().unwrap_or_default().to_owned();
    if of == text {
        2
    } else {
        u8::from(first(&of) == first(&text))
    }
}

/// The voice that says something in this manner: the one the listener
/// prefers, else the system's `own`, else any that knows the language. `None`
/// leaves it to the system.
pub(crate) fn pick<'a>(
    voices: &'a [Voice],
    own: Option<&str>,
    manner: &Manner,
) -> Option<&'a Voice> {
    let known = |id: Option<&str>| {
        voices
            .iter()
            .find(|voice| Some(voice.id.as_str()) == id)
            .filter(|voice| fit(&voice.language, &manner.language) > 0)
    };
    let own = known(own);
    if let Some(voice) = known(manner.voice.as_deref()) {
        return Some(voice);
    }
    let best = voices
        .iter()
        .map(|voice| fit(&voice.language, &manner.language))
        .max()
        .filter(|best| *best > 0)?;
    own.filter(|own| fit(&own.language, &manner.language) == best)
        .or_else(|| {
            voices
                .iter()
                .find(|voice| fit(&voice.language, &manner.language) == best)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_by_who_knows_its_language() {
        let voices = [
            ("a", "en-US"),
            ("b", "ja-JP"),
            ("c", "en-GB"),
            ("d", "zh-CN"),
            ("e", "zh-TW"),
        ]
        .map(|(id, language)| Voice {
            id: id.to_owned(),
            name: id.to_owned(),
            language: language.to_owned(),
        });
        let who = |language: &str, voice: Option<&str>| {
            let manner = Manner {
                language: language.to_owned(),
                voice: voice.map(str::to_owned),
                speed: 1.0,
                volume: 1.0,
            };
            pick(&voices, Some("c"), &manner).map(|voice| voice.id.as_str())
        };
        assert_eq!(who("en", None), Some("c"), "the system's own");
        assert_eq!(who("en-US", None), Some("a"), "the same country");
        assert_eq!(who("en", Some("a")), Some("a"), "the listener's");
        assert_eq!(
            who("ja", Some("a")),
            Some("b"),
            "not one who cannot read it"
        );
        assert_eq!(who("zh-TW", None), Some("e"));
        assert_eq!(who("zh_cn", None), Some("d"));
        assert_eq!(who("fr", None), None);
        assert_eq!(who("en", Some("gone")), Some("c"));
    }
}
