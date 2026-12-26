//! The story in other languages.
//!
//! The reducer knows only the scripts' words, so that a story goes the same
//! way in every language. What the player sees is put into their languages
//! last, and can be again at any time.

use std::collections::{BTreeMap, HashMap};

use kuroko_project::{BeatText, EntryText, Project, Translation, Words};
use kuroko_script::{
    Shorthands,
    ast::{Inline, InlineKind},
    parse_text_with,
};
use serde::{Deserialize, Serialize};

use crate::{
    compile::{Op, Program, StopOp},
    persistent::Preferences,
    story::Story,
    text::{Flat, TextMark, TextMarkKind, TextRun, flatten, plain},
    view::{Beat, ChoiceView, LineView, PageLine, Speaker},
};

/// The translations of a story.
#[derive(Debug, Default)]
pub(crate) struct Languages {
    /// By tag; only the ones players can choose.
    by_tag: BTreeMap<String, Language>,
    /// Beats by frozen id.
    beats: HashMap<String, usize>,
}

#[derive(Debug)]
struct Language {
    tag: String,
    names: Words,
    titles: Words,
    hud: Words,
    hints: Words,
    /// What the glossary says, by key.
    entries: Words,
    /// What the records say, by the keys of their texts.
    records: Words,
    /// By the beat's op.
    beats: HashMap<usize, Told>,
}

/// A beat in another language.
#[derive(Debug)]
struct Told {
    /// One text for a line, one for each option of a menu; none where it is
    /// not translated.
    texts: Vec<Option<Vec<Inline>>>,
    voice: Option<String>,
}

/// Where a line shown before came from, for saying it in another language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// Its frozen id.
    pub beat: String,
    /// What its variables said.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
}

impl Languages {
    pub(crate) fn new(project: &Project, program: &Program) -> Self {
        let mut languages = Self::default();
        for (op, id) in program.beats.iter().filter_map(|beat| {
            let scene = project.scene(&program.scenes[beat.scene])?;
            let beats = &scene.label_beats(&beat.label)?.beats;
            Some((beat.op, beats.get(beat.ordinal)?.id.clone()?))
        }) {
            languages.beats.entry(id).or_insert(op);
        }
        for tag in project.languages() {
            if let Some(translation) = project.translation(tag)
                && tag != project.manifest.locales.default
            {
                let known = &project.shorthands;
                let language = Language::new(translation, &languages.beats, known);
                languages.by_tag.insert(tag.to_owned(), language);
            }
        }
        languages
    }

    /// What a line has to remember to be said in another language later.
    /// `value` gives the text of a variable.
    pub(crate) fn origin(
        &self,
        story: &Story,
        op: usize,
        source: &[Inline],
        value: &dyn Fn(&str) -> String,
    ) -> Option<Origin> {
        if self.by_tag.is_empty() {
            return None;
        }
        let beat = story.anchor(op).beat_id?;
        let told = self.by_tag.values().filter_map(|language| {
            let texts = &language.beats.get(&op)?.texts;
            texts.first()?.as_deref()
        });
        let mut values = BTreeMap::new();
        for text in std::iter::once(source).chain(told) {
            each_variable(text, &mut |path| {
                values.entry(path.to_owned()).or_insert_with(|| value(path));
            });
        }
        Some(Origin { beat, values })
    }
}

fn each_variable(text: &[Inline], hear: &mut dyn FnMut(&str)) {
    for inline in text {
        match &inline.kind {
            InlineKind::Var(path) => hear(path),
            kind => each_variable(kind.children().unwrap_or_default(), hear),
        }
    }
}

impl Language {
    fn new(translation: &Translation, ops: &HashMap<String, usize>, known: &Shorthands) -> Self {
        let beats = translation.beats.iter();
        Self {
            tag: translation.language.clone(),
            entries: made(translation.glossary.iter()),
            records: made(translation.records.iter()),
            names: translation.names.clone(),
            titles: translation.titles.clone(),
            hud: translation.hud.clone(),
            hints: translation.hints.clone(),
            beats: beats
                .filter_map(|(id, beat)| Some((*ops.get(id)?, Told::new(beat, known))))
                .collect(),
        }
    }
}

/// The entries that are translated.
fn made<'a>(entries: impl Iterator<Item = (&'a String, &'a EntryText)>) -> Words {
    let made = entries.filter(|(_, entry)| !entry.text.is_empty());
    made.map(|(key, entry)| (key.clone(), entry.text.clone()))
        .collect()
}

