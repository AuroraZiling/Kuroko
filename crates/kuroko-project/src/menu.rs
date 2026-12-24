//! The words of the player's menus, and those a game brings in their place.

use std::{collections::BTreeSet, sync::LazyLock};

use indexmap::IndexMap;
use kuroko_script::{Code, diagnostic::did_you_mean};
use serde::{Deserialize, Serialize};

use crate::translation::{OptionText, outdated};

/// The words of the menus in English, by key, in the order translators read
/// them. A `%{name}` in one stands for what the player fills in.
static WORDS: LazyLock<IndexMap<String, String>> = LazyLock::new(|| {
    let text = include_str!("../../../packages/kuroko-player-ui/locales/en.json");
    serde_json::from_str(text).expect("the player's words are JSON")
});

/// The languages the menus speak by themselves. They are the files of
/// `packages/kuroko-player-ui/locales`; each serves all of its language.
pub const MENU_LANGUAGES: [&str; 10] = [
    "de", "en", "es", "fr", "ja", "ko", "pt-BR", "ru", "zh-CN", "zh-TW",
];

/// The words of the player's menus in English, by key.
pub fn menu_words() -> &'static IndexMap<String, String> {
    &WORDS
}

/// Whether the menus speak `language` without words from the game.
pub fn menus_speak(language: &str) -> bool {
    let first = |tag: &str| tag.split('-').next().map(str::to_ascii_lowercase);
    let wanted = first(language);
    MENU_LANGUAGES.iter().any(|known| first(known) == wanted)
}

/// Some words of the menus as a game has them in one language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MenuText {
    /// The words alone.
    Words(String),
    /// Beside the English they are made from, as `kuroko i18n extract` writes
    /// them.
    Entry(OptionText),
}

impl MenuText {
    /// The words; empty while they are to be made.
    pub fn text(&self) -> &str {
        match self {
            Self::Words(text) => text,
            Self::Entry(entry) => &entry.text,
        }
    }

    /// This beside the English there is now.
    fn beside(self, now: &str) -> Self {
        let had = match self {
            Self::Words(text) => OptionText {
                text,
                ..OptionText::default()
            },
            Self::Entry(entry) => entry,
        };
        Self::Entry(OptionText {
            was: outdated(&had.text, &had.source, had.was, now),
            text: had.text,
            source: now.to_owned(),
        })
    }
}

/// The words of a game for the menus, by key.
pub type MenuWords = IndexMap<String, MenuText>;

/// What `had` says of the words the menus have now, in their order, and of
/// `all` of them the others too. What the menus no longer say goes `aside`.
pub(crate) fn merged(had: MenuWords, aside: &mut MenuWords, all: bool) -> MenuWords {
    let mut had = had;
    let mut words = MenuWords::new();
    for (key, now) in menu_words() {
        let made = had.shift_remove(key);
        let made = made.or_else(|| aside.shift_remove(key));
        let made = made.or_else(|| all.then(|| MenuText::Words(String::new())));
        if let Some(made) = made {
            words.insert(key.clone(), made.beside(now));
        }
    }
    aside.extend(had.into_iter().filter(|(_, made)| !made.text().is_empty()));
    words
}

/// What `text` has the player fill in.
fn filled(text: &str) -> BTreeSet<&str> {
    let parts = text.split("%{").skip(1);
    parts
        .filter_map(|part| Some(part.split_once('}')?.0))
        .collect()
}

/// What is wrong with the words of `key`: a code, a message and help.
pub(crate) fn problems(key: &str, made: &MenuText) -> Vec<(Code, String, Option<String>)> {
    let mut found = Vec::new();
    let Some(now) = menu_words().get(key) else {
        let near = did_you_mean(key, menu_words().keys().map(String::as_str));
        let help = near.map_or_else(
            || "`kuroko i18n extract --menu` writes all there are".to_owned(),
            |near| format!("did you mean `{near}`?"),
        );
        let message = format!("the menus have no words `{key}`");
        return vec![(Code::UnknownReference, message, Some(help))];
    };
    if made.text().is_empty() {
        return found;
    }
    let (wanted, has) = (filled(now), filled(made.text()));
    for name in has.difference(&wanted) {
        let message = format!("in `{key}`: the player does not fill in `%{{{name}}}` there");
        found.push((Code::Variable, message, None));
    }
    for name in wanted.difference(&has) {
        let message = format!("`{key}` leaves out `%{{{name}}}`");
        found.push((Code::Translation, message, None));
    }
    if let MenuText::Entry(entry) = made
        && (entry.was.is_some() || (!entry.source.is_empty() && entry.source != *now))
    {
        let message = format!("`{key}` was made from other words: it is now “{now}”");
        let help = "run `kuroko i18n extract`, translate it again, and take out its `was`";
        found.push((Code::Translation, message, Some(help.to_owned())));
    }
    found
}
