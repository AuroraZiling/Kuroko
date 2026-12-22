//! The visual editor's schema, and what the keys that make, join and move
//! blocks do in it.
//!
//! The nodes are those of [`crate::document`]. The keys are commands of a rich
//! editor extension and not of the app's TypeScript, so that what is typed
//! right after Enter lands in the new block.

use std::sync::Arc;

use nsh_base::rich_editor::commands::registry::CommandFactory;
use nsh_base::rich_editor::commands::{BoxCommand, Dispatch, command};
use nsh_base::rich_editor::extensions::extension::Extension;
use nsh_base::rich_editor::model::{Attrs, Fragment, Node, ResolvedPos};
use nsh_base::rich_editor::state::{
    EditorState, NodeSelection, Selection, TextSelection, Transaction,
};
use serde_json::{Value, json};

/// The name the extension is registered under.
pub const EXTENSION: &str = "scene_keys";

/// Every node and mark: `{ nodes: [[name, spec]], marks: [[name, spec]] }`,
/// as the editor's `defineExtension` takes them.
pub fn schema() -> Value {
    const TEXT: &str = "(text | hard_break | tag)*";
    const PLAIN: &str = "(text | hard_break)*";
    let none = json!({ "default": null });
    // The part after a split is another block.
    let id = json!({ "default": null, "keepOnSplit": false });
    // What is written here stands apart from what is above; cards stand together.
    let gap = json!({ "default": true });
    let close = json!({ "default": false });
    let card = json!({
        "group": "block", "atom": true,
        "attrs": { "id": id, "gap": close, "source": { "default": "" }, "trailing": none },
    });
    json!({
        "nodes": [
            ["doc", { "content": "scene_header? block+" }],
            // The first is what an empty document holds.
            ["narration_block", { "group": "block", "content": TEXT, "attrs": { "id": id, "gap": gap } }],
            ["dialogue_block", {
                "group": "block", "content": "speaker line", "defining": true,
                "attrs": { "id": id, "gap": gap },
            }],
            ["speaker", {
                "atom": true, "selectable": false,
                "attrs": { "speaker": { "default": "" }, "display_as": none, "expression": none, "voice": none },
            }],
            ["line", { "content": TEXT }],
            ["label_heading", {
                "group": "block", "atom": true,
                "attrs": { "label": { "default": "label" }, "title": { "default": "" } },
            }],
            ["directive_card", card],
            ["call_block", card],
            ["choice_block", {
                "group": "block", "content": "choice_option+", "defining": true,
                "attrs": { "id": id, "gap": gap, "trailing": none },
            }],
            ["choice_option", {
                "content": "option_text option_effect",
                "attrs": { "leading": { "default": [] }, "trailing": none },
            }],
            ["option_text", { "content": "(text | tag)*" }],
            ["option_effect", {
                "atom": true, "selectable": false,
                "attrs": { "condition": none, "disabled_if": none, "hint": none, "actions": { "default": "" } },
            }],
            ["comment_block", { "group": "block", "content": PLAIN, "marks": "", "attrs": { "gap": gap } }],
            ["raw_block", { "group": "block", "content": PLAIN, "marks": "", "attrs": { "id": id, "gap": gap } }],
            ["scene_header", { "atom": true, "attrs": { "raw": { "default": "" } } }],
            ["text", { "group": "inline" }],
            ["hard_break", { "group": "inline", "inline": true, "selectable": false, "leafText": "\n" }],
            ["tag", { "group": "inline", "inline": true, "atom": true, "attrs": { "source": { "default": "{w}" } } }],
        ],
        "marks": [
            ["speed", { "attrs": { "factor": { "default": 0.5 } } }],
            ["size", { "attrs": { "factor": { "default": 1.2 } } }],
            ["color", { "attrs": { "color": { "default": "#d1492e" } } }],
            ["shake", {}],
            ["wave", {}],
        ],
    })
}

