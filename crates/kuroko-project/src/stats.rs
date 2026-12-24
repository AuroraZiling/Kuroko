//! How much there is to read.

use std::collections::BTreeMap;

use kuroko_script::{
    ast::{Inline, InlineKind},
    parse_text_with,
};
use serde::Serialize;

use crate::{
    graph::StoryGraph,
    project::Project,
    translation::{Progress, Texts},
};

/// What the texts of a language are counted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CountUnit {
    /// Words, as between spaces.
    Words,
    /// Characters, for languages that write no spaces.
    Characters,
}

impl CountUnit {
    /// The one for `language`.
    pub fn of(language: &str) -> Self {
        let first = language.split('-').next().unwrap_or_default();
        match first.to_ascii_lowercase().as_str() {
            "zh" | "ja" | "th" | "lo" | "km" | "my" => Self::Characters,
            _ => Self::Words,
        }
    }

    /// How many of them are read in a minute, about.
    pub fn per_minute(self) -> usize {
        match self {
            Self::Words => 200,
            Self::Characters => 400,
        }
    }
}

/// A part of the story, counted.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Amount {
    /// Lines somebody says or a narrator tells.
    pub lines: usize,
    /// Options of menus.
    pub options: usize,
    /// Words or characters of both, without tags, variables and punctuation.
    pub count: usize,
    /// How long it is read, about, in minutes.
    pub minutes: f64,
}

/// One scene.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SceneAmount {
    /// The scene's id.
    pub scene: String,
    /// Its title.
    pub title: String,
    /// Its file.
    pub file: String,
    /// How many menus it has.
    pub choices: usize,
    /// How much there is.
    #[serde(flatten)]
    pub amount: Amount,
}

/// What one character says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpeakerAmount {
    /// The character's id, or what the script writes for somebody without a
    /// card; `None` for the narrator.
    pub speaker: Option<String>,
    /// The name players see.
    pub name: Option<String>,
    /// How many of the lines have a recording.
    pub voiced: usize,
    /// How much there is.
    #[serde(flatten)]
    pub amount: Amount,
}

/// The story in one language.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LanguageAmount {
    /// Its tag.
    pub language: String,
    /// What is counted.
    pub unit: CountUnit,
    /// How much of the story there is in it.
    #[serde(flatten)]
    pub amount: Amount,
    /// How many lines have a recording in it.
    pub voiced: usize,
    /// How far the translation is; `None` for the language of the scripts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation: Option<Progress>,
}

/// How much there is to read in a game. Every way through the story counts,
/// so it is more than one player sees at once.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    /// The language of the scripts.
    pub language: String,
    /// What is counted in it.
    pub unit: CountUnit,
    /// The whole story.
    #[serde(flatten)]
    pub total: Amount,
    /// How many menus there are.
    pub choices: usize,
    /// How many endings.
    pub endings: usize,
    /// How many lines are to have a voice, as the script and the characters'
    /// cards say.
    pub to_voice: usize,
    /// How many lines have a recording.
    pub voiced: usize,
    /// The scenes, in the order of their files.
    pub scenes: Vec<SceneAmount>,
    /// Who says how much, the most first.
    pub speakers: Vec<SpeakerAmount>,
    /// Each language: that of the scripts first.
    pub languages: Vec<LanguageAmount>,
}

/// Stands where a variable is: the word it is part of is not counted.
const VARIABLE: char = '\u{fffc}';

/// Whether each letter of the script counts by itself.
fn counts_alone(c: char) -> bool {
    matches!(u32::from(c),
        // Thai, Lao, Myanmar, Khmer
        0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF
        // Marks of repetition, kana
        | 0x3005..=0x3007 | 0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F
        // Han
        | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF)
        && c.is_alphanumeric()
}

/// The words of a text, and the characters of those scripts that have no
/// spaces. An English name in a Chinese sentence is one of either.
fn count(text: &str) -> usize {
    let letters: Vec<char> = text.chars().collect();
    let (mut found, mut at) = (0, 0);
    while at < letters.len() {
        let c = letters[at];
        if counts_alone(c) {
            found += 1;
            at += 1;
            continue;
        }
        let part = |c: char| (c.is_alphanumeric() && !counts_alone(c)) || c == VARIABLE;
        if !part(c) {
            at += 1;
            continue;
        }
        let mut known = true;
        while at < letters.len() {
            let c = letters[at];
            let next = letters.get(at + 1).copied().unwrap_or(' ');
            let inside = match c {
                '\'' | '’' | '-' | '\u{ad}' => part(next),
                '.' | ',' | ':' => next.is_ascii_digit() && letters[at - 1].is_ascii_digit(),
                _ => part(c) || is_mark(c),
            };
            if !inside {
                break;
            }
            known &= c != VARIABLE;
            at += 1;
        }
        found += usize::from(known);
    }
    found
}

/// Whether `c` belongs to the letter before it, as an accent of its own does.
fn is_mark(c: char) -> bool {
    matches!(u32::from(c), 0x0300..=0x036F | 0x0591..=0x05C7 | 0x064B..=0x065F | 0x0900..=0x0DFF)
}

