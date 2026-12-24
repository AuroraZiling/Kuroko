//! The lines somebody has to say into a microphone.

use serde::Serialize;

use crate::{assets::AssetKind, beats::plain_text, project::Project, translation::Texts};

/// A line that is spoken, for whoever records it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceLine {
    /// The frozen id. Without one, no recording can be told to be this line's.
    pub id: Option<String>,
    /// The scene's id.
    pub scene: String,
    /// The scene's title.
    pub scene_title: String,
    /// The scene's file.
    pub file: String,
    /// The 1-based line there.
    pub line: u32,
    /// Who says it: the character's id, or what the script writes for somebody
    /// who has no card. `None` for a narrator.
    pub speaker: Option<String>,
    /// The name players see.
    pub name: Option<String>,
    /// The expression they change to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// What is said, without tags; empty where it is not translated yet.
    pub text: String,
    /// What is said right before it in the same scene, and by whom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Whether it is to have a voice: the script names one, or every line of
    /// this character has one.
    pub wanted: bool,
    /// The key its recording is found by; `None` without an id.
    pub key: Option<String>,
    /// Whether it is found only once the translation names it: the script
    /// names another one, which is of its own language.
    #[serde(skip)]
    pub to_name: bool,
    /// The recording, once it is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
}

impl Project {
    /// The lines of the story as they are to be said in `language`, or in the
    /// language of the scripts, in the order of the scripts.
    pub fn voice_lines(&self, language: Option<&str>) -> Vec<VoiceLine> {
        let language = language.filter(|language| **language != self.manifest.locales.default);
        let translation = language.and_then(|language| self.translation(language));
        let name = |name: &str| {
            let told = translation.and_then(|translation| translation.names.get(name));
            told.filter(|told| !told.is_empty())
                .map_or_else(|| name.to_owned(), Clone::clone)
        };
        let mut lines: Vec<VoiceLine> = Vec::new();
        for said in Texts::of(self).beats.iter().filter(|said| !said.menu) {
            let card = said.speaker.and_then(|name| self.cast.resolve(name));
            let own = said.voice.map(str::to_owned);
            let by_id = said.id.map(|id| format!("{}/{id}", said.scene.id));
            let told = translation
                .zip(said.id)
                .and_then(|(translation, id)| translation.beats.get(id));
            let named = told.and_then(|told| told.voice.clone());
            let named = named.filter(|named| !named.is_empty());
            let in_language = |key: &String| match language {
                Some(language) => format!("{language}/{key}"),
                None => key.clone(),
            };
            let to_name = language.is_some() && own.is_some() && named.is_none();
            let key = named.or(own.clone().or(by_id).as_ref().map(in_language));
            let clip = key
                .as_ref()
                .and_then(|key| self.asset(AssetKind::Voice, key));
            // What the script names may have variables in it.
            let clip = clip.map(str::to_owned);
            let text = match language {
                None => plain_text(said.texts[0]),
                Some(_) => {
                    let text = told.and_then(|told| told.text.as_deref());
                    let text = text.filter(|text| !text.is_empty());
                    let known = &self.shorthands;
                    let text = text.map(|text| kuroko_script::parse_text_with(text, known));
                    let text = text.and_then(Result::ok);
                    text.map(|text| plain_text(&text)).unwrap_or_default()
                }
            };
            let last = lines.last().filter(|last| last.scene == said.scene.id);
            let before = last.filter(|last| !last.text.is_empty());
            let before = before.map(|last| match &last.name {
                Some(name) => format!("{name}: {}", last.text),
                None => last.text.clone(),
            });
            let start = said.texts[0].first().map_or(0, |inline| inline.span.start);
            lines.push(VoiceLine {
                id: said.id.map(str::to_owned),
                scene: said.scene.id.clone(),
                scene_title: said.scene.title().to_owned(),
                file: said.scene.file.clone(),
                line: said.scene.line_col(start).0,
                speaker: said
                    .speaker
                    .map(|name| card.map_or(name, |card| card.id.as_str()).to_owned()),
                name: said.name.map(name),
                expression: said.expression.map(str::to_owned),
                text,
                before,
                wanted: own.is_some() || card.is_some_and(|card| card.voiced),
                key,
                to_name,
                clip,
            });
        }
        lines
    }
}