impl Told {
    fn new(beat: &BeatText, known: &Shorthands) -> Self {
        // One that cannot be read counts as missing; the project's check
        // says why.
        let read = |text: &str| match text {
            "" => None,
            text => parse_text_with(text, known).ok(),
        };
        Self {
            texts: match &beat.text {
                Some(text) => vec![read(text)],
                None => beat
                    .options
                    .iter()
                    .map(|option| read(&option.text))
                    .collect(),
            },
            voice: beat.voice.clone().filter(|voice| !voice.is_empty()),
        }
    }
}

/// What a language says for `text`.
fn word<'a>(words: &'a Words, text: &str) -> Option<&'a String> {
    words.get(text).filter(|made| !made.is_empty())
}

/// A story in the languages of one player.
#[derive(Clone, Copy)]
pub(crate) struct Teller<'a> {
    languages: &'a Languages,
    /// The language they read; `None` for the scripts'.
    main: Option<&'a Language>,
    /// The one shown under it.
    second: Option<Second<'a>>,
}

#[derive(Clone, Copy)]
enum Second<'a> {
    Script,
    Other(&'a Language),
}

impl<'a> Teller<'a> {
    pub(crate) fn new(story: &'a Story, preferences: &Preferences) -> Self {
        let languages = &story.languages;
        let known = |tag: &Option<String>| languages.by_tag.get(tag.as_ref()?);
        let main = known(&preferences.language);
        let script = &story.project.manifest.locales.default;
        let second = match known(&preferences.subtitles) {
            Some(language) if main.is_none_or(|main| !std::ptr::eq(main, language)) => {
                Some(Second::Other(language))
            }
            None if main.is_some() && preferences.subtitles.as_ref() == Some(script) => {
                Some(Second::Script)
            }
            _ => None,
        };
        Self {
            languages,
            main,
            second,
        }
    }

    /// Whether everything is shown as the scripts have it.
    fn is_plain(&self) -> bool {
        self.main.is_none() && self.second.is_none()
    }

