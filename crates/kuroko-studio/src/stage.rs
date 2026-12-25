//! Writing what is changed on the rehearsal stage back into the script.
//!
//! What is changed at a beat holds from there on: it goes into what already
//! sets the beat up, or into a new directive before it.

use kuroko_project::{BeatAnchor, Project, Scene};
use kuroko_script::{
    ast::{Block, BlockKind, Dialogue, Directive, Inline, InlineKind, Slot},
    format_inlines, format_line, format_speaker, parse_text_with,
};

use crate::{card, document::quote};

/// A scene's file and the text it gets.
pub type Changed = (String, String);

/// How long a picture takes to follow a mask it was just given.
const REVEAL: &str = "1s";

/// `character` stands at `(x, y)` when the beat `anchor` is reached: in the
/// `@show` or `@move` that sets the beat up, or in a new `@move` before it.
pub fn place(
    project: &Project,
    anchor: &BeatAnchor,
    character: &str,
    (x, y): (f64, f64),
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    let place = place_name((x, y));
    for staged in beat.staged() {
        match staged.directive {
            Directive::Show {
                character: who, at, ..
            }
            | Directive::Move {
                character: who, at, ..
            } if beat.means(who, character) && (at.is_some() || !staged.cue) => {
                return beat.with(staged.span, &[("at", Some(&place))]);
            }
            _ if beat.leaves(&staged, character) => break,
            _ => {}
        }
    }
    Ok(beat.before(&format!("@move {character} at={place}"), Side::Beat))
}

/// `character`, who is not on the stage, is there at the beat `anchor`: with
/// `expression` or as they usually look, at `at` or where there is room.
pub fn enter(
    project: &Project,
    anchor: &BeatAnchor,
    character: &str,
    expression: Option<&str>,
    at: Option<(f64, f64)>,
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    let mut line = format!("@show {character}");
    if let Some(expression) = expression {
        line += &format!("/{expression}");
    }
    if let Some(at) = at {
        line += &format!(" at={}", place_name(at));
    }
    Ok(beat.before(&line, Side::Beat))
}

/// `character` shows `expression` at the beat `anchor`: where the script says
/// so already, in the line they say, or in a new `@show` before it.
pub fn express(
    project: &Project,
    anchor: &BeatAnchor,
    character: &str,
    expression: &str,
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    let said = match &beat.block().kind {
        BlockKind::Dialogue(line) if beat.means(&line.speaker, character) => Some(line),
        _ => None,
    };
    let (cues, setup): (Vec<_>, Vec<_>) = beat.staged().into_iter().partition(|staged| staged.cue);
    // The last one is the one that is seen.
    for staged in cues {
        if let Directive::Show {
            character: who,
            expression: Some(_),
            ..
        } = staged.directive
            && beat.means(who, character)
        {
            return beat.with(staged.span, &[("expression", Some(expression))]);
        }
    }
    let saying = |line: &mut Dialogue| line.expression = Some(expression.to_owned());
    if let Some(line) = said.filter(|line| line.expression.is_some()) {
        return Ok(beat.spoken(line, saying));
    }
    for staged in setup {
        match staged.directive {
            Directive::Show { character: who, .. } if beat.means(who, character) => {
                return beat.with(staged.span, &[("expression", Some(expression))]);
            }
            _ if beat.leaves(&staged, character) => break,
            _ => {}
        }
    }
    Ok(match said {
        Some(line) => beat.spoken(line, saying),
        None => beat.before(&format!("@show {character}/{expression}"), Side::Beat),
    })
}

/// `character` wears or stands in `value` at the beat `anchor`: `what` is
/// `outfit` or `pose`.
pub fn dress(
    project: &Project,
    anchor: &BeatAnchor,
    character: &str,
    what: &str,
    value: &str,
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    for staged in beat.staged() {
        match staged.directive {
            Directive::Show {
                character: who,
                outfit,
                pose,
                ..
            } if beat.means(who, character) => {
                let there = if what == "pose" { pose } else { outfit };
                if there.is_some() || !staged.cue {
                    return beat.with(staged.span, &[(what, Some(value))]);
                }
            }
            _ if beat.leaves(&staged, character) => break,
            _ => {}
        }
    }
    let own = &project.shorthands;
    let line = card::with(&format!("@show {character}"), what, Some(value), own)?;
    Ok(beat.before(&line, Side::Beat))
}

