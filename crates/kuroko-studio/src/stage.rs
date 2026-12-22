//! Writing what is moved on the rehearsal stage back into the script.

use kuroko_project::{BeatAnchor, Project, Scene};
use kuroko_script::ast::{Block, BlockKind, Directive};

use crate::card;

/// The scene's text with `character` standing at `(x, y)` when the beat
/// `anchor` is reached: in the `@show` or `@move` that sets the beat up, or
/// in a new `@move` before it.
pub fn place(
    project: &Project,
    anchor: &BeatAnchor,
    character: &str,
    (x, y): (f64, f64),
) -> Result<(String, String), String> {
    let scene = project
        .scene(&anchor.scene)
        .ok_or_else(|| format!("there is no scene `{}`", anchor.scene))?;
    let beat = scene
        .label_beats(&anchor.label)
        .and_then(|label| label.beats.get(anchor.ordinal))
        .ok_or("the line is not in the script any more")?;
    let label = scene.label(&anchor.label).ok_or("there is no such label")?;
    let (blocks, at) = list_of(&label.body, beat.span.start).ok_or("the line cannot be found")?;
    let round = |value: f64| (value * 1000.0).round() / 1000.0;
    let point = format!("({}, {})", round(x), round(y));
    let is_character = |name: &str| {
        let id = project.cast.resolve(name).map(|character| &character.id);
        id.map_or(name, String::as_str) == character
    };
    let staging = blocks[..at].iter().rev().take_while(|block| {
        !block.is_beat() && matches!(block.kind, BlockKind::Directive(_) | BlockKind::Comment(_))
    });
    for block in staging {
        let BlockKind::Directive(directive) = &block.kind else {
            continue;
        };
        match directive {
            Directive::Show { character, .. } | Directive::Move { character, .. }
                if is_character(character) =>
            {
                let (start, end) = directive_span(scene, block);
                let line = card::with(&scene.source[start..end], "at", Some(&point))?;
                return Ok(replaced(scene, start, end, &line));
            }
            Directive::Hide { character, .. } if character.as_deref().is_none_or(is_character) => {
                break;
            }
            _ => {}
        }
    }
    let line = format!("@move {character} at={point}");
    let start = blocks[at].id.as_ref().map_or(blocks[at].span.start, |id| {
        id.span.start.min(blocks[at].span.start)
    });
    let line_start = scene.source[..start].rfind('\n').map_or(0, |at| at + 1);
    let indent = &scene.source[line_start..start];
    let before = at.checked_sub(1).map(|before| &blocks[before]);
    // With the directives it belongs to, or in a paragraph of its own.
    let (place, text) = match before {
        Some(block) if matches!(block.kind, BlockKind::Directive(_)) && !block.is_beat() => {
            let end = scene.source[block.span.end..]
                .find('\n')
                .map_or(scene.source.len(), |end| block.span.end + end);
            (end, format!("\n{indent}{line}"))
        }
        _ => {
            let gap = match scene.source[..line_start].ends_with("\n\n") {
                true => "\n\n",
                false => "\n",
            };
            (line_start, format!("{indent}{line}{gap}"))
        }
    };
    Ok(replaced(scene, place, place, &text))
}

fn replaced(scene: &Scene, start: usize, end: usize, text: &str) -> (String, String) {
    let source = &scene.source;
    let text = format!("{}{text}{}", &source[..start], &source[end..]);
    (scene.file.clone(), text)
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

    fn placed(body: &str, ordinal: usize, character: &str) -> String {
        let scene = format!("## start\n\n{body}");
        let source = MemorySource::new()
            .with("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#)
            .with("characters/rin.yaml", "id: rin\nname: Rin\naliases: [R]\n")
            .with("scenes/a.scene.md", &scene);
        let project = Project::load(&source).expect("a game").project;
        let anchor = project
            .scene("a")
            .and_then(|scene| scene.anchor("start", ordinal));
        let (file, text) = place(
            &project,
            &anchor.expect("a beat"),
            character,
            (0.25049, 1.0),
        )
        .expect("placed");
        assert_eq!(file, "scenes/a.scene.md");
        text.strip_prefix("## start\n\n")
            .expect("the label")
            .to_owned()
    }

    #[test]
    fn the_directive_that_sets_the_beat_up_is_changed() {
        assert_eq!(
            placed(
                "@show R/smile at=left wait <!-- in -->\n@se door\n\n**Rin**: Hi.\n",
                0,
                "rin"
            ),
            "@show R/smile at=(0.25, 1) wait <!-- in -->\n@se door\n\n**Rin**: Hi.\n"
        );
        assert_eq!(
            placed(
                "@show rin\n@move rin at=left duration=1s\n\nOne.\n",
                0,
                "rin"
            ),
            "@show rin\n@move rin at=(0.25, 1) duration=1s\n\nOne.\n"
        );
    }

    #[test]
    fn a_character_from_before_is_moved() {
        assert_eq!(
            placed("@show rin\n\nOne.\n\nTwo.\n", 1, "rin"),
            "@show rin\n\nOne.\n\n@move rin at=(0.25, 1)\n\nTwo.\n"
        );
        assert_eq!(
            placed("@show rin\n\nOne.\n\n@se door\n\nTwo.\n", 1, "rin"),
            "@show rin\n\nOne.\n\n@se door\n@move rin at=(0.25, 1)\n\nTwo.\n"
        );
        assert_eq!(
            placed("@show rin\n\nOne.\n\n@if true\n  Two.\n@endif\n", 1, "rin"),
            "@show rin\n\nOne.\n\n@if true\n  @move rin at=(0.25, 1)\n  Two.\n@endif\n"
        );
    }
}