/// The keys of the visual editor, and `moveBlockUp` and `moveBlockDown` for
/// its menus.
pub fn extension() -> Extension {
    Extension::new(EXTENSION)
        .with_priority(200)
        .add_keyboard_shortcuts(|_| {
            let keys: [(&str, BoxCommand); 7] = [
                ("Enter", by(enter)),
                ("Shift-Enter", by(line_break)),
                ("Backspace", by(backspace)),
                ("Shift-Backspace", by(backspace)),
                ("Delete", by(delete)),
                ("Alt-ArrowUp", by(|state| move_block(state, false))),
                ("Alt-ArrowDown", by(|state| move_block(state, true))),
            ];
            keys.map(|(key, command)| (key.to_owned(), command)).into()
        })
        .add_commands(|_| {
            let moves = [("moveBlockUp", false), ("moveBlockDown", true)];
            let command = |(name, down): (&str, bool)| {
                let factory: CommandFactory =
                    Arc::new(move |_, _| Ok(by(move |state| move_block(state, down))));
                (name.to_owned(), factory)
            };
            moves.map(command).into()
        })
}

/// What a key does: nothing here, so that the next command is asked; nothing
/// at all; or a change.
enum Act {
    Pass,
    Stay,
    Do(Box<Transaction>),
}

/// `None` also when a step does not fit, which leaves the key to the editor.
fn by(act: impl Fn(&EditorState) -> Option<Act> + Send + Sync + 'static) -> BoxCommand {
    command(move |state, dispatch: Dispatch<'_>| {
        match act(state).unwrap_or(Act::Pass) {
            Act::Pass => return false,
            Act::Stay => {}
            Act::Do(mut tr) => {
                if let Some(dispatch) = dispatch {
                    tr.scroll_into_view();
                    dispatch(*tr);
                }
            }
        }
        true
    })
}

fn done(tr: Transaction) -> Option<Act> {
    Some(Act::Do(Box::new(tr)))
}

fn make(state: &EditorState, name: &str, attrs: Attrs, content: Fragment) -> Option<Node> {
    let ty = state.schema().node_type(name)?;
    ty.create_and_fill(Some(attrs), content, Vec::new())
}

fn narration(state: &EditorState, id: Option<&Value>, content: Fragment) -> Option<Node> {
    let id = id.map(|id| ("id".to_owned(), id.clone()));
    make(state, "narration_block", id.into_iter().collect(), content)
}

/// Puts the caret at `pos`, or the nearest place for one.
fn caret(tr: &mut Transaction, pos: usize) {
    let selection = TextSelection::create(tr.doc(), pos, None);
    tr.set_selection(selection);
}

fn select(tr: &mut Transaction, pos: usize) {
    let selection = NodeSelection::create(tr.doc(), pos);
    tr.set_selection(selection);
}

/// Whether an option does nothing yet.
fn is_plain(option: &Node) -> bool {
    let effect = option.last_child().map(Node::attrs);
    let written = |value: &Value| value.as_str().is_some_and(|text| !text.is_empty());
    effect.is_none_or(|attrs| !attrs.values().any(written))
}