/// The prop `key` is on the stage at the beat `anchor` with these values:
/// where it stands, how large it is, or that it goes. They go into the
/// `@prop` that sets the beat up, or into a new one before it.
pub fn prop(
    project: &Project,
    anchor: &BeatAnchor,
    key: &str,
    values: PropValues,
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    // The middle of a prop is there: the slots, which are for feet, mean another
    // height to it.
    let at = values
        .at
        .map(|(x, y)| format!("({}, {})", rounded(x), rounded(y)));
    let size = values.size.map(|size| rounded(size).to_string());
    let changes: Vec<(&str, Option<&str>)> = [
        ("at", at.as_deref()),
        ("size", size.as_deref()),
        ("clear", values.clear.then_some("true")),
    ]
    .into_iter()
    .filter(|(_, value)| value.is_some())
    .collect();
    for staged in beat.staged() {
        match staged.directive {
            Directive::Prop {
                key: Some(there),
                clear: false,
                ..
            } if there == key => return beat.with(staged.span, &changes),
            Directive::Prop {
                key: there,
                clear: true,
                ..
            } if there.as_deref().is_none_or(|there| there == key) => break,
            _ => {}
        }
    }
    let line = changes
        .into_iter()
        .try_fold(format!("@prop {key}"), |line, (field, value)| {
            card::with(&line, field, value, &project.shorthands)
        })?;
    Ok(beat.before(&line, Side::Beat))
}

/// What [`prop`] changes.
#[derive(Default)]
pub struct PropValues {
    /// Where it stands.
    pub at: Option<(f64, f64)>,
    /// How high it is, as a part of the stage.
    pub size: Option<f64>,
    /// It goes.
    pub clear: bool,
}

/// The file `key` is heard, or as a video seen, at the beat `anchor`: `kind`
/// is `bgm`, `bgs`, `se`, `voice` or `video`. There is one music and one video
/// at a time: another one takes the place of what comes with the beat. A voice
/// is that of the line, where somebody speaks.
pub fn play(
    project: &Project,
    anchor: &BeatAnchor,
    kind: &str,
    key: &str,
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    if kind == "voice"
        && let BlockKind::Dialogue(line) = &beat.block().kind
    {
        return Ok(beat.spoken(line, |line| line.voice = Some(key.to_owned())));
    }
    let line = match kind {
        // An ambience is stopped by its name.
        "bgs" => format!("@bgs {key} {key}"),
        "bgm" | "se" | "voice" | "video" => format!("@{kind} {key}"),
        _ => return Err(format!("`@{kind}` plays nothing")),
    };
    for staged in beat.staged() {
        let there = match staged.directive {
            Directive::Bgm { key: there, .. } if kind == "bgm" => there,
            Directive::Video { key: there, .. } if kind == "video" => there,
            Directive::Bgs { key: there, .. } if kind == "bgs" && there == key => there,
            Directive::Se { key: there, .. } if kind == "se" && there == key => there,
            _ => continue,
        };
        // Where a music loops is about the file it was written for.
        let changes: &[_] = match kind {
            "bgm" => &[("key", Some(key)), ("loop_start", None), ("loop_end", None)],
            _ => &[("key", Some(key))],
        };
        return match there == key {
            true => Ok(beat.unchanged()),
            false => beat.with(staged.span, changes),
        };
    }
    Ok(beat.before(&line, Side::Beat))
}

/// The picture that comes with the beat `anchor` follows the mask `mask`.
/// Where none does, `shown`, the kind and the key of the one that is there,
/// comes again.
pub fn reveal(
    project: &Project,
    anchor: &BeatAnchor,
    mask: &str,
    shown: (&str, &str),
) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    let rule = format!("rule({}, {REVEAL})", quote(mask));
    let with_beat = beat
        .staged()
        .into_iter()
        .find(|staged| staged.is_backdrop());
    if let Some(staged) = with_beat {
        return beat.with(staged.span, &[("transition", Some(&rule))]);
    }
    let (kind, key) = shown;
    let own = &project.shorthands;
    let line = card::with(&format!("@{kind} {key}"), "transition", Some(&rule), own)?;
    Ok(beat.before(&line, beat.behind()))
}

/// The picture `key` is behind everything at the beat `anchor`: `kind` is `bg`
/// or `cg`. It replaces the picture that comes with the beat, or comes with it.
pub fn backdrop(
    project: &Project,
    anchor: &BeatAnchor,
    kind: &str,
    key: &str,
) -> Result<Changed, String> {
    if !matches!(kind, "bg" | "cg") {
        return Err(format!("`@{kind}` shows no picture behind the characters"));
    }
    let beat = Beat::find(project, anchor)?;
    let line = format!("@{kind} {key}");
    let shown = beat
        .staged()
        .into_iter()
        .find(|staged| staged.is_backdrop());
    let Some(shown) = shown else {
        return Ok(beat.before(&line, beat.behind()));
    };
    if shown.directive.name() == kind {
        // The description is of the picture that was there.
        return beat.with(shown.span, &[("key", Some(key)), ("description", None)]);
    }
    let own = &project.shorthands;
    let old = card::read(beat.source(shown.span), own)?;
    let kept = old.fields.iter().filter_map(|field| {
        let kept = matches!(&*field.key, "transition" | "wait");
        Some((&field.key, field.value.as_deref().filter(|_| kept)?))
    });
    let line = kept.into_iter().try_fold(line, |line, (key, value)| {
        card::with(&line, key, Some(value), own)
    })?;
    Ok(beat.replaced(shown.span, &line))
}

