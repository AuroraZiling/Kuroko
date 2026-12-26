//! A translation as a table: one row for each text players read, for whoever
//! translates in Studio or in a spreadsheet.

use std::collections::BTreeSet;

use kuroko_script::{
    Code,
    ast::{Inline, InlineKind},
    parse_text_with,
};
use serde::{Deserialize, Serialize};

use crate::{
    glossary::each,
    manifest::LOCAL_PREFIX,
    menu::MenuText,
    project::Project,
    translation::{Said, Texts, Translation, Words},
};

/// What a text of the game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum TextKind {
    Line,
    Option,
    Name,
    Title,
    Hud,
    Hint,
    Glossary,
    Record,
    Menu,
}

impl TextKind {
    /// What the keys of its rows begin with.
    fn prefix(self) -> &'static str {
        match self {
            Self::Line | Self::Option => "beat",
            Self::Name => "name",
            Self::Title => "title",
            Self::Hud => "hud",
            Self::Hint => "hint",
            Self::Glossary => "glossary",
            Self::Record => "record",
            Self::Menu => "menu",
        }
    }
}

/// How far the translation of one text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextState {
    /// There is none.
    Missing,
    /// It was made from other words than the game has now.
    Outdated,
    /// It is of what the game says now.
    Done,
}

/// A text of the game with its translation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextRow {
    /// What it is known by, whatever the words are and wherever it stands:
    /// `beat:<id>` for a line, `beat:<id>:<n>` for the option `n` of a menu,
    /// from 0, `record:<collection>/<id>/<field>` for a text of a record, else its kind and its words, such as `name:Rin`, or its key.
    pub key: String,
    /// What it is.
    pub kind: TextKind,
    /// The scene it is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// The scene's file, or that of the record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Its 1-based line there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// Who says it, by the name players see.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// It as the game has it, with its tags.
    pub source: String,
    /// It in the other language; empty while it is missing.
    pub text: String,
    /// What the game said when it was translated, where that is something else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// How far it is.
    pub state: TextState,
    /// What is wrong with the translation: a variable or a tag it leaves out,
    /// or one that does not exist.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// Something wrong with a translated text.
pub(crate) struct WrongText {
    pub(crate) code: Code,
    pub(crate) message: String,
    pub(crate) help: Option<String>,
    /// The message says what the text leaves out, and not what is in it.
    pub(crate) leaves_out: bool,
}

/// The tags of a text that its translation has too. What is staged inside a
/// line happens in any case, and a reading over words is for its own language.
fn tags(text: &[Inline]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    each(text, &mut |inline| {
        found.insert(match &inline.kind {
            InlineKind::Pause(_) => "{w}".to_owned(),
            InlineKind::NoWait => "{nw}".to_owned(),
            InlineKind::Speed(..) => "{speed}".to_owned(),
            InlineKind::Shake(_) => "{shake}".to_owned(),
            InlineKind::Wave(_) => "{wave}".to_owned(),
            InlineKind::Color(..) => "{color}".to_owned(),
            InlineKind::Size(..) => "{size}".to_owned(),
            InlineKind::Bold(_) => "{b}".to_owned(),
            InlineKind::Italic(_) => "{i}".to_owned(),
            InlineKind::Font(name, _) => format!("{{font={name}}}"),
            InlineKind::Term { key, .. } => format!("{{term:{key}|…}}"),
            _ => return,
        });
    });
    found
}

/// The variables a text shows.
fn variables(text: &[Inline]) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    each(text, &mut |inline| {
        if let InlineKind::Var(path) = &inline.kind {
            found.insert(path.as_str());
        }
    });
    found
}