fn push(text: &[Inline], out: &mut String) {
    for inline in text {
        match &inline.kind {
            InlineKind::Text(text)
            | InlineKind::Ruby { base: text, .. }
            | InlineKind::Term { text, .. } => out.push_str(text),
            InlineKind::Var(_) => out.push(VARIABLE),
            kind => push(kind.children().unwrap_or_default(), out),
        }
    }
}

fn count_text(text: &[Inline]) -> usize {
    let mut words = String::new();
    push(text, &mut words);
    count(&words)
}

impl Amount {
    fn add(&mut self, unit: CountUnit, option: bool, count: usize) {
        match option {
            true => self.options += 1,
            false => self.lines += 1,
        }
        self.count += count;
        let minutes = self.count as f64 / unit.per_minute() as f64;
        self.minutes = (minutes * 10.0).round() / 10.0;
    }
}

impl Project {
    /// Counts what there is to read.
    pub fn stats(&self) -> Stats {
        let own = self.manifest.locales.default.clone();
        let unit = CountUnit::of(&own);
        let texts = Texts::of(self);
        let recorded = self.voice_lines(None);
        let mut total = Amount::default();
        let mut choices: BTreeMap<&str, usize> = BTreeMap::new();
        let mut scenes: BTreeMap<&str, Amount> = BTreeMap::new();
        let mut speakers: BTreeMap<Option<String>, SpeakerAmount> = BTreeMap::new();
        let mut line = recorded.iter();
        for said in &texts.beats {
            let scene = scenes.entry(&said.scene.id).or_default();
            if said.menu {
                *choices.entry(&said.scene.id).or_default() += 1;
            }
            for text in &said.texts {
                let count = count_text(text);
                scene.add(unit, said.menu, count);
                total.add(unit, said.menu, count);
                // They are the same lines in the same order.
                let Some(line) = (!said.menu).then(|| line.next()).flatten() else {
                    continue;
                };
                let by = speakers
                    .entry(line.speaker.clone())
                    .or_insert_with(|| SpeakerAmount {
                        speaker: line.speaker.clone(),
                        name: line.name.clone(),
                        voiced: 0,
                        amount: Amount::default(),
                    });
                by.amount.add(unit, false, count);
                by.voiced += usize::from(line.clip.is_some());
            }
        }
        let mut speakers: Vec<_> = speakers.into_values().collect();
        speakers.sort_by_key(|by| std::cmp::Reverse(by.amount.count));
        let voiced = recorded.iter().filter(|line| line.clip.is_some()).count();
        let mut languages = vec![LanguageAmount {
            language: own.clone(),
            unit,
            amount: total,
            voiced,
            translation: None,
        }];
        let others = self
            .translations()
            .filter(|translation| translation.language != own);
        languages.extend(others.map(|translation| self.language_amount(&translation.language)));
        Stats {
            language: own,
            unit,
            total,
            choices: choices.values().sum(),
            endings: StoryGraph::new(self).endings().len(),
            to_voice: recorded.iter().filter(|line| line.wanted).count(),
            voiced,
            scenes: self
                .scenes()
                .map(|scene| SceneAmount {
                    scene: scene.id.clone(),
                    title: scene.title().to_owned(),
                    file: scene.file.clone(),
                    choices: choices.get(scene.id.as_str()).copied().unwrap_or(0),
                    amount: scenes.get(scene.id.as_str()).copied().unwrap_or_default(),
                })
                .collect(),
            speakers,
            languages,
        }
    }

    fn language_amount(&self, language: &str) -> LanguageAmount {
        let unit = CountUnit::of(language);
        let made = self.extract(language);
        let mut amount = Amount::default();
        for beat in made.beats.values() {
            let line = beat.text.iter().map(|text| (text, false));
            let options = beat.options.iter().map(|option| (&option.text, true));
            for (text, option) in line.chain(options).filter(|(text, _)| !text.is_empty()) {
                let text = parse_text_with(text, &self.shorthands).unwrap_or_default();
                amount.add(unit, option, count_text(&text));
            }
        }
        let recorded = self.voice_lines(Some(language));
        LanguageAmount {
            language: language.to_owned(),
            unit,
            amount,
            voiced: recorded.iter().filter(|line| line.clip.is_some()).count(),
            translation: Some(made.progress()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_counted_as_people_do() {
        for (text, expected) in [
            ("", 0),
            ("You came. I had you down.", 6),
            ("Don't—well, half-heartedly—go.", 4),
            ("It's 3.5 miles, 1,200 steps; 12:30.", 6),
            ("……!?", 0),
            // Every character, a foreign word as one, no punctuation.
            ("你好，Rin。", 3),
            ("コーヒーを3杯。", 7),
            ("人々", 2),
            // What a variable says is not the writer's.
            ("Hello, \u{fffc}'s friend.", 2),
        ] {
            assert_eq!(count(text), expected, "{text}");
        }
        assert_eq!(CountUnit::of("zh-TW"), CountUnit::Characters);
        assert_eq!(CountUnit::of("ko"), CountUnit::Words);
    }
}