/// The words of the beat `anchor` with their tags, as the script has them;
/// those of the line before for a choice, which shows it. `None` for a beat
/// without words.
pub fn words(project: &Project, anchor: &BeatAnchor) -> Option<String> {
    let beat = Beat::find(project, anchor).ok()?;
    let (_, text) = beat.said()?;
    Some(format_line(text))
}

/// What is said at the beat `anchor` among the texts of the game: the key of
/// its row, and that of the line before for a choice, which shows it. `None`
/// for a beat without words, and for words without an id.
pub fn text_key(project: &Project, anchor: &BeatAnchor) -> Option<String> {
    let beat = Beat::find(project, anchor).ok()?;
    let (block, _) = beat.said()?;
    block.id.as_ref().map(|id| format!("beat:{}", id.id))
}

/// The beat `anchor` with other words, or what is wrong with them.
pub fn say(project: &Project, anchor: &BeatAnchor, words: &str) -> Result<Changed, String> {
    let beat = Beat::find(project, anchor)?;
    let (block, before) = beat.said().ok_or("nothing is said there")?;
    // An empty line would end the paragraph.
    let lines: Vec<&str> = words.lines().map(str::trim).collect();
    let lines: Vec<&str> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    if lines.is_empty() {
        return Err("a line needs words".to_owned());
    }
    let text = parse_text_with(&lines.join("\n"), &project.shorthands).map_err(|problems| {
        let messages = problems.into_iter().map(|problem| problem.message);
        messages.collect::<Vec<_>>().join("; ")
    })?;
    let text = match &block.kind {
        BlockKind::Narration(_) => format_inlines(&text),
        _ => format_line(&text),
    };
    let start = before
        .first()
        .map_or(block.span.end, |first| first.span.start);
    let end = block.span.start
        + beat
            .source((block.span.start, block.span.end))
            .trim_end()
            .len();
    let (_, indent) = beat.line(block.span.start);
    Ok(beat.replaced((start, end), &text.replace('\n', &format!("\n{indent}"))))
}

/// What the script calls a place on the stage.
fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn place_name((x, y): (f64, f64)) -> String {
    let (x, y) = (rounded(x), rounded(y));
    // The slots are on the ground.
    let slot = Slot::ALL.into_iter().find(|slot| slot.x() == x && y == 1.0);
    slot.map_or(format!("({x}, {y})"), |slot| slot.name().to_owned())
}

/// A beat where it is written.
struct Beat<'a> {
    project: &'a Project,
    scene: &'a Scene,
    /// What it stands among, and its place there.
    blocks: &'a [Block],
    at: usize,
}

/// A directive that sets a beat up, or is given while its words appear.
struct Staged<'a> {
    directive: &'a Directive,
    /// Where it is written, without a comment after it.
    span: (usize, usize),
    /// It is a `{do: ...}` in the words.
    cue: bool,
}

impl Staged<'_> {
    /// It puts a picture behind everything.
    fn is_backdrop(&self) -> bool {
        matches!(self.directive, Directive::Bg { .. } | Directive::Cg { .. })
    }
}

/// Where a new directive goes.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    /// Right before the beat.
    Beat,
    /// Before everything that sets the beat up.
    Setup,
}

impl<'a> Beat<'a> {
    fn find(project: &'a Project, anchor: &BeatAnchor) -> Result<Self, String> {
        const GONE: &str = "the line is not in the script any more";
        let found = project.find_beat(anchor).ok_or(GONE)?;
        let scene = project.scene(&found.scene).ok_or(GONE)?;
        let beats = scene.label_beats(&found.label).ok_or(GONE)?;
        let beat = found.ordinal.and_then(|ordinal| beats.beats.get(ordinal));
        let label = scene.label(&found.label).ok_or(GONE)?;
        let (blocks, at) = list_of(&label.body, beat.ok_or(GONE)?.span.start).ok_or(GONE)?;
        Ok(Self {
            project,
            scene,
            blocks,
            at,
        })
    }

