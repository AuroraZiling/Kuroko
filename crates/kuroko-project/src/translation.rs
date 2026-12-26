//! `locales/<language>.json`: what players read, in another language.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use indexmap::IndexMap;
use kuroko_script::{
    Code, Diagnostic, Span, Value,
    ast::{Block, BlockKind, Directive, Inline, InlineKind},
    format_line,
};
use serde::{Deserialize, Serialize};

use crate::{
    assets::AssetUse,
    collections::text_key,
    data::DataFile,
    menu::{MenuText, MenuWords, menus_speak, merged, problems},
    project::{Project, Scene},
    table::wrong_in_text,
};

/// The version of the format of `locales/*.json`.
pub const TRANSLATION_VERSION: u32 = 1;
pub(crate) const TRANSLATIONS: &str = "locales/";

/// Texts and their translations. An empty one is still to be made.
pub type Words = BTreeMap<String, String>;

/// What players read, in one language. `kuroko i18n extract` writes the texts,
/// and people or agents their translations.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    /// [`TRANSLATION_VERSION`].
    pub schema_version: u32,
    /// The language's tag, such as `ja` or `zh-CN`; the file is named after it.
    pub language: String,
    /// What the language calls itself, where Kuroko does not know it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The texts of the game.
    #[serde(default)]
    pub names: Words,
    /// Titles: of the game, its scenes, their labels, the endings, the music,
    /// the groups of the gallery, its replays and the entries of the glossary.
    #[serde(default)]
    pub titles: Words,
    /// The labels of the HUD.
    #[serde(default)]
    pub hud: Words,
    /// Why options cannot be chosen.
    #[serde(default)]
    pub hints: Words,
    /// Words of the player's own menus, by key: for a language they do not
    /// speak, or in place of theirs.
    #[serde(default, skip_serializing_if = "MenuWords::is_empty")]
    pub menu: MenuWords,
    /// The lines and menus, by frozen beat id, in the order of the scripts.
    #[serde(default)]
    pub beats: IndexMap<String, BeatText>,
    /// What the entries of the glossary say, by key.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub glossary: IndexMap<String, EntryText>,
    /// What the records of the collections say, by collection, record and
    /// field: `stations/ship/caption`.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub records: IndexMap<String, EntryText>,
    /// Translations of what the game no longer says. They come back with it.
    #[serde(default, skip_serializing_if = "Unused::is_empty")]
    pub unused: Unused,
}

/// One line or menu in another language.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeatText {
    /// Who says it, as the script writes them; only for translators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// The line as the script has it, its tags included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The line in this language, with the same tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The voice clip in this language, as scripts name one. An empty one
    /// leaves the script's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// What the script said when the line was translated, while it says
    /// something else now. Whoever has looked at the line again takes it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// The options of a menu, in the order of the script.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<OptionText>,
}

/// What an entry of the glossary or a record says in another language.
pub type EntryText = OptionText;

/// One option of a menu in another language, or one entry of the glossary, or
/// one text of a record.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionText {
    /// It as the script has it.
    pub source: String,
    /// It in this language.
    #[serde(default)]
    pub text: String,
    /// As [`BeatText::was`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
}

/// Translations of what the game no longer says.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[allow(missing_docs, reason = "as in `Translation`")]
pub struct Unused {
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub names: Words,
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub titles: Words,
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub hud: Words,
    #[serde(skip_serializing_if = "Words::is_empty")]
    pub hints: Words,
    #[serde(skip_serializing_if = "MenuWords::is_empty")]
    pub menu: MenuWords,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub beats: IndexMap<String, BeatText>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub glossary: IndexMap<String, EntryText>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub records: IndexMap<String, EntryText>,
}

impl Unused {
    /// Whether everything translated is in use.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many texts there are.
    pub fn len(&self) -> usize {
        let words = [&self.names, &self.titles, &self.hud, &self.hints];
        let words = words.iter().map(|words| words.len()).sum::<usize>();
        let entries = self.glossary.len() + self.records.len();
        words + self.menu.len() + self.beats.len() + entries
    }
}