/// What is wrong with `made`, a translation of `source`.
pub(crate) fn wrong_in_text(project: &Project, source: &[Inline], made: &str) -> Vec<WrongText> {
    let wrong = |code, message, help| WrongText {
        code,
        message,
        help,
        leaves_out: false,
    };
    let made = match parse_text_with(made, &project.shorthands) {
        Ok(made) => made,
        Err(problems) => {
            let problems = problems.into_iter();
            return problems
                .map(|problem| wrong(Code::Syntax, problem.message, problem.help))
                .collect();
        }
    };
    let unknown = project.unknown_names(&made).into_iter();
    let mut found: Vec<_> = unknown
        .map(|(_, message, help)| wrong(Code::UnknownReference, message, help))
        .collect();
    let (shown, wanted) = (variables(&made), variables(source));
    for variable in &shown {
        // What is local is there where the line has it too.
        let known = match variable.starts_with(LOCAL_PREFIX) {
            true => wanted.contains(variable),
            false => project.manifest.variable_type(variable).is_some(),
        };
        if !known {
            let message = format!("undeclared variable `{variable}`");
            found.push(wrong(Code::Variable, message, None));
        }
    }
    let variables = wanted.difference(&shown);
    let variables = variables.map(|variable| format!("{{{{{variable}}}}}"));
    let tags = tags(source)
        .difference(&tags(&made))
        .cloned()
        .collect::<Vec<_>>();
    found.extend(variables.chain(tags).map(|lost| WrongText {
        code: Code::Translation,
        message: format!("leaves out `{lost}`"),
        help: None,
        leaves_out: true,
    }));
    found
}

fn state(text: &str, was: Option<&String>) -> TextState {
    match (text.is_empty(), was) {
        (true, _) => TextState::Missing,
        (false, Some(_)) => TextState::Outdated,
        (false, None) => TextState::Done,
    }
}

impl Project {
    /// Every text of the game with its translation into `language`: lines and
    /// options in the order of the scripts, then the others. Lines without a
    /// frozen id are not there, for nothing would hold on to them.
    pub fn text_rows(&self, language: &str) -> Vec<TextRow> {
        let translation = self.extract(language);
        let texts = Texts::of(self);
        let mut rows = Vec::new();
        for said in &texts.beats {
            if let Some(id) = said.id
                && let Some(beat) = translation.beats.get(id)
            {
                let names = [beat.text.as_ref().zip(beat.source.as_ref())];
                let line = names.into_iter().flatten();
                let line = line.map(|(text, source)| (text, source, beat.was.as_ref(), None));
                let options = beat.options.iter().enumerate();
                let options = options
                    .map(|(at, made)| (&made.text, &made.source, made.was.as_ref(), Some(at)));
                for (text, source, was, option) in line.chain(options) {
                    rows.push(self.said_row(said, id, (text, source, was), option));
                }
            }
        }
        let plain =
            |kind: TextKind, key: &str, source: &str, text: &str, was: Option<&String>| TextRow {
                key: format!("{}:{key}", kind.prefix()),
                kind,
                scene: None,
                file: None,
                line: None,
                speaker: None,
                source: source.to_owned(),
                text: text.to_owned(),
                was: was.filter(|_| !text.is_empty()).cloned(),
                state: state(text, was),
                problems: Vec::new(),
            };
        for (kind, words) in [
            (TextKind::Name, &translation.names),
            (TextKind::Title, &translation.titles),
            (TextKind::Hud, &translation.hud),
            (TextKind::Hint, &translation.hints),
        ] {
            let made = words.iter();
            rows.extend(made.map(|(source, text)| plain(kind, source, source, text, None)));
        }
        for (key, entry) in &translation.glossary {
            let mut row = plain(
                TextKind::Glossary,
                key,
                &entry.source,
                &entry.text,
                entry.was.as_ref(),
            );
            let wrong = self.wrong_in_entry(&entry.text).into_iter();
            row.problems = wrong.map(|(_, message, _)| message).collect();
            rows.push(row);
        }
        for told in &texts.records {
            let Some(entry) = translation.records.get(&told.key) else {
                continue;
            };
            let was = entry.was.as_ref();
            let mut row = plain(TextKind::Record, &told.key, told.text, &entry.text, was);
            let file = &self.data.records[told.file];
            row.file = Some(told.file.to_owned());
            row.line = Some(file.line_col(file.find_key(told.field)).0);
            rows.push(row);
        }
        for (key, made) in &translation.menu {
            let (source, was) = match made {
                MenuText::Words(_) => ("", None),
                MenuText::Entry(entry) => (entry.source.as_str(), entry.was.as_ref()),
            };
            rows.push(plain(TextKind::Menu, key, source, made.text(), was));
        }
        rows
    }