    fn block(&self) -> &'a Block {
        &self.blocks[self.at]
    }

    /// Whether the script means `character`, an id, by `name`.
    fn means(&self, name: &str, character: &str) -> bool {
        let known = self.project.cast.resolve(name);
        known.map_or(name, |known| known.id.as_str()) == character
    }

    /// Whether `character` goes: what is before is not about them any more.
    fn leaves(&self, staged: &Staged<'_>, character: &str) -> bool {
        staged.directive.parts().iter().any(|part| match part {
            Directive::Hide { character: who, .. } => {
                who.as_deref().is_none_or(|who| self.means(who, character))
            }
            _ => false,
        })
    }

    /// Where a picture goes that is to be behind everything: before all that
    /// is staged, unless one of the project's own directives brings another.
    fn behind(&self) -> Side {
        let mut own = self.staged().into_iter().filter(|staged| !staged.cue);
        let covered = own.any(|staged| {
            let mut parts = staged.directive.parts().iter();
            parts.any(|part| matches!(part, Directive::Bg { .. } | Directive::Cg { .. }))
        });
        if covered { Side::Beat } else { Side::Setup }
    }

    /// What stages the beat, from the last to the first: what the words are
    /// interrupted by, then what is before them.
    fn staged(&self) -> Vec<Staged<'a>> {
        let mut cues = Vec::new();
        match &self.block().kind {
            BlockKind::Dialogue(Dialogue { text, .. }) | BlockKind::Narration(text) => {
                collect_cues(text, &mut cues);
            }
            _ => {}
        }
        cues.reverse();
        cues.extend(self.setup().filter_map(|block| match &block.kind {
            BlockKind::Directive(directive) => Some(Staged {
                directive,
                span: directive_span(self.scene, block),
                cue: false,
            }),
            _ => None,
        }));
        cues
    }

    /// The directives before the beat that are for it, and the comments among
    /// them, from the last to the first. What is before the call of a label is
    /// for what is said there.
    fn setup(&self) -> impl Iterator<Item = &'a Block> + use<'a> {
        self.blocks[..self.at].iter().rev().take_while(|block| {
            let stages = match &block.kind {
                BlockKind::Directive(directive) => !matches!(directive, Directive::CallLabel(_)),
                kind => matches!(kind, BlockKind::Comment(_)),
            };
            stages && !block.is_beat()
        })
    }

    /// What is said at the beat, and its words.
    fn said(&self) -> Option<(&'a Block, &'a [Inline])> {
        let block = match self.block().kind {
            // A menu answers the line before it.
            BlockKind::Choice(_) => {
                let staged = self.setup().count();
                self.blocks.get(self.at.checked_sub(staged + 1)?)?
            }
            _ => self.block(),
        };
        match &block.kind {
            BlockKind::Dialogue(Dialogue { text, .. }) | BlockKind::Narration(text) => {
                Some((block, text))
            }
            _ => None,
        }
    }

    // Writing

    fn source(&self, (start, end): (usize, usize)) -> &'a str {
        &self.scene.source[start..end]
    }

    /// Where the line at `offset` starts, and how far it is indented.
    fn line(&self, offset: usize) -> (usize, &'a str) {
        let start = self.scene.source[..offset]
            .rfind('\n')
            .map_or(0, |end| end + 1);
        (start, self.source((start, offset)))
    }

    fn replaced(&self, (start, end): (usize, usize), text: &str) -> Changed {
        let source = &self.scene.source;
        let text = format!("{}{text}{}", &source[..start], &source[end..]);
        (self.scene.file.clone(), text)
    }

    /// As it is.
    fn unchanged(&self) -> Changed {
        (self.scene.file.clone(), self.scene.source.clone())
    }

    /// With other values in the directive at `span`.
    fn with(
        &self,
        span: (usize, usize),
        values: &[(&str, Option<&str>)],
    ) -> Result<Changed, String> {
        let mut line = self.source(span).to_owned();
        for (key, value) in values {
            line = card::with(&line, key, *value, &self.project.shorthands)?;
        }
        Ok(self.replaced(span, &line))
    }

    /// With `line`, the beat's own, said in another way: `change` leaves its
    /// words alone.
    fn spoken(&self, line: &Dialogue, change: impl FnOnce(&mut Dialogue)) -> Changed {
        let mut speaker = Dialogue {
            text: Vec::new(),
            ..line.clone()
        };
        change(&mut speaker);
        let speaker = format_speaker(&speaker);
        let block = self.block();
        let words = line
            .text
            .first()
            .map_or(block.span.end, |first| first.span.start);
        self.replaced((block.span.start, words), &format!("{speaker} "))
    }

    /// With a directive before the beat.
    fn before(&self, directive: &str, side: Side) -> Changed {
        let is_directive = |block: &&Block| matches!(block.kind, BlockKind::Directive(_));
        if side == Side::Setup
            && let Some(first) = self.setup().filter(is_directive).last()
        {
            let (start, indent) = self.line(first.span.start);
            return self.replaced((start, start), &format!("{indent}{directive}\n"));
        }
        let block = self.block();
        let start = block
            .id
            .as_ref()
            .map_or(block.span.start, |id| id.span.start.min(block.span.start));
        let (line, indent) = self.line(start);
        let source = &self.scene.source;
        // With the directives it belongs to, or in a paragraph of its own.
        if let Some(last) = self.setup().next().filter(is_directive) {
            let end = source[last.span.end..].find('\n');
            let end = end.map_or(source.len(), |end| last.span.end + end);
            return self.replaced((end, end), &format!("\n{indent}{directive}"));
        }
        let gap = match source[..line].ends_with("\n\n") {
            true => "\n\n",
            false => "\n",
        };
        self.replaced((line, line), &format!("{indent}{directive}{gap}"))
    }
}

