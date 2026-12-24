//! The tools for those who work on a game beside its writer: how many words it
//! has, their translations, their recordings, and the drawings of characters.

use std::{collections::BTreeMap, path::Path};

use anyhow::ensure;
use kuroko_project::{TextRow, TextState, is_language};
use kuroko_tools::{
    Game, exchange, layers, models,
    voices::{self, Sheet},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::{
    game::Nothing,
    tool::{Answer, Tool},
};

/// The tools, in the order they are listed.
pub(crate) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "story_stats",
            "Count the words",
            "How much there is to read: words, or characters for Chinese and Japanese, for each \
             scene, each speaker and each language, with menus, endings, recorded voices, how far \
             the translations are, and about how long it takes to read.",
            |dir, _: Nothing| Answer::new(&Game::open(dir)?.project().stats()),
        ),
        Tool::new(
            "translation_read",
            "Read a translation",
            "The texts of the game beside their translation into a language, each with its `key`, \
             who says it, its place, and whether it is missing, done, or made from words the \
             script no longer says. Ask for `missing` or `outdated` ones to work on them, and \
             write them with `translation_write`.",
            read,
        ),
        Tool::new(
            "translation_write",
            "Write translations",
            "Gives texts their translation, by the keys that `translation_read` told, and says \
             what is wrong with them: a variable or a tag the translation leaves out. Everything \
             else in the language's file stays as it is.",
            write,
        )
        .changing(),
        Tool::new(
            "voice_lines",
            "Lines to record",
            "What each character says, with the expression, the line before it, the file its \
             recording is looked for in, and whether there is one.",
            lines,
        ),
        Tool::new(
            "voice_import",
            "Take recordings in",
            "Copies the recordings in a folder into the game. Each is called after the id of its \
             line, such as `ch01_003.ogg` or `ch01_003_take2.wav`; the last take counts. Tells \
             which belong to no line.",
            import,
        )
        .changing(),
        Tool::new(
            "character_from_psd",
            "A character from a drawing",
            "Makes the layers of a PSD file those of a character, new or known, and writes the \
             pictures and the card. Folders called `faces`, `outfits` and `poses` have a layer for \
             each expression, outfit and pose. Run it again when the file changed: names and what \
             the card says otherwise stay. Tells what of the file it left out.",
            draw,
        )
        .changing(),
        Tool::new(
            "character_model",
            "The model of a character",
            "What is in the model a character is played with instead of pictures: its motions, its \
             parameters with their ranges, what it can wear, and what opens its mouth and closes \
             its eyes. The `model` of the card says with those names what it does for each \
             expression, pose and outfit. With `from`, takes a model into the game for them first, \
             with all that belongs to it.",
            model,
        )
        .changing(),
    ]
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum State {
    Missing,
    Outdated,
    Done,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TranslationRead {
    /// The language's tag, such as `ja` or `zh-CN`.
    language: String,
    /// Only texts in this state.
    state: Option<State>,
    /// Only the lines and options of this scene, by its id.
    scene: Option<String>,
    /// How many texts to give at most; 100 unless said.
    #[schemars(range(min = 1, max = 500))]
    limit: Option<usize>,
    /// How many of them to leave out first, to go on where the last answer
    /// ended.
    #[serde(default)]
    offset: usize,
}

fn read(dir: &Path, asked: TranslationRead) -> anyhow::Result<Answer> {
    ensure!(
        is_language(&asked.language),
        "`{}` is not a language's tag like `ja` or `zh-CN`",
        asked.language
    );
    let game = Game::open(dir)?;
    let project = game.project();
    exchange::readable(project, &asked.language)?;
    let wanted = |row: &TextRow| {
        let state = match row.state {
            TextState::Missing => State::Missing,
            TextState::Outdated => State::Outdated,
            TextState::Done => State::Done,
        };
        asked.state.is_none_or(|wanted| wanted == state)
            && (asked.scene.is_none() || row.scene == asked.scene)
    };
    let mut rows = project.text_rows(&asked.language);
    rows.retain(wanted);
    let matches = rows.len();
    let limit = asked.limit.unwrap_or(100).clamp(1, 500);
    let texts: Vec<_> = rows.into_iter().skip(asked.offset).take(limit).collect();
    let unnamed: usize = project.unfrozen_texts().values().sum();
    Answer::new(&json!({
        "language": asked.language,
        "progress": project.extract(&asked.language).progress(),
        "matches": matches,
        "texts": texts,
        // Those wait for `kuroko freeze-ids`.
        "without_id": unnamed,
    }))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TranslationWrite {
    /// The language's tag, such as `ja` or `zh-CN`.
    language: String,
    /// The translations, by the `key` of each text, such as
    /// `{ "beat:ch01_003": "…" }`. Keep the tags and the variables of the
    /// original.
    texts: BTreeMap<String, String>,
}

fn write(dir: &Path, asked: TranslationWrite) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let (made, taken) = exchange::take_texts(game.project(), &asked.language, asked.texts)?;
    exchange::save(dir, &made)?;
    Answer::new(&json!({ "taken": taken, "progress": made.progress() }))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct VoiceLines {
    /// A translation instead of the language of the scripts.
    language: Option<String>,
    /// Only what this character says, by id.
    speaker: Option<String>,
    /// Only lines without a recording.
    #[serde(default)]
    missing: bool,
}

fn lines(dir: &Path, asked: VoiceLines) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let mut sheets = voices::sheets(game.project(), asked.language.as_deref());
    sheets.retain(|sheet| asked.speaker.is_none() || sheet.speaker == asked.speaker);
    for Sheet { lines, .. } in &mut sheets {
        lines.retain(|line| !(asked.missing && line.clip.is_some()));
    }
    Answer::new(&json!({ "speakers": sheets }))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct VoiceImport {
    /// The folder with the recordings: an absolute path, or one relative to
    /// the game's folder.
    folder: String,
    /// A translation instead of the language of the scripts.
    language: Option<String>,
}

fn import(dir: &Path, asked: VoiceImport) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let from = dir.join(&asked.folder);
    let language = asked.language.as_deref();
    Answer::new(&voices::take(dir, game.project(), language, &[from])?)
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct FromPsd {
    /// The PSD file: an absolute path, or one relative to the game's folder.
    file: String,
    /// The character's id; the one the file is named after without it.
    character: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ModelOf {
    /// The character's id.
    character: String,
    /// The file of a model to take in: an absolute path, or one relative to the
    /// game's folder. `.inp` and `.inx` of Inochi2D are shown by every player;
    /// `.model3.json` of Live2D, and `.skel` or `.json` of Spine only by those
    /// that were built for them.
    from: Option<String>,
}

fn model(dir: &Path, asked: ModelOf) -> anyhow::Result<Answer> {
    let from = asked.from.map(|from| dir.join(from));
    Answer::new(&models::describe(dir, &asked.character, from.as_deref())?)
}

fn draw(dir: &Path, asked: FromPsd) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let (from, id) = (dir.join(&asked.file), asked.character.as_deref());
    Answer::new(&layers::import_psd(dir, game.project(), id, &from)?)
}