/// Enter: a new block after this one, or the rest of it in one.
fn enter(state: &EditorState) -> Option<Act> {
    let selection = state.selection();
    let mut tr = state.tr();
    if selection
        .as_node()
        .is_some_and(|node| node.node().is_block())
        || selection.is_gap_cursor()
    {
        let at = selection.to();
        tr.insert_node(at, narration(state, None, Fragment::empty())?)
            .ok()?;
        caret(&mut tr, at + 1);
        return done(tr);
    }
    if !selection.empty() {
        tr.delete_selection();
    }
    let at = tr.selection().resolved_from().clone();
    let text = at.parent().content().clone();
    let (first, rest) = (
        text.cut(0, at.parent_offset),
        text.cut(at.parent_offset, text.size()),
    );
    match at.parent().ty().name() {
        "narration_block" => {
            let after = at.after(at.depth);
            if first.size() == 0 && rest.size() > 0 {
                // The text goes down, and keeps its id.
                tr.insert_node(at.before(at.depth), narration(state, None, first)?)
                    .ok()?;
            } else {
                tr.insert_node(after, narration(state, None, rest)?).ok()?;
                tr.delete(at.pos, at.end(at.depth)).ok()?;
                caret(&mut tr, at.pos + 2);
            }
        }
        "line" => {
            let dialogue = at.node(at.depth - 1);
            let (before, after) = (at.before(at.depth - 1), at.after(at.depth - 1));
            if text.size() == 0 {
                // Nobody says anything.
                let block = narration(state, dialogue.attrs().get("id"), text)?;
                tr.replace_with(before, after, block.into()).ok()?;
                caret(&mut tr, before + 1);
            } else if first.size() == 0 {
                tr.insert_node(before, narration(state, None, first)?)
                    .ok()?;
            } else if rest.size() == 0 {
                tr.insert_node(after, narration(state, None, rest)?).ok()?;
                caret(&mut tr, after + 1);
            } else {
                // The same character goes on.
                let mut who = dialogue.first_child()?.attrs().clone();
                who.remove("expression");
                who.remove("voice");
                let speaker = make(state, "speaker", who, Fragment::empty())?;
                let line = make(state, "line", Attrs::new(), rest)?;
                let parts = Fragment::from(speaker).add_to_end(line);
                let next = make(state, "dialogue_block", Attrs::new(), parts)?;
                tr.insert_node(after, next).ok()?;
                tr.delete(at.pos, at.end(at.depth)).ok()?;
                // Behind the end of the line and of its block, and past the
                // starts of the next, its speaker and its line.
                caret(&mut tr, at.pos + 5);
            }
        }
        "option_text" => {
            let option = at.node(at.depth - 1);
            let menu = at.node(at.depth - 2);
            let after = at.after(at.depth - 1);
            let last = at.index(at.depth - 2) + 1 == menu.child_count();
            if text.size() == 0 && last && menu.child_count() > 1 && is_plain(option) {
                // The menu is complete.
                let end = at.after(at.depth - 2);
                tr.insert_node(end, narration(state, None, text)?).ok()?;
                tr.delete(at.before(at.depth - 1), after).ok()?;
                caret(&mut tr, end - option.node_size() + 1);
            } else {
                let text = make(state, "option_text", Attrs::new(), rest)?;
                let next = make(state, "choice_option", Attrs::new(), text.into())?;
                tr.insert_node(after, next).ok()?;
                tr.delete(at.pos, at.end(at.depth)).ok()?;
                // Behind the text's end, its effect and the option's end, and
                // past the starts of the next.
                caret(&mut tr, at.pos + 5);
            }
        }
        "comment_block" | "raw_block" if rest.size() == 0 => {
            let after = at.after(at.depth);
            tr.insert_node(after, narration(state, None, rest)?).ok()?;
            caret(&mut tr, after + 1);
        }
        "comment_block" | "raw_block" => return line_break(state),
        _ => return Some(Act::Pass),
    }
    done(tr)
}

/// Shift+Enter: a line break, where there can be one.
fn line_break(state: &EditorState) -> Option<Act> {
    let selection = state.selection();
    if selection.as_node().is_some() {
        return Some(Act::Pass);
    }
    let parent = selection.resolved_from().parent();
    if parent.ty().name() == "option_text" {
        return Some(Act::Stay);
    }
    let node = make(state, "hard_break", Attrs::new(), Fragment::empty())?;
    let mut tr = state.tr();
    tr.replace_selection_with(node, true);
    done(tr)
}

/// The top-level block a position is in, and where it starts.
fn block_of(at: &ResolvedPos) -> (usize, &Node, usize) {
    (at.index(0), at.node(1), at.before(1))
}

/// Where the text of `block` ends, for one that starts at `start` and whose
/// text can be gone on with.
fn end_of_text(block: &Node, start: usize) -> Option<usize> {
    let end = start + block.node_size();
    match block.ty().name() {
        "narration_block" | "comment_block" | "raw_block" => Some(end - 1),
        "dialogue_block" => Some(end - 2),
        // Before the effect and the ends of the option and the menu.
        "choice_block" => Some(end - 4),
        _ => None,
    }
}