/// The directives in `words`, in the order they are given.
fn collect_cues<'a>(words: &'a [Inline], cues: &mut Vec<Staged<'a>>) {
    for inline in words {
        match &inline.kind {
            InlineKind::Do(actions) => cues.extend(actions.iter().map(|action| Staged {
                directive: &action.directive,
                span: (action.span.start, action.span.end),
                cue: true,
            })),
            kind => collect_cues(kind.children().unwrap_or_default(), cues),
        }
    }
}

/// The directive's own part of its line, without a comment after it.
fn directive_span(scene: &Scene, block: &Block) -> (usize, usize) {
    let (start, end) = (block.span.start, block.span.end);
    let line = &scene.source[start..end];
    let own = match &block.trailing_comment {
        Some(_) => line.rfind("<!--").map_or(line, |at| &line[..at]),
        None => line,
    };
    (start, start + own.trim_end().len())
}

/// The blocks among which one starts at `offset`, and its place there.
fn list_of(blocks: &[Block], offset: usize) -> Option<(&[Block], usize)> {
    if let Some(at) = blocks.iter().position(|block| {
        block.span.start == offset
            // A call among a choice's options is set up like its choice.
            || (matches!(block.kind, BlockKind::Choice(_)) && block.span.contains(offset))
    }) {
        return Some((blocks, at));
    }
    blocks.iter().find_map(|block| match &block.kind {
        BlockKind::If(block) => block
            .branches
            .iter()
            .find_map(|branch| list_of(&branch.body, offset)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuroko_project::MemorySource;

    /// The body of a label with `change` made at its beat `ordinal`.
    fn changed(
        body: &str,
        ordinal: usize,
        change: impl FnOnce(&Project, &BeatAnchor) -> Result<Changed, String>,
    ) -> Result<String, String> {
        let scene = format!("## start\n\n{body}");
        let source = MemorySource::new()
            .with("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#)
            .with("characters/rin.yaml", "id: rin\nname: Rin\naliases: [R]\n")
            .with(
                "directives.yaml",
                "night:\n  params: { place: hill }\n  do: [\"@bg {place}\", \"@hide rin\"]\n",
            )
            .with("scenes/a.scene.md", &scene);
        let project = Project::load(&source).expect("a game").project;
        let anchor = project
            .scene("a")
            .and_then(|scene| scene.anchor("start", ordinal));
        let (file, text) = change(&project, &anchor.expect("a beat"))?;
        assert_eq!(file, "scenes/a.scene.md");
        let body = text.strip_prefix("## start\n\n").expect("the label");
        Ok(body.to_owned())
    }

    fn placed_at(body: &str, ordinal: usize, at: (f64, f64)) -> String {
        changed(body, ordinal, |project, anchor| {
            place(project, anchor, "rin", at)
        })
        .expect("placed")
    }

    fn placed(body: &str, ordinal: usize) -> String {
        placed_at(body, ordinal, (0.30049, 1.0))
    }

    fn smiling(body: &str, ordinal: usize) -> String {
        changed(body, ordinal, |project, anchor| {
            express(project, anchor, "rin", "smile")
        })
        .expect("a smile")
    }

    fn before(body: &str, ordinal: usize, kind: &str) -> String {
        changed(body, ordinal, |project, anchor| {
            backdrop(project, anchor, kind, "sea")
        })
        .expect("a picture")
    }

    fn playing(body: &str, ordinal: usize, kind: &str, key: &str) -> String {
        changed(body, ordinal, |project, anchor| {
            play(project, anchor, kind, key)
        })
        .expect("a sound")
    }

    fn saying(body: &str, ordinal: usize, words: &str) -> Result<String, String> {
        changed(body, ordinal, |project, anchor| say(project, anchor, words))
    }

    #[test]
    fn the_directive_that_sets_the_beat_up_is_changed() {
        assert_eq!(
            placed(
                "@show R/smile at=left wait <!-- in -->\n@se door\n\n**Rin**: Hi.\n",
                0
            ),
            "@show R/smile at=(0.3, 1) wait <!-- in -->\n@se door\n\n**Rin**: Hi.\n"
        );
        assert_eq!(
            placed("@show rin\n@move rin at=left duration=1s\n\nOne.\n", 0),
            "@show rin\n@move rin at=(0.3, 1) duration=1s\n\nOne.\n"
        );
    }

    #[test]
    fn a_character_from_before_is_moved() {
        assert_eq!(
            placed("@show rin\n\nOne.\n\nTwo.\n", 1),
            "@show rin\n\nOne.\n\n@move rin at=(0.3, 1)\n\nTwo.\n"
        );
        assert_eq!(
            placed("@show rin\n\nOne.\n\n@se door\n\nTwo.\n", 1),
            "@show rin\n\nOne.\n\n@se door\n@move rin at=(0.3, 1)\n\nTwo.\n"
        );
        assert_eq!(
            placed("@show rin\n\nOne.\n\n@if true\n  Two.\n@endif\n", 1),
            "@show rin\n\nOne.\n\n@if true\n  @move rin at=(0.3, 1)\n  Two.\n@endif\n"
        );
    }

    #[test]
    fn a_place_with_a_name_is_called_by_it() {
        let shown = "@show rin\n\nOne.\n";
        assert_eq!(
            placed_at(shown, 0, (0.25, 1.0)),
            "@show rin at=left\n\nOne.\n"
        );
        assert_eq!(
            placed_at(shown, 0, (0.25, 0.9)),
            "@show rin at=(0.25, 0.9)\n\nOne.\n"
        );
    }

    #[test]
    fn what_happens_during_the_words_counts_last() {
        let cued = "@show rin\n\nOne {shake}{do: @se door; @show rin/sad at=left}two{/shake}.\n";
        assert_eq!(
            placed_at(cued, 0, (0.75, 1.0)),
            "@show rin\n\nOne {shake}{do: @se door; @show rin/sad at=right}two{/shake}.\n"
        );
        assert_eq!(
            smiling(cued, 0),
            "@show rin\n\nOne {shake}{do: @se door; @show rin/smile at=left}two{/shake}.\n"
        );
        assert_eq!(
            before("One{do: @bg hill \"A hill\"} two.\n", 0, "bg"),
            "One{do: @bg sea} two.\n"
        );
    }

    #[test]
    fn an_expression_is_written_where_it_is_said() {
        assert_eq!(
            smiling("@show rin/sad\n\n**R** as \"?\" (sad, voice=v1): Hi.\n", 0),
            "@show rin/sad\n\n**R** as \"?\" (smile, voice=v1): Hi.\n"
        );
        assert_eq!(
            smiling(
                "@show rin/sad at=left\n@move rin at=right\n\n**Rin**: Hi.\n",
                0
            ),
            "@show rin/smile at=left\n@move rin at=right\n\n**Rin**: Hi.\n"
        );
        assert_eq!(
            smiling("@show rin\n\nOne.\n\n**Rin**: Hi,\nyou.\n", 1),
            "@show rin\n\nOne.\n\n**Rin** (smile): Hi,\nyou.\n"
        );
    }

    #[test]
    fn who_does_not_speak_is_shown_with_it() {
        assert_eq!(
            smiling("@show rin\n\nOne.\n\nTwo.\n", 1),
            "@show rin\n\nOne.\n\n@show rin/smile\n\nTwo.\n"
        );
        assert_eq!(
            smiling("One.\n\n@show rin/sad\n@hide all\n@show rin\n\nTwo.\n", 1),
            "One.\n\n@show rin/sad\n@hide all\n@show rin/smile\n\nTwo.\n"
        );
        assert_eq!(
            smiling("@show rin\n\nOne.\n\n@choice\n- Yes ->\n", 1),
            "@show rin\n\nOne.\n\n@show rin/smile\n\n@choice\n- Yes ->\n"
        );
    }

    #[test]
    fn the_picture_that_comes_with_the_beat_is_replaced() {
        assert_eq!(
            before(
                "@bg hill \"A hill\" transition=dissolve(0.8s) wait <!-- day -->\n@show rin\n\nOne.\n",
                0,
                "bg"
            ),
            "@bg sea transition=dissolve(0.8s) wait <!-- day -->\n@show rin\n\nOne.\n"
        );
        assert_eq!(
            before("@bg hill\n@cg hug transition=dissolve\n\nOne.\n", 0, "bg"),
            "@bg hill\n@bg sea transition=dissolve\n\nOne.\n"
        );
        assert_eq!(before("@bg hill\n\nOne.\n", 0, "cg"), "@cg sea\n\nOne.\n");
    }

    #[test]
    fn a_new_picture_comes_first_with_the_beat() {
        assert_eq!(
            before("@bg hill\n\nOne.\n\n@show rin\n@se door\n\nTwo.\n", 1, "bg"),
            "@bg hill\n\nOne.\n\n@bg sea\n@show rin\n@se door\n\nTwo.\n"
        );
        assert_eq!(
            before("One.\n\n@if true\n  Two.\n@endif\n", 1, "bg"),
            "One.\n\n@if true\n  @bg sea\n  Two.\n@endif\n"
        );
        assert_eq!(
            before("One.\n\n<!-- @id two -->\nTwo.\n", 1, "bg"),
            "One.\n\n@bg sea\n\n<!-- @id two -->\nTwo.\n"
        );
    }

    #[test]
    fn who_was_not_there_comes_in() {
        let entering = |body: &str, ordinal, expression, at| {
            changed(body, ordinal, |project, anchor| {
                enter(project, anchor, "rin", expression, at)
            })
            .expect("somebody")
        };
        assert_eq!(
            entering("@bg hill\n\nOne.\n", 0, Some("smile"), Some((0.75, 1.0))),
            "@bg hill\n@show rin/smile at=right\n\nOne.\n"
        );
        assert_eq!(
            entering("One.\n\nTwo.\n", 1, None, Some((0.3, 0.9))),
            "One.\n\n@show rin at=(0.3, 0.9)\n\nTwo.\n"
        );
        // Whoever has just left comes back after that.
        assert_eq!(
            entering("One.\n\n@hide rin\n\nTwo.\n", 1, Some("sad"), None),
            "One.\n\n@hide rin\n@show rin/sad\n\nTwo.\n"
        );
    }

    #[test]
    fn clothes_go_into_the_directive_that_brings_somebody() {
        let dressed = |body: &str, ordinal| {
            changed(body, ordinal, |project, anchor| {
                dress(project, anchor, "rin", "outfit", "uniform")
            })
            .expect("dressed")
        };
        assert_eq!(
            dressed("@show rin/smile at=left\n\nOne.\n", 0),
            "@show rin/smile outfit=uniform at=left\n\nOne.\n"
        );
        assert_eq!(
            dressed("@show rin\n\nOne.\n\nTwo.\n", 1),
            "@show rin\n\nOne.\n\n@show rin outfit=uniform\n\nTwo.\n"
        );
    }

    #[test]
    fn a_prop_is_put_down_moved_and_taken_away() {
        let there = |body: &str, ordinal, values| {
            changed(body, ordinal, |project, anchor| {
                prop(project, anchor, "lantern", values)
            })
            .expect("a prop")
        };
        let at = |x, y| PropValues {
            at: Some((x, y)),
            ..PropValues::default()
        };
        let put = there("One.\n\nTwo.\n", 1, at(0.4, 0.7));
        assert_eq!(put, "One.\n\n@prop lantern at=(0.4, 0.7)\n\nTwo.\n");
        let moved = there(&put, 1, at(0.75, 1.0));
        assert_eq!(moved, "One.\n\n@prop lantern at=(0.75, 1)\n\nTwo.\n");
        let size = PropValues {
            size: Some(0.4),
            ..PropValues::default()
        };
        assert_eq!(
            there(&moved, 1, size),
            "One.\n\n@prop lantern at=(0.75, 1) size=0.4\n\nTwo.\n"
        );
        let gone = PropValues {
            clear: true,
            ..PropValues::default()
        };
        assert_eq!(
            there("@prop lantern\n\nOne.\n\nTwo.\n", 1, gone),
            "@prop lantern\n\nOne.\n\n@prop lantern clear\n\nTwo.\n"
        );
        // One that went comes again.
        assert_eq!(
            there("@prop all clear\n\nOne.\n", 0, at(0.5, 1.0)),
            "@prop all clear\n@prop lantern at=(0.5, 1)\n\nOne.\n"
        );
    }

    #[test]
    fn a_sound_comes_with_the_beat() {
        let body = "@bgm evening fade=2s\n@se door\n\nOne.\n\nTwo.\n";
        assert_eq!(
            playing(body, 0, "bgm", "night"),
            "@bgm night fade=2s\n@se door\n\nOne.\n\nTwo.\n"
        );
        assert_eq!(
            playing(body, 1, "bgm", "night"),
            "@bgm evening fade=2s\n@se door\n\nOne.\n\n@bgm night\n\nTwo.\n"
        );
        assert_eq!(
            playing(body, 0, "se", "bell"),
            "@bgm evening fade=2s\n@se door\n@se bell\n\nOne.\n\nTwo.\n"
        );
        assert_eq!(playing(body, 0, "se", "door"), body);
        assert_eq!(
            playing(
                "@bgm evening volume=0.8 loop_start=2 loop_end=9\n\nOne.\n",
                0,
                "bgm",
                "night"
            ),
            "@bgm night volume=0.8\n\nOne.\n"
        );
        assert_eq!(
            playing("One.\n", 0, "bgs", "wind"),
            "@bgs wind wind\n\nOne.\n"
        );
        let nothing = changed("One.\n", 0, |project, anchor| {
            play(project, anchor, "bg", "hill")
        });
        assert!(nothing.is_err());
    }

    #[test]
    fn a_voice_is_that_of_the_line() {
        assert_eq!(
            playing("**Rin** (smile): Hi.\n", 0, "voice", "rin_01"),
            "**Rin** (smile, voice=rin_01): Hi.\n"
        );
        assert_eq!(
            playing("Hi.\n", 0, "voice", "rin_01"),
            "@voice rin_01\n\nHi.\n"
        );
    }

    #[test]
    fn a_picture_follows_a_mask() {
        let revealed = |body: &str| {
            changed(body, 0, |project, anchor| {
                reveal(project, anchor, "wipe", ("cg", "hug"))
            })
            .expect("a mask")
        };
        assert_eq!(
            revealed("@bg hill \"A hill\" transition=dissolve\n@show rin\n\nOne.\n"),
            "@bg hill \"A hill\" transition=rule(\"wipe\", 1s)\n@show rin\n\nOne.\n"
        );
        assert_eq!(
            revealed("@show rin\n\nOne.\n"),
            "@cg hug transition=rule(\"wipe\", 1s)\n@show rin\n\nOne.\n"
        );
    }

    #[test]
    fn what_a_directive_of_the_project_brings_is_covered() {
        let shown = |body: &str| {
            changed(body, 0, |project, anchor| {
                backdrop(project, anchor, "bg", "sea")
            })
        };
        assert_eq!(
            shown("@night place=moor\n@show rin\n\nOne.\n").as_deref(),
            Ok("@night place=moor\n@show rin\n@bg sea\n\nOne.\n")
        );
        // Rin left with the night: where they stood before is not about them.
        assert_eq!(
            placed_at("@show rin at=left\n@night\n\nOne.\n", 0, (1.0, 1.0)),
            "@show rin at=left\n@night\n@move rin at=(1, 1)\n\nOne.\n"
        );
    }

    #[test]
    fn a_call_ends_what_sets_a_beat_up() {
        // The label may have moved them since.
        assert_eq!(
            placed_at("@show rin at=left\n@call #start\n\nOne.\n", 0, (0.5, 1.0)),
            "@show rin at=left\n@call #start\n\n@move rin at=center\n\nOne.\n"
        );
    }

    #[test]
    fn words_are_replaced_with_their_tags() {
        let body = "**Rin** (sad): Hi, {shake}you{/shake}\nthere. <!-- ? -->\n\n@if true\n  \\@home\n  again.\n@endif\n";
        let source = |ordinal| {
            let mut found = None;
            let _ = changed(body, ordinal, |project, anchor| {
                found = words(project, anchor);
                say(project, anchor, "x")
            });
            found
        };
        assert_eq!(
            source(0).as_deref(),
            Some("Hi, {shake}you{/shake}\nthere. <!-- ? -->")
        );
        assert_eq!(source(1).as_deref(), Some("@home\nagain."));
        assert_eq!(
            saying(body, 0, "  No, {w}you.\n\n@Rin ").as_deref(),
            Ok("**Rin** (sad): No, {w}you.\n\\@Rin\n\n@if true\n  \\@home\n  again.\n@endif\n")
        );
        assert_eq!(
            saying(body, 1, "# One\n**two**").as_deref(),
            Ok(
                "**Rin** (sad): Hi, {shake}you{/shake}\nthere. <!-- ? -->\n\n@if true\n  \\# One\n  \\**two**\n@endif\n"
            )
        );
    }

    #[test]
    fn a_menu_shows_the_words_before_it() {
        let menu = "One.\n\n@se door\n\n@choice\n- Yes ->\n";
        assert_eq!(
            saying(menu, 1, "Two.").as_deref(),
            Ok("Two.\n\n@se door\n\n@choice\n- Yes ->\n")
        );
        assert!(saying("@choice\n- Yes ->\n", 0, "Two.").is_err());
    }

    #[test]
    fn words_are_known_by_their_id() {
        let body =
            "<!-- @id a_001 -->\nOne.\n\n@se door\n\n@choice\n- Yes ->\n\nTwo.\n\n@wait 1s\n";
        let key = |ordinal| {
            let mut found = None;
            let _ = changed(body, ordinal, |project, anchor| {
                found = text_key(project, anchor);
                Err(String::new())
            });
            found
        };
        assert_eq!(key(0).as_deref(), Some("beat:a_001"));
        // A menu shows the line before it.
        assert_eq!(key(1).as_deref(), Some("beat:a_001"));
        assert_eq!(key(2), None);
        assert_eq!(key(3), None);
    }

    #[test]
    fn words_that_are_none_change_nothing() {
        assert_eq!(
            saying("One.\n", 0, " \n "),
            Err("a line needs words".into())
        );
        let unclosed = saying("One.\n", 0, "{shake}Two.").unwrap_err();
        assert!(unclosed.contains("never closed"), "{unclosed}");
        assert!(saying("@wait 1s\n", 0, "Two.").is_err());
    }
}