    /// Puts `translation` in the place of the one the project has into the
    /// same language.
    pub fn put_translation(&mut self, translation: Translation) {
        let language = translation.language.clone();
        self.translations.insert(language, translation);
    }

    fn said_row(
        &self,
        said: &Said<'_>,
        id: &str,
        (text, source, was): (&str, &str, Option<&String>),
        option: Option<usize>,
    ) -> TextRow {
        let words = said.texts.get(option.unwrap_or(0)).copied();
        let wrong = match text.is_empty() {
            true => Vec::new(),
            false => wrong_in_text(self, words.unwrap_or_default(), text),
        };
        let start = words.and_then(<[Inline]>::first);
        let start = start.map(|inline| said.scene.line_col(inline.span.start).0);
        TextRow {
            key: match option {
                None => format!("beat:{id}"),
                Some(at) => format!("beat:{id}:{at}"),
            },
            kind: option.map_or(TextKind::Line, |_| TextKind::Option),
            scene: Some(said.scene.id.clone()),
            file: Some(said.scene.file.clone()),
            line: start,
            speaker: said.name.map(str::to_owned),
            source: source.to_owned(),
            text: text.to_owned(),
            was: was.filter(|_| !text.is_empty()).cloned(),
            state: state(text, was),
            problems: wrong.into_iter().map(|wrong| wrong.message).collect(),
        }
    }
}

impl Translation {
    /// Gives the text with the [`TextRow::key`] `key` this translation, of
    /// what the game says now. Whether there is such a text.
    pub fn take(&mut self, key: &str, text: &str) -> bool {
        self.change(key, &|made, was| {
            text.clone_into(made);
            *was = None;
        })
    }

    /// The translation of `key` is right although the game has other words now.
    /// Whether there is such a text.
    pub fn confirm(&mut self, key: &str) -> bool {
        self.change(key, &|_, was| *was = None)
    }

    /// The translation of `key` was made from `source`, which the game no
    /// longer says. Whether there is such a text.
    pub fn doubt(&mut self, key: &str, source: &str) -> bool {
        self.change(key, &|_, was| *was = Some(source.to_owned()))
    }

    fn change(&mut self, key: &str, change: &dyn Fn(&mut String, &mut Option<String>)) -> bool {
        let Some((kind, key)) = key.split_once(':') else {
            return false;
        };
        let words = |words: &mut Words| match words.get_mut(key) {
            Some(text) => {
                change(text, &mut None);
                true
            }
            None => false,
        };
        match kind {
            "name" => words(&mut self.names),
            "title" => words(&mut self.titles),
            "hud" => words(&mut self.hud),
            "hint" => words(&mut self.hints),
            "glossary" | "record" => {
                let entries = match kind {
                    "record" => &mut self.records,
                    _ => &mut self.glossary,
                };
                let entry = entries.get_mut(key);
                entry
                    .map(|entry| change(&mut entry.text, &mut entry.was))
                    .is_some()
            }
            "menu" => {
                let entry = self.menu.get_mut(key);
                entry
                    .map(|entry| match entry {
                        MenuText::Words(text) => change(text, &mut None),
                        MenuText::Entry(entry) => change(&mut entry.text, &mut entry.was),
                    })
                    .is_some()
            }
            "beat" => {
                if let Some(beat) = self.beats.get_mut(key)
                    && let Some(text) = &mut beat.text
                {
                    change(text, &mut beat.was);
                    return true;
                }
                let option = key.rsplit_once(':').and_then(|(id, at)| {
                    let beat = self.beats.get_mut(id)?;
                    beat.options.get_mut(at.parse::<usize>().ok()?)
                });
                option
                    .map(|option| change(&mut option.text, &mut option.was))
                    .is_some()
            }
            _ => false,
        }
    }
}