/// Backspace at the start of a text.
fn backspace(state: &EditorState) -> Option<Act> {
    let Some(at) = state
        .selection()
        .cursor()
        .filter(|at| at.parent_offset == 0)
    else {
        return Some(Act::Pass);
    };
    let text = at.parent().content().clone();
    let mut tr = state.tr();
    match at.parent().ty().name() {
        "line" => {
            let dialogue = at.node(at.depth - 1);
            let (before, after) = (at.before(at.depth - 1), at.after(at.depth - 1));
            let block = narration(state, dialogue.attrs().get("id"), text)?;
            tr.replace_with(before, after, block.into()).ok()?;
            caret(&mut tr, before + 1);
        }
        "option_text" => {
            let option = at.node(at.depth - 1);
            let index = at.index(at.depth - 2);
            let menu = at.node(at.depth - 2);
            let (start, end) = (at.before(at.depth - 1), at.after(at.depth - 1));
            if !is_plain(option) {
                return Some(Act::Stay);
            }
            if menu.child_count() == 1 {
                // The menu's only option: its text stays.
                let menu = at.before(at.depth - 2)..at.after(at.depth - 2);
                tr.replace_with(menu.start, menu.end, narration(state, None, text)?.into())
                    .ok()?;
                caret(&mut tr, menu.start + 1);
            } else if index > 0 {
                tr.delete(start, end).ok()?;
                // Before the option's end and its effect.
                let to = start - 3;
                tr.insert(to, text).ok()?;
                caret(&mut tr, to);
            } else {
                return Some(Act::Stay);
            }
        }
        "narration_block" | "comment_block" | "raw_block" => {
            let (index, block, start) = block_of(at);
            let Some(before) = index.checked_sub(1).map(|index| state.doc().child(index)) else {
                return Some(Act::Pass);
            };
            let above = start - before.node_size();
            let empty = text.size() == 0;
            let joins = block.ty().name() == "narration_block"
                && matches!(before.ty().name(), "narration_block" | "dialogue_block");
            // An empty line goes away, and text goes on with the text above.
            if empty || joins {
                tr.delete(start, start + block.node_size()).ok()?;
            }
            match end_of_text(before, above) {
                Some(end) => {
                    if joins {
                        tr.insert(end, text).ok()?;
                    }
                    caret(&mut tr, end);
                }
                None => select(&mut tr, above),
            }
        }
        _ => return Some(Act::Pass),
    }
    done(tr)
}

/// Delete at the end of a text.
fn delete(state: &EditorState) -> Option<Act> {
    let at_end = |at: &&ResolvedPos| at.parent_offset == at.parent().content().size();
    let Some(at) = state.selection().cursor().filter(at_end) else {
        return Some(Act::Pass);
    };
    let mut tr = state.tr();
    if at.parent().ty().name() == "option_text" {
        let option = at.node(at.depth - 1);
        let menu = at.node(at.depth - 2);
        if at.parent().content().size() > 0 || !is_plain(option) || menu.child_count() == 1 {
            return Some(Act::Stay);
        }
        tr.delete(at.before(at.depth - 1), at.after(at.depth - 1))
            .ok()?;
        let near = tr.doc().resolve(at.before(at.depth - 1)).ok()?;
        tr.set_selection(Selection::near(&near, 1));
        return done(tr);
    }
    let (index, block, start) = block_of(at);
    let below = start + block.node_size();
    let Some(next) = state.doc().maybe_child(index + 1) else {
        return Some(Act::Stay);
    };
    let empty = block.ty().name() == "narration_block" && block.content().size() == 0;
    if empty {
        tr.delete(start, below).ok()?;
        if next.is_atom() {
            select(&mut tr, start);
        } else {
            let near = tr.doc().resolve(start).ok()?;
            tr.set_selection(Selection::near(&near, 1));
        }
        return done(tr);
    }
    let goes_on = matches!(block.ty().name(), "narration_block" | "dialogue_block");
    if goes_on && next.ty().name() == "narration_block" {
        let text = next.content().clone();
        tr.delete(below, below + next.node_size()).ok()?;
        tr.insert(at.pos, text).ok()?;
        caret(&mut tr, at.pos);
        return done(tr);
    }
    if next.is_atom() {
        select(&mut tr, below);
        return done(tr);
    }
    Some(Act::Stay)
}