/// How far a translation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Progress {
    /// How many texts there are.
    pub texts: usize,
    /// How many of them are not translated.
    pub missing: usize,
    /// How many were translated from other words than the script has now.
    pub outdated: usize,
}

impl BeatText {
    /// Whether some of it is translated.
    fn is_made(&self) -> bool {
        let made = |text: &Option<String>| text.as_ref().is_some_and(|text| !text.is_empty());
        made(&self.text)
            || made(&self.voice)
            || self.options.iter().any(|option| !option.text.is_empty())
    }
}

impl Translation {
    /// How far it is.
    pub fn progress(&self) -> Progress {
        let mut progress = Progress::default();
        let mut count = |text: &str, was: Option<&String>| {
            progress.texts += 1;
            progress.missing += usize::from(text.is_empty());
            progress.outdated += usize::from(was.is_some() && !text.is_empty());
        };
        for words in [&self.names, &self.titles, &self.hud, &self.hints] {
            for text in words.values() {
                count(text, None);
            }
        }
        for beat in self.beats.values() {
            if let Some(text) = &beat.text {
                count(text, beat.was.as_ref());
            }
            for option in &beat.options {
                count(&option.text, option.was.as_ref());
            }
        }
        for entry in self.glossary.values().chain(self.records.values()) {
            count(&entry.text, entry.was.as_ref());
        }
        // Where the menus have words of their own, an empty one stands for those.
        let own = menus_speak(&self.language);
        for made in self.menu.values() {
            if !own || !made.text().is_empty() {
                let was = match made {
                    MenuText::Words(_) => None,
                    MenuText::Entry(entry) => entry.was.as_ref(),
                };
                count(made.text(), was);
            }
        }
        progress
    }

    /// Adds what the menus say and this has no entry for, to be translated.
    pub fn add_menu(&mut self) {
        let had = std::mem::take(&mut self.menu);
        self.menu = merged(had, &mut self.unused.menu, true);
    }

    /// The words it has for the menus.
    pub fn menu_words(&self) -> impl Iterator<Item = (&str, &str)> {
        let words = self
            .menu
            .iter()
            .map(|(key, made)| (key.as_str(), made.text()));
        words.filter(|(_, text)| !text.is_empty())
    }

    /// What the language calls itself, for a player who looks for it.
    pub fn own_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| language_name(&self.language))
    }

    /// Whether it has nothing but a name and words for the menus.
    fn is_menu_only(&self) -> bool {
        let words = [&self.names, &self.titles, &self.hud, &self.hints];
        words.iter().all(|words| words.is_empty())
            && self.beats.is_empty()
            && self.glossary.is_empty()
            && self.records.is_empty()
    }

    /// Whether `file` is a translation this version reads, and named after its
    /// language.
    pub(crate) fn belongs_in(&self, file: &DataFile) -> Result<(), Box<Diagnostic>> {
        let wrong = |key, message| Err(Box::new(file.at_key(Code::Syntax, key, message)));
        let Self {
            schema_version: found,
            language,
            ..
        } = self;
        if *found != TRANSLATION_VERSION {
            let message =
                format!("version {found} is not supported; this is version {TRANSLATION_VERSION}");
            return wrong("schema_version", message);
        }
        if language_of(&file.path) != Some(language) {
            let message = format!("the file of the language `{language}` is `{language}.json`");
            return wrong("language", message);
        }
        Ok(())
    }
}

/// The language a file of `locales/` is for.
pub(crate) fn language_of(path: &str) -> Option<&str> {
    path.strip_prefix(TRANSLATIONS)?.strip_suffix(".json")
}

/// The file of a language, project-relative.
pub fn translation_file(language: &str) -> String {
    format!("{TRANSLATIONS}{language}.json")
}

