//! The visual editor's schema, and what the keys that make, join and move
//! blocks do in it.
//!
//! The nodes are those of [`crate::document`]. The keys are commands of a rich
//! editor extension and not of the app's TypeScript, so that what is typed
//! right after Enter lands in the new block.
//!
//! Cards that follow each other are drawn in one row (see
//! [`crate::card::in_row`]), so the keys and the pointer treat them as one:
//! text goes past the whole row, and only a card finds a place within it.

use std::{ops::Range, sync::Arc};

use nsh_base::rich_editor::commands::registry::CommandFactory;
use nsh_base::rich_editor::commands::{BoxCommand, Dispatch, command};
use nsh_base::rich_editor::extensions::extension::Extension;
use nsh_base::rich_editor::model::{Attrs, Fragment, Node, ResolvedPos, Slice};
use nsh_base::rich_editor::state::{
    EditorState, EditorStateConfig, NodeSelection, PluginKey, PluginSpec, PluginState, Selection,
    TextSelection, Transaction, TransactionOrigin,
};
use serde_json::{Value, json};

use crate::card;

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
                "attrs": { "id": id, "gap": gap, "timeout": none, "trailing": none },
            }],
            ["choice_option", {
                "content": "option_text option_effect",
                "attrs": {
                    "leading": { "default": [] }, "trailing": none,
                    "fallback": { "default": false, "keepOnSplit": false },
                },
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
            ["font", { "attrs": { "font": { "default": "font" } } }],
            ["bold", {}],
            ["italic", {}],
            ["shake", {}],
            ["wave", {}],
        ],
    })
}

/// The keys of the visual editor. For its menus `moveBlockUp`,
/// `moveBlockDown`, `moveCardLeft`, `moveCardRight` and `removeBlock` with a
/// position, and for what is dragged `aimDrop` with the place in a row it is
/// over, or `null`.
pub fn extension() -> Extension {
    Extension::new(EXTENSION)
        .with_priority(200)
        .add_keyboard_shortcuts(|_| {
            let keys: [(&str, BoxCommand); 13] = [
                ("Enter", by(enter)),
                ("Shift-Enter", by(line_break)),
                ("Backspace", by(backspace)),
                ("Shift-Backspace", by(backspace)),
                ("Delete", by(delete)),
                ("ArrowUp", by(|state| leave_row(state, false))),
                ("ArrowDown", by(|state| leave_row(state, true))),
                ("ArrowLeft", by(|state| step(state, false))),
                ("ArrowRight", by(|state| step(state, true))),
                ("Alt-ArrowUp", by(|state| move_block(state, false))),
                ("Alt-ArrowDown", by(|state| move_block(state, true))),
                ("Alt-ArrowLeft", by(|state| move_in_row(state, false))),
                ("Alt-ArrowRight", by(|state| move_in_row(state, true))),
            ];
            keys.map(|(key, command)| (key.to_owned(), command)).into()
        })
        .add_commands(|_| {
            let up: CommandFactory = Arc::new(|_, _| Ok(by(|state| move_block(state, false))));
            let down: CommandFactory = Arc::new(|_, _| Ok(by(|state| move_block(state, true))));
            let left: CommandFactory = Arc::new(|_, _| Ok(by(|state| move_in_row(state, false))));
            let right: CommandFactory = Arc::new(|_, _| Ok(by(|state| move_in_row(state, true))));
            let remove: CommandFactory = Arc::new(|at, _| {
                let at = place(at)?;
                Ok(by(move |state| remove(state, at)))
            });
            let aim: CommandFactory = Arc::new(|at, _| {
                let at = at.clone();
                Ok(by(move |state| {
                    let mut tr = state.tr();
                    tr.set_meta(ROWS, at.clone());
                    Some(Act::Do(Box::new(tr)))
                }))
            });
            [
                ("moveBlockUp", up),
                ("moveBlockDown", down),
                ("moveCardLeft", left),
                ("moveCardRight", right),
                ("removeBlock", remove),
                ("aimDrop", aim),
            ]
            .map(|(name, factory)| (name.to_owned(), factory))
            .into()
        })
        .add_plugins(|_| vec![Arc::new(Rows)])
}