/// Alt+Up and Alt+Down: the block, or the option of a menu, changes places
/// with its neighbor.
fn move_block(state: &EditorState, down: bool) -> Option<Act> {
    let selection = state.selection();
    let at = selection.resolved_from();
    // How deep the list is that it moves in.
    let depth = match at.depth >= 3 && at.node(2).ty().name() == "choice_option" {
        true => 1,
        false => 0,
    };
    let list = at.node(depth);
    let index = at.index(depth);
    let other = if down {
        index + 1
    } else {
        index.checked_sub(1)?
    };
    let (Some(block), Some(neighbor)) = (list.maybe_child(index), list.maybe_child(other)) else {
        return Some(Act::Stay);
    };
    if [block, neighbor]
        .iter()
        .any(|node| node.ty().name() == "scene_header")
    {
        return Some(Act::Stay);
    }
    let start = at.pos_at_index(index, depth);
    let size = block.node_size();
    let to = match down {
        true => start + neighbor.node_size(),
        false => start - neighbor.node_size(),
    };
    let shift = |pos: usize| pos - start + to;
    let block = block.clone();
    let mut tr = state.tr();
    tr.delete(start, start + size).ok()?;
    tr.insert_node(to, block).ok()?;
    if selection.as_node().is_some() {
        select(&mut tr, shift(selection.from()));
    } else {
        let within = |pos: usize| shift(pos.clamp(start, start + size));
        let (anchor, head) = (within(selection.anchor()), within(selection.head()));
        let selection = TextSelection::create(tr.doc(), anchor, Some(head));
        tr.set_selection(selection);
    }
    done(tr)
}

#[cfg(test)]
mod tests {
    use nsh_base::rich_editor::model::SchemaSpec;
    use nsh_base::rich_editor::state::EditorStateConfig;

    use super::*;
    use crate::document::Doc;

    /// A scene in the editor, with `|` where the caret is and `«` before the
    /// card that is selected.
    fn editor(source: &str) -> EditorState {
        let schema = SchemaSpec::from_json(&super::schema()).unwrap();
        let plain = source.replace('«', "");
        let doc = Doc::read(&plain).doc.to_json();
        let doc = Node::from_json(&schema, &doc).unwrap();
        doc.check().unwrap();
        let mut found = None;
        doc.descendants(&mut |node, pos, _, _| {
            if let Some(at) = node.text().and_then(|text| text.find('|')) {
                found = Some(pos + at);
            }
            true
        });
        let config = EditorStateConfig::new(schema.clone()).doc(doc);
        let mut state = EditorState::create(config).unwrap();
        if let Some(at) = found {
            let mut tr = state.tr();
            tr.delete(at, at + 1).unwrap();
            caret(&mut tr, at);
            state = state.apply(tr).unwrap();
        } else if let Some(at) = source.find('«') {
            let before = source[..at].matches("\n@").count();
            let mut cards = Vec::new();
            state.doc().for_each(&mut |node, pos, _| {
                if node.ty().name().ends_with("_card") {
                    cards.push(pos);
                }
            });
            let mut tr = state.tr();
            select(&mut tr, cards[before]);
            state = state.apply(tr).unwrap();
        }
        state
    }

    /// The scene after a key, with the caret in it.
    fn press(source: &str, act: fn(&EditorState) -> Option<Act>) -> Option<String> {
        let state = editor(source);
        let state = match act(&state)? {
            Act::Pass => return None,
            Act::Stay => state,
            Act::Do(tr) => state.apply(*tr).unwrap(),
        };
        state.doc().check().unwrap();
        let mut tr = state.tr();
        if state.selection().empty() {
            tr.insert_text("|", None, None);
        }
        let state = state.apply(tr).unwrap();
        state.doc().check().unwrap();
        Some(
            Doc::from_json(&state.doc().to_json())
                .unwrap()
                .merge("")
                .text,
        )
    }

    fn is(source: &str, act: fn(&EditorState) -> Option<Act>, expected: &str) {
        assert_eq!(press(source, act).as_deref(), Some(expected), "{source}");
    }

    #[test]
    fn enter_goes_on_after_a_line() {
        is("## a\n\nIt rains.|\n", enter, "## a\n\nIt rains.\n\n|\n");
        is("## a\n\nIt |rains.\n", enter, "## a\n\nIt\n\n|rains.\n");
        is("## a\n\n|It rains.\n", enter, "## a\n\n|It rains.\n");
        is(
            "## a\n\n**Rin** (smile): Hello.|\n",
            enter,
            "## a\n\n**Rin** (smile): Hello.\n\n|\n",
        );
        is(
            "## a\n\n**Rin** (smile): Hello. |There.\n",
            enter,
            "## a\n\n**Rin** (smile): Hello.\n\n**Rin**: |There.\n",
        );
        is("## a\n\n**Rin**: |\n", enter, "## a\n\n|\n");
        is("## a\n\n«@bg school\n", enter, "## a\n\n@bg school\n\n|\n");
    }