/// Whether `text` looks like a language's tag, such as `ja` or `zh-CN`.
pub fn is_language(text: &str) -> bool {
    let mut parts = text.split('-');
    let first = parts.next().unwrap_or_default();
    (2..=3).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_alphabetic())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
        })
}

/// The languages Kuroko knows, by their tags, with what each calls itself.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("ar", "العربية"),
    ("bg", "Български"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("de", "Deutsch"),
    ("el", "Ελληνικά"),
    ("en", "English"),
    ("es", "Español"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fr", "Français"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hu", "Magyar"),
    ("id", "Bahasa Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("ms", "Bahasa Melayu"),
    ("nb", "Norsk bokmål"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("pt-BR", "Português (Brasil)"),
    ("ro", "Română"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("th", "ไทย"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("ur", "اردو"),
    ("vi", "Tiếng Việt"),
    ("zh", "中文"),
    ("zh-CN", "简体中文"),
    ("zh-HK", "繁體中文（香港）"),
    ("zh-Hans", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("zh-TW", "繁體中文"),
];

/// What a language calls itself; its tag when Kuroko does not know it.
pub fn language_name(tag: &str) -> String {
    let known = |tag: &str| {
        let found = LANGUAGES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(tag));
        found.map(|(_, own)| (*own).to_owned())
    };
    known(tag)
        .or_else(|| {
            let (language, rest) = tag.split_once('-')?;
            Some(format!("{} ({rest})", known(language)?))
        })
        .unwrap_or_else(|| tag.to_owned())
}

/// Everything players read, as the project has it.
#[derive(Default)]
pub(crate) struct Texts<'a> {
    names: BTreeSet<&'a str>,
    titles: BTreeSet<&'a str>,
    hud: BTreeSet<&'a str>,
    hints: BTreeSet<&'a str>,
    /// The beats with text, in the order of the scripts.
    pub(crate) beats: Vec<Said<'a>>,
    /// What the glossary says, by key.
    glossary: Vec<(&'a str, &'a str)>,
    /// What the records say to players, by the key of each text.
    pub(crate) records: Vec<Told<'a>>,
}

/// A text of a record.
pub(crate) struct Told<'a> {
    pub(crate) key: String,
    pub(crate) text: &'a str,
    /// The record's file, and the field.
    pub(crate) file: &'a str,
    pub(crate) field: &'a str,
}

/// A beat with text.
pub(crate) struct Said<'a> {
    pub(crate) scene: &'a Scene,
    pub(crate) id: Option<&'a str>,
    /// Who says it, as the script writes them, and as players see them.
    pub(crate) speaker: Option<&'a str>,
    pub(crate) name: Option<&'a str>,
    /// The expression they change to.
    pub(crate) expression: Option<&'a str>,
    /// One text for a line, one for each option of a menu.
    pub(crate) texts: Vec<&'a [Inline]>,
    pub(crate) menu: bool,
    /// The voice the script gives it.
    pub(crate) voice: Option<&'a str>,
}

impl<'a> Texts<'a> {
    pub(crate) fn of(project: &'a Project) -> Self {
        let mut texts = Self {
            names: project.cast.iter().map(|card| card.name.as_str()).collect(),
            titles: BTreeSet::from([project.manifest.title.as_str()]),
            hud: BTreeSet::new(),
            hints: BTreeSet::new(),
            beats: Vec::new(),
            glossary: Vec::new(),
            records: Vec::new(),
        };
        for (name, collection) in &project.collections {
            let fields = collection.spec.fields.iter();
            let read: Vec<_> = fields.filter(|(_, field)| field.localized).collect();
            // Their order can change, and the file of a translation need not.
            let mut records: Vec<_> = collection.records.iter().collect();
            records.sort_by(|a, b| a.id.cmp(&b.id));
            for record in records {
                for (field, _) in &read {
                    if let Some(Value::String(text)) = record.values.get(*field)
                        && !text.trim().is_empty()
                    {
                        texts.records.push(Told {
                            key: text_key(name, &record.id, field),
                            text,
                            file: &record.file,
                            field,
                        });
                    }
                }
            }
        }
        for entry in &project.glossary {
            texts.titles.insert(&entry.title);
            if !entry.text.is_empty() {
                texts.glossary.push((&entry.key, &entry.text));
            }
        }
        let manifest = &project.manifest;
        let groups = manifest.gallery.groups.iter();
        texts
            .titles
            .extend(groups.filter_map(|group| group.title.as_deref()));
        let replays = manifest.replays.iter();
        texts
            .titles
            .extend(replays.map(|replay| replay.title.as_str()));
        let music = manifest.music.values();
        texts
            .titles
            .extend(music.filter_map(|piece| piece.title.as_deref()));
        if project.theme.hud.enabled {
            let labels = project.theme.hud.items.iter();
            texts.hud.extend(labels.map(|item| item.label.as_str()));
        }
        for scene in project.scenes() {
            let header = scene.ast.frontmatter.as_ref();
            let title = header.and_then(|header| header.title.as_deref());
            texts.titles.extend(title);
            for label in &scene.ast.labels {
                texts.titles.extend(label.title.as_deref());
                texts.blocks(project, scene, &label.body, &mut None);
            }
        }
        // A name or a title may be empty, and says nothing then.
        for words in [
            &mut texts.names,
            &mut texts.titles,
            &mut texts.hud,
            &mut texts.hints,
        ] {
            words.retain(|text| !text.trim().is_empty());
        }
        texts
    }

    /// `voice`: an `@voice` belongs to the next line.
    fn blocks(
        &mut self,
        project: &'a Project,
        scene: &'a Scene,
        blocks: &'a [Block],
        voice: &mut Option<&'a str>,
    ) {
        for block in blocks {
            let mut said = Said {
                scene,
                id: block.id.as_ref().map(|id| id.id.as_str()),
                speaker: None,
                name: None,
                expression: None,
                texts: Vec::new(),
                menu: false,
                voice: None,
            };
            match &block.kind {
                BlockKind::Dialogue(dialogue) => {
                    let card = project.cast.resolve(&dialogue.speaker);
                    let name = dialogue.display_as.as_deref();
                    let name = name.or(card.map(|card| card.name.as_str()));
                    let name = name.unwrap_or(&dialogue.speaker);
                    self.names.insert(name);
                    said.speaker = Some(&dialogue.speaker);
                    said.name = Some(name);
                    said.expression = dialogue.expression.as_deref();
                    said.texts.push(&dialogue.text);
                    said.voice = dialogue.voice.as_deref().or(voice.take());
                }
                BlockKind::Narration(text) => {
                    said.texts.push(text);
                    said.voice = voice.take();
                }
                BlockKind::Choice(choice) => {
                    said.menu = true;
                    for option in &choice.options {
                        said.texts.push(&option.label);
                        let hint = option.disabled_if.as_ref();
                        let hint = hint.and_then(|disabled| disabled.hint.as_deref());
                        self.hints.extend(hint);
                    }
                }
                BlockKind::If(block) => {
                    for branch in &block.branches {
                        self.blocks(project, scene, &branch.body, voice);
                    }
                    continue;
                }
                BlockKind::Directive(directive) => {
                    for part in directive.parts() {
                        match part {
                            Directive::Voice { key, .. } => *voice = Some(key),
                            Directive::Ending { title, .. } => {
                                self.titles.extend(title.as_deref());
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
                BlockKind::Comment(_) | BlockKind::Invalid(_) => continue,
            }
            self.beats.push(said);
        }
    }
}

/// `text` as translators see it: as the script writes it, without the notes
/// between its words.
fn written(text: &[Inline]) -> String {
    fn without_notes(text: &[Inline]) -> Vec<Inline> {
        let kept = text
            .iter()
            .filter(|inline| !matches!(inline.kind, InlineKind::Comment(_)));
        kept.map(|inline| {
            let mut inline = inline.clone();
            if let Some(children) = inline.kind.children_mut() {
                *children = without_notes(children);
            }
            inline
        })
        .collect()
    }
    format_line(&without_notes(text))
}

impl Project {
    /// The translation into `language`.
    pub fn translation(&self, language: &str) -> Option<&Translation> {
        self.translations.get(language)
    }

    /// The languages with a file that could not be read: nothing the project
    /// says of them has what is in it, and whoever writes the file anew loses
    /// that.
    pub fn damaged_translations(&self) -> impl Iterator<Item = &str> {
        let languages = self.files.iter().filter_map(|file| language_of(file));
        languages.filter(|language| is_language(language) && self.translation(language).is_none())
    }

    /// Every translation, by language.
    pub fn translations(&self) -> impl Iterator<Item = &Translation> {
        self.translations.values()
    }

    /// The languages players can choose, the scripts' first: the ones the
    /// manifest offers and there is a translation for.
    pub fn languages(&self) -> Vec<&str> {
        let locales = &self.manifest.locales;
        let mut languages = vec![locales.default.as_str()];
        for language in &locales.supported {
            if self.translations.contains_key(language) && !languages.contains(&language.as_str()) {
                languages.push(language);
            }
        }
        languages
    }

    /// Where lines and menus have no frozen id, which a translation needs:
    /// by file, how many.
    pub fn unfrozen_texts(&self) -> BTreeMap<&str, usize> {
        let mut files = BTreeMap::new();
        for said in Texts::of(self).beats {
            if said.id.is_none() {
                *files.entry(said.scene.file.as_str()).or_default() += 1;
            }
        }
        files
    }

    /// The translation into `language` with every text the project has now:
    /// what is translated already stays, what is new is empty, and what the
    /// game no longer says is put aside. In the language of the scripts there
    /// is nothing but words for the menus.
    pub fn extract(&self, language: &str) -> Translation {
        let texts = match language == self.manifest.locales.default {
            true => Texts::default(),
            false => Texts::of(self),
        };
        let mut old = self.translations.get(language).cloned().unwrap_or_default();
        let mut unused = std::mem::take(&mut old.unused);
        let words = |used: BTreeSet<&str>, had: Words, aside: &mut Words| {
            let mut had = had;
            let used = used.into_iter().map(|text| {
                let made = had.remove(text).filter(|made| !made.is_empty());
                let made = made.or_else(|| aside.remove(text));
                (text.to_owned(), made.unwrap_or_default())
            });
            let used: Words = used.collect();
            aside.extend(had.into_iter().filter(|(_, made)| !made.is_empty()));
            used
        };
        let mut beats = IndexMap::new();
        for said in &texts.beats {
            let Some(id) = said.id else {
                continue;
            };
            let had = old.beats.shift_remove(id).filter(BeatText::is_made);
            let had = had.or_else(|| unused.beats.shift_remove(id));
            // Of two beats with one id, which is an error, the first counts.
            beats
                .entry(id.to_owned())
                .or_insert_with(|| said.merged(had.unwrap_or_default()));
        }
        unused
            .beats
            .extend(old.beats.into_iter().filter(|(_, beat)| beat.is_made()));
        let glossary = texts.glossary.iter().copied();
        let glossary = entries(glossary, old.glossary, &mut unused.glossary);
        let records = texts.records.iter();
        let records = records.map(|told| (told.key.as_str(), told.text));
        let records = entries(records, old.records, &mut unused.records);
        Translation {
            schema_version: TRANSLATION_VERSION,
            language: language.to_owned(),
            name: old.name,
            names: words(texts.names, old.names, &mut unused.names),
            titles: words(texts.titles, old.titles, &mut unused.titles),
            hud: words(texts.hud, old.hud, &mut unused.hud),
            hints: words(texts.hints, old.hints, &mut unused.hints),
            menu: merged(old.menu, &mut unused.menu, false),
            beats,
            glossary,
            records,
            unused,
        }
    }
}

/// An entry for each of `texts`, with what `had` or was put `aside` for it.
/// What none of them needs is put aside.
fn entries<'a>(
    texts: impl Iterator<Item = (&'a str, &'a str)>,
    mut had: IndexMap<String, EntryText>,
    aside: &mut IndexMap<String, EntryText>,
) -> IndexMap<String, EntryText> {
    let made = |entry: &EntryText| !entry.text.is_empty();
    let entries = texts.map(|(key, source)| {
        let had = had.shift_remove(key).filter(made);
        let had = had.or_else(|| aside.shift_remove(key));
        let had = had.unwrap_or_default();
        let entry = EntryText {
            was: outdated(&had.text, &had.source, had.was, source),
            text: had.text,
            source: source.to_owned(),
        };
        (key.to_owned(), entry)
    });
    let entries = entries.collect();
    aside.extend(had.into_iter().filter(|(_, entry)| made(entry)));
    entries
}

/// What `was` says of a text that was made from `before` and is `now`
/// something else.
pub(crate) fn outdated(made: &str, before: &str, was: Option<String>, now: &str) -> Option<String> {
    let was = was.unwrap_or_else(|| before.to_owned());
    (!made.is_empty() && !was.is_empty() && was != now).then_some(was)
}

impl Said<'_> {
    /// Its entry, with what `had` was translated.
    fn merged(&self, had: BeatText) -> BeatText {
        let speaker = self.speaker.map(str::to_owned);
        if self.menu {
            return BeatText {
                options: self.options(had.options),
                ..BeatText::default()
            };
        }
        let source = written(self.texts[0]);
        let text = had.text.unwrap_or_default();
        let before = had.source.unwrap_or_default();
        BeatText {
            speaker,
            was: outdated(&text, &before, had.was, &source),
            source: Some(source),
            text: Some(text),
            voice: had.voice.or_else(|| self.voice.map(|_| String::new())),
            options: Vec::new(),
        }
    }

    /// Options keep their translation when others come, go or move; one with
    /// other words keeps that of the option in its place.
    fn options(&self, had: Vec<OptionText>) -> Vec<OptionText> {
        let sources: Vec<_> = self.texts.iter().map(|text| written(text)).collect();
        let mut had: Vec<_> = had.into_iter().map(Some).collect();
        let mut options: Vec<Option<OptionText>> = sources
            .iter()
            .map(|source| {
                let same = |old: &&mut Option<OptionText>| {
                    old.as_ref().is_some_and(|old| old.source == *source)
                };
                had.iter_mut().find(same).and_then(Option::take)
            })
            .collect();
        for (at, option) in options.iter_mut().enumerate() {
            if option.is_none() {
                *option = had.get_mut(at).and_then(Option::take);
            }
        }
        let merged = options.into_iter().zip(sources).map(|(old, source)| {
            let old = old.unwrap_or_default();
            OptionText {
                was: outdated(&old.text, &old.source, old.was, &source),
                text: old.text,
                source,
            }
        });
        merged.collect()
    }
}

/// What is wrong with the translations, and the voice clips they name.
pub(crate) fn check_translations(project: &Project) -> (Vec<Diagnostic>, Vec<(String, AssetUse)>) {
    let mut found = Vec::new();
    let mut voices = Vec::new();
    let locales = &project.manifest.locales;
    let manifest = &project.data.manifest;
    let others: BTreeSet<&str> = locales
        .supported
        .iter()
        .map(String::as_str)
        .filter(|language| *language != locales.default)
        .collect();
    for language in &others {
        if !is_language(language) {
            let message = format!("`{language}` is not a language's tag like `ja` or `zh-CN`");
            found.push(manifest.at_key(Code::Syntax, "supported", message));
        } else if !project.translations.contains_key(*language)
            // Else the file is there, and what is wrong with it was said.
            && !project.files.contains(&translation_file(language))
        {
            let file = translation_file(language);
            let message = format!("`{language}` is offered, but there is no `{file}`");
            let missing = manifest.at_key(Code::Translation, "supported", message);
            found.push(missing.with_help("run `kuroko i18n extract`"));
        }
    }
    if project.translations.is_empty() {
        return (found, voices);
    }
    let texts = Texts::of(project);
    for (language, translation) in &project.translations {
        let checker = Checker {
            project,
            file: &project.data.translations[language],
            translation,
        };
        checker.menu(others.contains(language.as_str()), &mut found);
        if *language == locales.default {
            if !translation.is_menu_only() {
                let message = format!(
                    "`{language}` is the language of the scripts: only the `menu` of this file is read"
                );
                found.push(checker.file.at_key(Code::Translation, "language", message));
            }
            continue;
        }
        if !others.contains(language.as_str()) {
            let message =
                format!("`{language}` is not offered: `locales.supported` does not have it");
            let unread = checker.file.at_key(Code::Translation, "language", message);
            found.push(unread);
        }
        checker.check(&texts, &mut found, &mut voices);
    }
    // Words for the menus alone need no ids in the scripts.
    let translates = |(language, translation): (&String, &Translation)| {
        *language != locales.default && !translation.is_menu_only()
    };
    if others.is_empty() && !project.translations.iter().any(translates) {
        return (found, voices);
    }
    let unfrozen = texts.beats.iter().filter(|said| said.id.is_none());
    let mut seen = HashSet::new();
    for said in unfrozen {
        if seen.insert(&said.scene.file) {
            let count = texts
                .beats
                .iter()
                .filter(|other| other.id.is_none() && other.scene.file == said.scene.file);
            let message = match count.count() {
                1 => "a text here has no id, so it cannot be translated".to_owned(),
                count => format!("{count} texts here have no id, so they cannot be translated"),
            };
            let first = said
                .scene
                .diagnostic(Code::Translation, said.span(), message);
            found.push(first.with_help("run `kuroko freeze-ids`"));
        }
    }
    (found, voices)
}

impl Said<'_> {
    fn span(&self) -> Span {
        let first = self.texts.first().and_then(|text| text.first());
        first.map(|inline| *inline.span).unwrap_or_default()
    }
}

struct Checker<'a> {
    project: &'a Project,
    file: &'a DataFile,
    translation: &'a Translation,
}

impl Checker<'_> {
    /// Checks the words for the menus. A language that is `offered` has some.
    fn menu(&self, offered: bool, found: &mut Vec<Diagnostic>) {
        let Translation { language, menu, .. } = self.translation;
        for (key, made) in menu {
            for (code, message, help) in problems(key, made) {
                let mut wrong = self.file.at_key(code, key, message);
                wrong.help = help;
                found.push(wrong);
            }
        }
        let own = menus_speak(language);
        let empty = menu.values().filter(|made| made.text().is_empty()).count();
        let missing = crate::menu::menu_words().len() - menu.len() + empty;
        if offered && !own && missing > 0 {
            let message = format!(
                "the menus do not speak `{language}`, and {missing} of their words are not here: players read English there"
            );
            let help = format!("run `kuroko i18n extract --lang {language} --menu`");
            let silent = self.file.at_key(Code::Translation, "language", message);
            found.push(silent.with_help(help));
        }
    }

    fn check(
        &self,
        texts: &Texts<'_>,
        found: &mut Vec<Diagnostic>,
        voices: &mut Vec<(String, AssetUse)>,
    ) {
        let mut missing = Missing::default();
        let translation = self.translation;
        for (used, words) in [
            (&texts.names, &translation.names),
            (&texts.titles, &translation.titles),
            (&texts.hud, &translation.hud),
            (&texts.hints, &translation.hints),
        ] {
            for text in used {
                missing.count(text, words.get(*text).is_some_and(|made| !made.is_empty()));
            }
        }
        for said in &texts.beats {
            let Some(id) = said.id else {
                continue;
            };
            let beat = translation.beats.get(id);
            if let Some(voice) = beat.and_then(|beat| beat.voice.as_ref())
                && !voice.is_empty()
            {
                let (line, col) = self.file.line_col(self.file.find_key(id));
                let file = self.file.path.clone();
                voices.push((voice.clone(), AssetUse { file, line, col }));
            }
            let options = beat.map(|beat| beat.options.as_slice()).unwrap_or_default();
            for (at, text) in said.texts.iter().enumerate() {
                let (made, source, was) = if said.menu {
                    let option = options.get(at);
                    let source = option.map(|option| option.source.as_str());
                    let was = option.and_then(|option| option.was.as_ref());
                    (option.map(|option| option.text.as_str()), source, was)
                } else {
                    let source = beat.and_then(|beat| beat.source.as_deref());
                    let was = beat.and_then(|beat| beat.was.as_ref());
                    (beat.and_then(|beat| beat.text.as_deref()), source, was)
                };
                let made = made.filter(|made| !made.is_empty());
                missing.count(id, made.is_some());
                let Some(made) = made else {
                    continue;
                };
                let now = written(text);
                if was.is_some() || source.is_some_and(|source| source != now) {
                    let message =
                        format!("`{id}` was translated from other words: it is now “{now}”");
                    let outdated = self.file.at_key(Code::Translation, id, message);
                    found.push(outdated.with_help(
                        "run `kuroko i18n extract`, translate it again, and take out its `was`",
                    ));
                }
                self.text(id, text, made, found);
            }
            if said.menu && options.len() > said.texts.len() {
                let message = format!("the menu `{id}` has fewer options than this");
                let more = self.file.at_key(Code::Translation, id, message);
                found.push(more.with_help("run `kuroko i18n extract`"));
            }
        }
        for (key, source) in &texts.glossary {
            let entry = translation.glossary.get(*key);
            let made = entry.filter(|entry| !entry.text.is_empty());
            missing.count(key, made.is_some());
            let Some(entry) = made else { continue };
            if entry.was.is_some() || entry.source != *source {
                let message = format!("the entry `{key}` was translated from other words");
                let outdated = self.file.at_key(Code::Translation, key, message);
                found.push(outdated.with_help(
                    "run `kuroko i18n extract`, translate it again, and take out its `was`",
                ));
            }
            for (code, message, help) in self.project.wrong_in_entry(&entry.text) {
                let mut wrong = self
                    .file
                    .at_key(code, key, format!("in `{key}`: {message}"));
                wrong.help = help;
                found.push(wrong);
            }
        }
        for told in &texts.records {
            let key = &told.key;
            let entry = translation.records.get(key);
            let made = entry.filter(|entry| !entry.text.is_empty());
            missing.count(key, made.is_some());
            let Some(entry) = made else { continue };
            if entry.was.is_some() || entry.source != told.text {
                let now = told.text;
                let message = format!("`{key}` was translated from other words: it is now “{now}”");
                let outdated = self.file.at_key(Code::Translation, key, message);
                found.push(outdated.with_help(
                    "run `kuroko i18n extract`, translate it again, and take out its `was`",
                ));
            }
        }
        if let Some(first) = missing.first {
            let message = format!(
                "{} of {} texts are not translated: players read the script's words there",
                missing.missing, missing.texts
            );
            found.push(self.file.at_key(Code::Translation, &first, message));
        }
    }

    /// Checks the tags and variables of one translated text.
    fn text(&self, id: &str, source: &[Inline], made: &str, found: &mut Vec<Diagnostic>) {
        for wrong in wrong_in_text(self.project, source, made) {
            let message = match wrong.leaves_out {
                true => format!("`{id}` {}", wrong.message),
                false => format!("in `{id}`: {}", wrong.message),
            };
            let mut said = self.file.at_key(wrong.code, id, message);
            said.help = wrong.help;
            found.push(said);
        }
    }
}

/// Counts what is not translated.
#[derive(Default)]
struct Missing {
    texts: usize,
    missing: usize,
    first: Option<String>,
}

impl Missing {
    fn count(&mut self, key: &str, made: bool) {
        self.texts += 1;
        if !made {
            self.missing += 1;
            self.first.get_or_insert_with(|| key.to_owned());
        }
    }
}