/// The position a command is given.
fn place(value: &Value) -> Result<usize, String> {
    let place = value.as_u64().and_then(|at| usize::try_from(at).ok());
    place.ok_or_else(|| format!("{value} is no position"))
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

/// Whether a block is drawn in a row with its neighbors.
fn in_row(block: &Node) -> bool {
    let source = || block.attrs().get("source").and_then(Value::as_str);
    matches!(block.ty().name(), "directive_card" | "call_block")
        && card::in_row(source().unwrap_or_default())
}

/// The row of the block `index`, which is in one.
fn row(list: &Node, index: usize) -> Range<usize> {
    let beside = |at: usize| list.maybe_child(at).is_some_and(in_row);
    let mut row = index..index + 1;
    while row.start > 0 && beside(row.start - 1) {
        row.start -= 1;
    }
    while beside(row.end) {
        row.end += 1;
    }
    row
}

/// The block that is selected whole.
fn selected(state: &EditorState) -> Option<&Node> {
    let node = state.selection().as_node()?.node();
    node.is_block().then_some(node)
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
    if selected(state).is_some() {
        return enter(state);
    }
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

/// Backspace at the start of a text, or on a block.
fn backspace(state: &EditorState) -> Option<Act> {
    if selected(state).is_some() {
        return remove(state, state.selection().from());
    }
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

/// Delete at the end of a text, or on a block.
fn delete(state: &EditorState) -> Option<Act> {
    if selected(state).is_some() {
        return remove(state, state.selection().from());
    }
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

/// Takes the block that starts at `at` away. The first or the last line of a
/// condition goes with all its others: the lines between them stay.
fn remove(state: &EditorState, at: usize) -> Option<Act> {
    let doc = state.doc();
    let index = doc.resolve(at).ok()?.index(0);
    let mut tr = state.tr();
    for index in condition(doc, index)
        .unwrap_or_else(|| vec![index])
        .into_iter()
        .rev()
    {
        let start = start_of(doc, index);
        tr.delete(start, start + doc.child(index).node_size())
            .ok()?;
    }
    let at = tr.mapping.map(at, 1);
    let place = tr.doc().resolve(at).ok()?;
    match beside(&tr, at) {
        (_, Some(_)) => select(&mut tr, at),
        (Some(_), _) => select(&mut tr, at - 1),
        _ => {
            tr.set_selection(Selection::near(&place, -1));
        }
    }
    left_row(&mut tr, doc.child(index), at)?;
    done(tr)
}

// Cards keep to the blank line above their row, whichever is the first.

fn gap(node: &Node) -> Value {
    node.attrs().get("gap").cloned().unwrap_or(json!(false))
}

/// The cards right before and right after `at`.
fn beside(tr: &Transaction, at: usize) -> (Option<Node>, Option<Node>) {
    let Ok(place) = tr.doc().resolve(at) else {
        return (None, None);
    };
    let card = |node: Option<Node>| node.filter(in_row);
    (card(place.node_before()), card(place.node_after()))
}

/// The card `gone` is no longer at `at`.
fn left_row(tr: &mut Transaction, gone: &Node, at: usize) -> Option<()> {
    if let (None, Some(_)) = beside(tr, at)
        && in_row(gone)
    {
        tr.set_node_attribute(at, "gap", gap(gone)).ok()?;
    }
    Some(())
}

/// A block is at `at` now.
fn joined_row(tr: &mut Transaction, at: usize) -> Option<()> {
    let (Some(_), next) = beside(tr, at + 1) else {
        return Some(());
    };
    if beside(tr, at).0.is_some() {
        tr.set_node_attribute(at, "gap", json!(false)).ok()?;
    } else if let Some(next) = next {
        tr.set_node_attribute(at, "gap", gap(&next)).ok()?;
        tr.set_node_attribute(at + 1, "gap", json!(false)).ok()?;
    }
    Some(())
}

/// Where the block `index` starts.
fn start_of(doc: &Node, index: usize) -> usize {
    (0..index).map(|index| doc.child(index).node_size()).sum()
}

/// `if`, `elif`, `else` or `endif`, for a line of a condition.
fn branch(block: &Node) -> Option<&'static str> {
    let source = block.attrs().get("source").and_then(Value::as_str);
    card::branch_name(source?)
}

/// The lines of the condition that the block `index` starts or ends.
fn condition(doc: &Node, index: usize) -> Option<Vec<usize>> {
    let first = match branch(doc.child(index))? {
        "if" => index,
        "endif" => {
            let mut deep = 0;
            (0..index).rev().find(|&at| {
                match branch(doc.child(at)) {
                    Some("endif") => deep += 1,
                    Some("if") if deep == 0 => return true,
                    Some("if") => deep -= 1,
                    _ => {}
                }
                false
            })?
        }
        _ => return None,
    };
    let mut lines = vec![first];
    let mut deep = 0;
    for at in first + 1..doc.child_count() {
        match branch(doc.child(at)) {
            Some("if") => deep += 1,
            Some("endif") if deep > 0 => deep -= 1,
            Some(name) if deep == 0 => {
                lines.push(at);
                if name == "endif" {
                    break;
                }
            }
            _ => {}
        }
    }
    Some(lines)
}

/// Up and Down on a card: out of its row, which Left and Right go along.
fn leave_row(state: &EditorState, down: bool) -> Option<Act> {
    if !selected(state).is_some_and(in_row) {
        return Some(Act::Pass);
    }
    let doc = state.doc();
    let row = row(doc, state.selection().resolved_from().index(0));
    let edge = if down { row.end } else { row.start };
    let place = doc.resolve(start_of(doc, edge)).ok()?;
    let next = Selection::near(&place, if down { 1 } else { -1 });
    // Nothing is there: the caret stays.
    if (start_of(doc, row.start)..start_of(doc, row.end)).contains(&next.from()) {
        return Some(Act::Stay);
    }
    let mut tr = state.tr();
    tr.set_selection(next);
    done(tr)
}

/// Left and Right on a card: straight to what is next to it, without a stop
/// between two cards, where a caret would hardly be seen.
fn step(state: &EditorState, right: bool) -> Option<Act> {
    let Some(card) = selected(state) else {
        return Some(Act::Pass);
    };
    let from = state.selection().from();
    let place = if right { from + card.node_size() } else { from };
    let place = state.doc().resolve(place).ok()?;
    let next = Selection::near(&place, if right { 1 } else { -1 });
    // Nothing is there: the caret stays.
    if next.from() == from {
        return Some(Act::Stay);
    }
    let mut tr = state.tr();
    tr.set_selection(next);
    done(tr)
}

/// Alt+Left and Alt+Right: a card changes places with the next in its row.
fn move_in_row(state: &EditorState, right: bool) -> Option<Act> {
    if !selected(state).is_some_and(in_row) {
        return Some(Act::Pass);
    }
    let index = state.selection().resolved_from().index(0);
    let row = row(state.doc(), index);
    let over = match right {
        true if index + 1 < row.end => index + 1..index + 2,
        false if index > row.start => index - 1..index,
        _ => return Some(Act::Stay),
    };
    pass(state, 0, index, over)
}

/// Alt+Up and Alt+Down: the block, or the option of a menu, changes places
/// with its neighbor. A row is passed as a whole, and a card leaves its own.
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
    let own = match list.maybe_child(index) {
        Some(block) if in_row(block) => row(list, index),
        _ => index..index + 1,
    };
    let other = if down {
        Some(own.end)
    } else {
        own.start.checked_sub(1)
    };
    let Some(neighbor) = other.and_then(|other| Some((other, list.maybe_child(other)?))) else {
        return Some(Act::Stay);
    };
    let passed = match neighbor {
        (other, block) if in_row(block) => row(list, other),
        (other, _) => other..other + 1,
    };
    let over = match down {
        true => index + 1..passed.end,
        false => passed.start..index,
    };
    pass(state, depth, index, over)
}

/// Moves the child `index` of the list at `depth` past those of `over`, which
/// are next to it.
fn pass(state: &EditorState, depth: usize, index: usize, over: Range<usize>) -> Option<Act> {
    let selection = state.selection();
    let at = selection.resolved_from();
    let list = at.node(depth);
    let block = list.child(index);
    let mut others = over.clone().map(|other| list.child(other));
    let fixed = |node: &Node| node.ty().name() == "scene_header";
    if fixed(block) || others.clone().any(fixed) {
        return Some(Act::Stay);
    }
    let start = at.pos_at_index(index, depth);
    let size = block.node_size();
    let passed: usize = others.by_ref().map(Node::node_size).sum();
    let to = match over.start > index {
        true => start + passed,
        false => start - passed,
    };
    let shift = |pos: usize| pos - start + to;
    let block = block.clone();
    let mut tr = state.tr();
    tr.delete(start, start + size).ok()?;
    tr.insert_node(to, block.clone()).ok()?;
    let left = if to < start { start + size } else { start };
    left_row(&mut tr, &block, left)?;
    joined_row(&mut tr, to)?;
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

/// The name of [`Rows`], and of what `aimDrop` tells it.
const ROWS: &str = "rows";

/// What is typed and dropped where cards are.
struct Rows;

impl Rows {
    fn aim(state: &EditorState) -> Option<usize> {
        *PluginKey::new(ROWS).get_state::<Option<usize>>(state)?
    }
}

impl PluginSpec for Rows {
    fn key(&self) -> PluginKey {
        PluginKey::new(ROWS)
    }

    fn init_state(&self, _: &EditorStateConfig, _: &EditorState) -> Option<PluginState> {
        Some(Arc::new(None::<usize>))
    }

    fn apply_state(
        &self,
        tr: &Transaction,
        value: &PluginState,
        _: &EditorState,
        _: &EditorState,
    ) -> PluginState {
        let told = tr.meta_entries().find(|(key, _)| *key == ROWS);
        match told {
            Some((_, at)) => Arc::new(place(at).ok()),
            None if tr.doc_changed() => Arc::new(None::<usize>),
            None => value.clone(),
        }
    }

    /// What is typed on a card goes below it, and does not replace it.
    fn handle_text_input(
        &self,
        state: &EditorState,
        _: usize,
        _: usize,
        text: &str,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        if !selected(state).is_some_and(Node::is_atom) {
            return false;
        }
        if text.trim().is_empty() {
            return true;
        }
        if let Some(tr) = write_below(state, text) {
            dispatch(tr);
        }
        true
    }

    fn handle_drop(
        &self,
        state: &EditorState,
        slice: &Slice,
        pos: usize,
        moved: bool,
        dispatch: &mut dyn FnMut(Transaction),
    ) -> bool {
        // Only what a handle carries is a whole block; text finds its place.
        if !moved || selected(state).is_none() {
            return false;
        }
        let to = Self::aim(state).unwrap_or_else(|| past_row(state.doc(), slice, pos));
        if let Some(tr) = put(state, slice, to) {
            dispatch(tr);
        }
        true
    }
}

fn write_below(state: &EditorState, text: &str) -> Option<Transaction> {
    let at = state.selection().to();
    let mut tr = state.tr();
    let next = state.doc().resolve(at).ok()?.node_after();
    let waits = |node: &Node| node.ty().name() == "narration_block" && node.content().size() == 0;
    if !next.as_ref().is_some_and(waits) {
        tr.insert_node(at, narration(state, None, Fragment::empty())?)
            .ok()?;
    }
    caret(&mut tr, at + 1);
    tr.insert_text(text, None, None);
    tr.set_origin(TransactionOrigin::Input);
    tr.scroll_into_view();
    Some(tr)
}

/// Where blocks go that are dropped at `pos`: not between the cards of a row,
/// where only another card belongs.
fn past_row(doc: &Node, slice: &Slice, pos: usize) -> usize {
    let Ok(at) = doc.resolve(pos) else {
        return pos;
    };
    let index = at.index(0);
    let beside = |index: usize| doc.maybe_child(index).is_some_and(in_row);
    let cards = slice.content.first_child().is_some_and(in_row);
    if at.depth > 0 || cards || index == 0 || !beside(index - 1) || !beside(index) {
        return pos;
    }
    start_of(doc, row(doc, index).end)
}

/// Moves the selected block to `to`; `None` when it is there.
fn put(state: &EditorState, slice: &Slice, to: usize) -> Option<Transaction> {
    let (from, end) = (state.selection().from(), state.selection().to());
    if (from..=end).contains(&to) {
        return None;
    }
    let mut tr = state.tr();
    tr.delete(from, end).ok()?;
    let at = tr.mapping.map(to, 1);
    tr.insert(at, slice.content.clone()).ok()?;
    if let Some(card) = slice.content.first_child() {
        let left = if at < from { end } else { from };
        left_row(&mut tr, card, left)?;
        joined_row(&mut tr, at)?;
    }
    let place = tr.doc().resolve(at).ok()?;
    let selection = match place.node_after() {
        Some(node) if node.is_atom() => NodeSelection::create(tr.doc(), at),
        _ => Selection::near(&place, 1),
    };
    tr.set_selection(selection);
    tr.set_origin(TransactionOrigin::Drop);
    Some(tr)
}

#[cfg(test)]
mod tests {
    use kuroko_script::Shorthands;
    use nsh_base::rich_editor::model::SchemaSpec;

    use super::*;
    use crate::document::Doc;

    /// A scene in the editor, with `|` where the caret is and `«` before the
    /// card that is selected.
    fn editor(source: &str) -> EditorState {
        let schema = SchemaSpec::from_json(&super::schema()).unwrap();
        let plain = source.replace('«', "");
        let doc = Doc::read(&plain, &Shorthands::default()).doc.to_json();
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
                .merge("", &Shorthands::default())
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

    /// The scene after a key, and the card that is selected then.
    fn chosen(source: &str, act: impl Fn(&EditorState) -> Option<Act>) -> (String, String) {
        let state = editor(source);
        let state = match act(&state) {
            Some(Act::Do(tr)) => state.apply(*tr).unwrap(),
            _ => state,
        };
        state.doc().check().unwrap();
        let source = |node: &Node| Some(node.attrs().get("source")?.as_str()?.to_owned());
        let card = selected(&state).and_then(source);
        let text = Doc::from_json(&state.doc().to_json())
            .unwrap()
            .merge("", &Shorthands::default())
            .text;
        (text, card.unwrap_or_default())
    }

    const ROW: &str = "## a\n\nOne.\n\n@se a\n@se b\n@se c\n\nTwo.\n";

    #[test]
    fn text_goes_past_a_whole_row() {
        let up = |state: &EditorState| move_block(state, false);
        let down = |state: &EditorState| move_block(state, true);
        is(
            &ROW.replace("One", "O|ne"),
            down,
            "## a\n\n@se a\n@se b\n@se c\n\nO|ne.\n\nTwo.\n",
        );
        is(
            &ROW.replace("Two", "T|wo"),
            up,
            "## a\n\nOne.\n\nT|wo.\n\n@se a\n@se b\n@se c\n",
        );
        // A jump leads elsewhere, so it is in no row.
        is(
            "## a\n\nO|ne.\n\n@se a\n@jump #a\n",
            down,
            "## a\n\n@se a\n\nO|ne.\n\n@jump #a\n",
        );
    }

    #[test]
    fn a_card_moves_in_its_row_and_out_of_it() {
        let middle = ROW.replace("@se b", "«@se b");
        let (text, card) = chosen(&middle, |state| move_in_row(state, false));
        assert_eq!(text, ROW.replace("@se a\n@se b", "@se b\n@se a"));
        assert_eq!(card, "@se b");
        let last = ROW.replace("@se c", "«@se c");
        assert_eq!(chosen(&last, |state| move_in_row(state, true)).0, ROW);
        let (text, card) = chosen(&middle, |state| move_block(state, false));
        assert_eq!(text, "## a\n\n@se b\n\nOne.\n\n@se a\n@se c\n\nTwo.\n");
        assert_eq!(card, "@se b");
        let (text, _) = chosen(&middle, |state| move_block(state, true));
        assert_eq!(text, "## a\n\nOne.\n\n@se a\n@se c\n\nTwo.\n\n@se b\n");
    }

    #[test]
    fn up_and_down_leave_a_row() {
        let source = ROW.replace("@se b", "«@se b");
        for down in [false, true] {
            let state = editor(&source);
            let Some(Act::Do(tr)) = leave_row(&state, down) else {
                panic!("it stays");
            };
            let state = state.apply(*tr).unwrap();
            let text = state.selection().resolved_from().parent().text_content();
            assert_eq!(text, if down { "Two." } else { "One." });
        }
        // Nothing is below it.
        let alone = editor("## a\n\n@se a\n«@se b\n");
        assert!(matches!(leave_row(&alone, true), Some(Act::Stay)));
    }

    #[test]
    fn left_and_right_go_from_card_to_card() {
        let go = |from: &str, right: bool| {
            let state = editor(&ROW.replace(from, &format!("«{from}")));
            let Some(Act::Do(tr)) = step(&state, right) else {
                panic!("it stays");
            };
            let state = state.apply(*tr).unwrap();
            match selected(&state) {
                Some(card) => card.attrs()["source"].as_str().unwrap().to_owned(),
                None => state.selection().resolved_from().parent().text_content(),
            }
        };
        assert_eq!(go("@se a", true), "@se b");
        assert_eq!(go("@se c", false), "@se b");
        assert_eq!(go("@se c", true), "Two.");
        assert_eq!(go("@se a", false), "One.");
    }

    #[test]
    fn typing_on_a_card_goes_on_below_it() {
        let write = |state: &EditorState| write_below(state, "Hi").map(|tr| Act::Do(Box::new(tr)));
        is(
            "## a\n\n«@se a\n@se b\n",
            write,
            "## a\n\n@se a\n\nHi|\n\n@se b\n",
        );
        let mut deleted = Vec::new();
        Rows.handle_text_input(&editor("## a\n\n«@se a\n"), 0, 0, " ", &mut |tr| {
            deleted.push(tr);
        });
        assert!(deleted.is_empty());
    }

    #[test]
    fn a_card_is_taken_away_and_the_next_one_chosen() {
        let (text, card) = chosen(&ROW.replace("@se b", "«@se b"), backspace);
        assert_eq!(text, ROW.replace("@se b\n", ""));
        assert_eq!(card, "@se c");
        assert_eq!(chosen(&ROW.replace("@se c", "«@se c"), delete).1, "@se b");
        // The last block leaves a line to write in.
        assert_eq!(chosen("## a\n\n«@se a\n", delete).0, "## a\n");
    }

    #[test]
    fn a_condition_goes_as_a_whole() {
        let inside = "## a\n\n@if b\n@if c\n\nOne.\n\n@endif\n@else\n\nTwo.\n\n@endif\n\nThree.\n";
        // As a scene is written that nobody wrote by hand.
        let own = Shorthands::default();
        let plain = |source: &str| Doc::read(source, &own).doc.merge("", &own).text;
        let rest = plain("## a\n\n@if c\n\nOne.\n\n@endif\n\nTwo.\n\nThree.\n");
        assert_eq!(
            chosen(&inside.replacen("@if b", "«@if b", 1), backspace).0,
            rest
        );
        assert_eq!(
            chosen(
                &inside.replace("\nTwo.\n\n@endif", "\nTwo.\n\n«@endif"),
                backspace
            )
            .0,
            rest
        );
        let (text, _) = chosen(&inside.replace("@else", "«@else"), backspace);
        assert_eq!(text, plain(&inside.replace("@else\n", "")));
    }

    #[test]
    fn what_is_dropped_finds_its_place() {
        let drop = |source: &str, before: &str, aim: bool| {
            let mut state = editor(source);
            if source.contains('|') {
                let at = state.selection().resolved_from().before(1);
                let mut tr = state.tr();
                select(&mut tr, at);
                state = state.apply(tr).unwrap();
            }
            let doc = state.doc().clone();
            let cards = (0..doc.child_count()).find(|&at| {
                let source = doc.child(at).attrs().get("source").and_then(Value::as_str);
                source == Some(before)
            });
            let pos = start_of(&doc, cards.unwrap());
            let slice = Slice::new(selected(&state).unwrap().clone().into(), 0, 0);
            let to = if aim {
                pos
            } else {
                past_row(&doc, &slice, pos)
            };
            let state = match put(&state, &slice, to) {
                Some(tr) => state.apply(tr).unwrap(),
                None => state,
            };
            Doc::from_json(&state.doc().to_json())
                .unwrap()
                .merge("", &Shorthands::default())
                .text
        };
        // Text does not come between the cards of a row.
        assert_eq!(
            drop(&ROW.replace("One", "O|ne"), "@se b", false),
            "## a\n\n@se a\n@se b\n@se c\n\nOne.\n\nTwo.\n"
        );
        assert_eq!(drop(&ROW.replace("One", "O|ne"), "@se a", false), ROW);
        // A card does.
        assert_eq!(
            drop(&ROW.replace("@se c", "«@se c"), "@se b", true),
            "## a\n\nOne.\n\n@se a\n@se c\n@se b\n\nTwo.\n"
        );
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