    #[test]
    fn enter_adds_an_option_and_leaves_the_menu() {
        is(
            "## a\n\n@choice\n- Go| -> @jump #a\n- Stay ->\n",
            enter,
            "## a\n\n@choice\n- Go -> @jump #a\n- | ->\n- Stay ->\n",
        );
        is(
            "## a\n\n@choice\n- Go -> @jump #a\n- Stay| ->\n",
            enter,
            "## a\n\n@choice\n- Go -> @jump #a\n- Stay ->\n- | ->\n",
        );
        is(
            "## a\n\n@choice\n- Go -> @jump #a\n- | ->\n",
            enter,
            "## a\n\n@choice\n- Go -> @jump #a\n\n|\n",
        );
    }

    #[test]
    fn backspace_joins_with_what_is_above() {
        is("## a\n\n**Rin**: |Hello.\n", backspace, "## a\n\n|Hello.\n");
        is("## a\n\nOne.\n\n|Two.\n", backspace, "## a\n\nOne.|Two.\n");
        is(
            "## a\n\n**Rin**: One.\n\n|Two.\n",
            backspace,
            "## a\n\n**Rin**: One.|Two.\n",
        );
        is(
            "## a\n\n@choice\n- Go -> @jump #a\n- |Stay ->\n",
            backspace,
            "## a\n\n@choice\n- Go|Stay -> @jump #a\n",
        );
        is(
            "## a\n\n@choice\n- |Stay ->\n",
            backspace,
            "## a\n\n|Stay\n",
        );
        // Text after a card stays where it is, and the card is selected.
        is(
            "## a\n\n@bg school\n\n|One.\n",
            backspace,
            "## a\n\n@bg school\n\nOne.\n",
        );
        assert_eq!(press("## a\n\nO|ne.\n", backspace), None);
    }

    #[test]
    fn delete_joins_with_what_is_below() {
        is("## a\n\nOne.|\n\nTwo.\n", delete, "## a\n\nOne.|Two.\n");
        is(
            "## a\n\nOne.|\n\n**Rin**: Two.\n",
            delete,
            "## a\n\nOne.|\n\n**Rin**: Two.\n",
        );
        is(
            "## a\n\nOne.|\n\n@bg school\n",
            delete,
            "## a\n\nOne.\n\n@bg school\n",
        );
        assert_eq!(press("## a\n\nO|ne.\n", delete), None);
    }

    #[test]
    fn blocks_change_places() {
        let up = |state: &EditorState| move_block(state, false);
        let down = |state: &EditorState| move_block(state, true);
        is(
            "## a\n\nOne.\n\n**Rin**: T|wo.\n",
            up,
            "## a\n\n**Rin**: T|wo.\n\nOne.\n",
        );
        is(
            "## a\n\nO|ne.\n\n@bg school\n",
            down,
            "## a\n\n@bg school\n\nO|ne.\n",
        );
        is(
            "## a\n\n@choice\n- Go| -> @jump #a\n- Stay ->\n",
            down,
            "## a\n\n@choice\n- Stay ->\n- Go| -> @jump #a\n",
        );
        is("## a\n\nO|ne.\n", down, "## a\n\nO|ne.\n");
    }

    /// Deleting from one block into another leaves a document that can be
    /// written.
    #[test]
    fn selections_across_blocks_go_away() {
        let state = editor(
            "## a\n\n**Rin**: One.\n\nTwo.\n\n@bg school\n\n@choice\n- Go -> @jump #a\n- Stay ->\n\n**Kai**: Six.\n",
        );
        let size = state.doc().content().size();
        let places: Vec<_> = (0..=size)
            .filter(|&pos| state.doc().resolve(pos).unwrap().parent().inline_content())
            .collect();
        for &from in &places {
            for &to in places.iter().filter(|&&to| to > from) {
                let mut tr = state.tr();
                tr.set_selection(TextSelection::create(state.doc(), from, Some(to)));
                tr.insert_text("x", None, None);
                let after = state.apply(tr).unwrap();
                after.doc().check().unwrap();
                Doc::from_json(&after.doc().to_json()).unwrap();
            }
        }
    }
}