    /// The voice clip of the line at `op` in the player's language.
    pub(crate) fn voice(&self, op: usize) -> Option<&'a str> {
        self.main?.beats.get(&op)?.voice.as_deref()
    }

    /// The language they read, unless it is the scripts'.
    pub(crate) fn language(&self) -> Option<&'a str> {
        self.main.map(|language| language.tag.as_str())
    }

    /// What the entry `key` of the glossary says in the player's language.
    pub(crate) fn entry(&self, key: &str) -> Option<&'a str> {
        self.main?.entries.get(key).map(String::as_str)
    }

    /// What the `field` of a record says in the player's language.
    pub(crate) fn record(&self, collection: &str, id: &str, field: &str) -> Option<&'a str> {
        let records = &self.main?.records;
        let key = format!("{collection}/{id}/{field}");
        records.get(&key).map(String::as_str)
    }

    pub(crate) fn name(&self, name: &mut String) {
        self.put(name, |language| &language.names);
    }

    pub(crate) fn title(&self, title: &mut String) {
        self.put(title, |language| &language.titles);
    }

    pub(crate) fn hud(&self, label: &mut String) {
        self.put(label, |language| &language.hud);
    }

    fn put(&self, text: &mut String, words: fn(&Language) -> &Words) {
        if let Some(made) = self.main.and_then(|main| word(words(main), text)) {
            text.clone_from(made);
        }
    }

    fn speaker(&self, speaker: &mut Option<Speaker>) {
        if let Some(speaker) = speaker {
            self.name(&mut speaker.name);
        }
    }

    /// The text at `at` of the beat at `op`, in the player's languages.
    /// `script` is how the scripts say it. The first is `None` where that
    /// stays, the second where there is nothing to add to it.
    fn text(
        &self,
        op: usize,
        at: usize,
        script: &[TextRun],
        value: &dyn Fn(&str) -> String,
    ) -> (Option<Flat<'a>>, Option<Vec<TextRun>>) {
        let told = |language: &'a Language| -> Option<Flat<'a>> {
            let text = language.beats.get(&op)?.texts.get(at)?.as_ref()?;
            Some(flatten(text, &mut |path| value(path)))
        };
        let main = self.main.and_then(told);
        let second = match self.second {
            Some(Second::Script) if main.is_some() => Some(script.to_vec()),
            Some(Second::Other(language)) => told(language).map(|flat| flat.runs),
            _ => None,
        };
        (main, second.filter(|runs| !plain(runs).trim().is_empty()))
    }

    /// Puts a beat into the player's languages. `value` gives the text of a
    /// variable.
    pub(crate) fn beat(
        &self,
        op: Option<usize>,
        beat: &Beat,
        value: &dyn Fn(&str) -> String,
    ) -> Beat {
        let mut beat = beat.clone();
        if let Beat::Choice(ChoiceView {
            prompt: Some(prompt),
            ..
        }) = &mut beat
        {
            *prompt = self.page_line(prompt);
        }
        if self.is_plain() {
            return beat;
        }
        match (&mut beat, op) {
            (Beat::Line(line), Some(op)) => self.line(op, line, value),
            (Beat::Choice(choice), Some(op)) => {
                for option in &mut choice.options {
                    let (main, second) = self.text(op, option.index, &option.runs, value);
                    if let Some(main) = main {
                        option.runs = main.runs;
                    }
                    option.subtitle = second;
                    if let Some(hint) = &mut option.hint {
                        self.put(hint, |language| &language.hints);
                    }
                }
            }
            (Beat::Ended(ended), _) => {
                if let Some(title) = &mut ended.title {
                    self.title(title);
                }
            }
            _ => {}
        }
        beat
    }

    /// Puts a line into the player's languages. Its staging stays as the
    /// script has it, at the places the translation gives it.
    pub(crate) fn line(&self, op: usize, line: &mut LineView, value: &dyn Fn(&str) -> String) {
        self.speaker(&mut line.speaker);
        let (main, second) = self.text(op, 0, &line.runs, value);
        if let Some(main) = main {
            line.marks = marks(line, &main);
            line.runs = main.runs;
        }
        line.subtitle = second;
    }

    /// Puts a line shown before into the player's languages.
    pub(crate) fn page_line(&self, line: &PageLine) -> PageLine {
        let mut line = line.clone();
        // Where it came from is for the story to know.
        let origin = line.origin.take();
        line.expression = None;
        if self.is_plain() {
            return line;
        }
        self.speaker(&mut line.speaker);
        let op = origin.and_then(|origin| {
            let op = *self.languages.beats.get(&origin.beat)?;
            Some((op, origin.values))
        });
        if let Some((op, values)) = op {
            let value = |path: &str| values.get(path).cloned().unwrap_or_default();
            let (main, second) = self.text(op, 0, &line.runs, &value);
            if let Some(main) = main {
                line.runs = main.runs;
            }
            line.subtitle = second;
        }
        line
    }
}

/// The marks of a translated line. Each cue of the script fires once and in
/// order: at the translation's mark for it, else about as far into the line
/// as the script has it.
fn marks(line: &LineView, told: &Flat<'_>) -> Vec<TextMark> {
    let is_cue = |mark: &&TextMark| mark.kind == TextMarkKind::Cue;
    let length = |runs: &[TextRun]| plain(runs).chars().count();
    let (before, after) = (length(&line.runs).max(1), length(&told.runs));
    let mut marks = Vec::new();
    let mut cues = line.marks.iter().filter(is_cue);
    for mark in &told.marks {
        if !is_cue(&mark) || cues.next().is_some() {
            marks.push(mark.clone());
        }
    }
    let mut last = marks.iter().rfind(is_cue).map_or(0, |mark| mark.at);
    for cue in cues {
        last = (cue.at * after / before).max(last);
        let at = marks.partition_point(|mark| mark.at <= last);
        marks.insert(
            at,
            TextMark {
                at: last,
                kind: TextMarkKind::Cue,
            },
        );
    }
    marks
}

/// The line a voice directive at `op` speaks: the next one, if nothing but
/// staging comes before it.
pub(crate) fn spoken_after(program: &Program, op: usize) -> Option<usize> {
    let ops = program.ops.iter().enumerate().skip(op + 1);
    for (at, op) in ops {
        match op {
            Op::Stage(_) | Op::Set { .. } | Op::Random { .. } => {}
            Op::Beat {
                stop: StopOp::Dialogue(_) | StopOp::Narration(_),
                ..
            } => return Some(at),
            _ => return None,
        }
    }
    None
}
