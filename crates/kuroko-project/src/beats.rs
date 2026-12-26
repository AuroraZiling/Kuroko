//! Beats, and finding one again after the script was edited.

use kuroko_script::{
    Span,
    ast::{Block, BlockKind, Directive, Inline, InlineKind, Label},
};
use serde::{Deserialize, Serialize};

use crate::project::{Project, Scene};

/// What the story stops for at a beat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum BeatKind {
    Dialogue,
    Narration,
    Choice,
    Call,
    Wait,
    Video,
}

/// One beat of a label.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BeatInfo {
    /// What it is.
    pub kind: BeatKind,
    /// The frozen id.
    pub id: Option<String>,
    /// The fingerprint of its normalized text.
    pub text_hash: u64,
    /// Who says it, as the script writes them.
    pub speaker: Option<String>,
    /// Its text without tags, for lists.
    pub text: String,
    /// Where it was written.
    pub span: Span,
}

/// The beats of one label in source order, every branch included. A beat's
/// position in the list is its ordinal.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LabelBeats {
    /// The label's id.
    pub label: String,
    /// The beats.
    pub beats: Vec<BeatInfo>,
}

/// Where a beat is, in terms that survive editing the script.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BeatAnchor {
    /// The scene's id.
    pub scene: String,
    /// The label's id.
    pub label: String,
    /// The beat's position in its label.
    pub ordinal: usize,
    /// The fingerprint of the beat's normalized text, in hexadecimal: JSON
    /// numbers of JavaScript hosts do not hold 64 bits.
    pub text_hash: String,
    /// The frozen id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat_id: Option<String>,
}

/// How a [`BeatAnchor`] was found again, from the most to the least certain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchLevel {
    /// By its frozen id.
    Id,
    /// By its text, in its label.
    Fingerprint,
    /// By its position in its label.
    Ordinal,
    /// The beat is gone; its label's start stands in for it.
    LabelStart,
}

/// A beat found for a [`BeatAnchor`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnchorMatch {
    /// The scene's id.
    pub scene: String,
    /// The label's id.
    pub label: String,
    /// The beat's position, or `None` for the label's start.
    pub ordinal: Option<usize>,
    /// How it was found.
    pub level: MatchLevel,
}

impl Scene {
    /// The beats of a label. Where two have its id, which is an error, the one
    /// that has any stands for both: whatever is written above a scene's
    /// `## start` makes a `start` of its own.
    pub fn label_beats(&self, label: &str) -> Option<&LabelBeats> {
        let mut named = self.beats().iter().filter(|beats| beats.label == label);
        let first = named.clone().next()?;
        Some(named.find(|beats| !beats.beats.is_empty()).unwrap_or(first))
    }

    /// The anchor of a beat.
    pub fn anchor(&self, label: &str, ordinal: usize) -> Option<BeatAnchor> {
        let beat = self.label_beats(label)?.beats.get(ordinal)?;
        Some(BeatAnchor {
            scene: self.id.clone(),
            label: label.to_owned(),
            ordinal,
            text_hash: format!("{:016x}", beat.text_hash),
            beat_id: beat.id.clone(),
        })
    }

    /// The anchor of the beat at or after a byte offset, else the last one
    /// before it: what a cursor in an editor points at.
    pub fn anchor_at(&self, offset: usize) -> Option<BeatAnchor> {
        let label = self
            .ast
            .labels
            .iter()
            .rposition(|label| label.span.start <= offset)?;
        let LabelBeats { label, beats } = &self.beats()[label];
        // A call among a choice's options comes after the choice it is inside of.
        let ordinal = beats
            .iter()
            .rposition(|beat| beat.span.contains(offset))
            .or_else(|| beats.iter().position(|beat| beat.span.start > offset));
        self.anchor(label, ordinal.unwrap_or(beats.len().checked_sub(1)?))
    }
}

impl Project {
    /// Finds a beat again: by its frozen id, by its text, by its position,
    /// and else its label. `None` when the label is gone too.
    pub fn find_beat(&self, anchor: &BeatAnchor) -> Option<AnchorMatch> {
        let found = |scene: &str, label: &str, ordinal, level| {
            Some(AnchorMatch {
                scene: scene.to_owned(),
                label: label.to_owned(),
                ordinal,
                level,
            })
        };
        if let Some(id) = &anchor.beat_id {
            for scene in self.scenes() {
                for LabelBeats { label, beats } in scene.beats() {
                    let ordinal = beats.iter().position(|beat| beat.id.as_ref() == Some(id));
                    if ordinal.is_some() {
                        return found(&scene.id, label, ordinal, MatchLevel::Id);
                    }
                }
            }
        }
        let beats = &self.scene(&anchor.scene)?.label_beats(&anchor.label)?.beats;
        let same_text = beats
            .iter()
            .enumerate()
            .filter(|(_, beat)| format!("{:016x}", beat.text_hash) == anchor.text_hash)
            .map(|(ordinal, _)| ordinal)
            .min_by_key(|ordinal| ordinal.abs_diff(anchor.ordinal));
        let (ordinal, level) = if same_text.is_some() {
            (same_text, MatchLevel::Fingerprint)
        } else if anchor.ordinal < beats.len() {
            (Some(anchor.ordinal), MatchLevel::Ordinal)
        } else {
            (None, MatchLevel::LabelStart)
        };
        found(&anchor.scene, &anchor.label, ordinal, level)
    }
}

/// A beat that something is going to be written at, held among the beats its
/// file has now.
///
/// [`Project::find_beat`] finds a place to go on at and settles for the most
/// likely one, which is right for whoever reads. Whatever is written has to
/// reach the very beat it was meant for: [`Project::trace_beat`] finds that one
/// or says why it cannot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldBeat {
    /// The scene's file.
    pub file: String,
    /// Which of `beats` it is.
    pub at: usize,
    /// Every beat of the file in source order.
    pub beats: Vec<BeatMark>,
}

/// What a beat is told from others by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatMark {
    /// What it is.
    pub kind: BeatKind,
    /// The fingerprint of its normalized text, as a [`BeatAnchor`] has it.
    pub text_hash: String,
    /// The frozen id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

impl BeatMark {
    /// Whether `now` can be this beat, untouched. One that had no id may have
    /// been given one.
    fn is(&self, now: &Self) -> bool {
        self.kind == now.kind
            && self.text_hash == now.text_hash
            && (self.id.is_none() || self.id == now.id)
    }
}

/// What became of a [`HeldBeat`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "now", rename_all = "lowercase")]
pub enum TracedBeat {
    /// It is there, wherever it is now.
    Same {
        /// Where it is.
        anchor: BeatAnchor,
    },
    /// Something else is said in its place.
    Changed {
        /// Where that is.
        anchor: BeatAnchor,
    },
    /// It is not in the file any more.
    Gone,
    /// More than one beat could be it.
    Unclear,
}

/// How many pairs of beats are compared, at most, to tell equal ones apart.
const PAIRS: usize = 4_000_000;

impl Project {
    /// Holds the beat at `anchor`, for writing at it later. `None` unless it is
    /// exactly there.
    pub fn hold_beat(&self, anchor: &BeatAnchor) -> Option<HeldBeat> {
        let scene = self.scene(&anchor.scene)?;
        if scene.anchor(&anchor.label, anchor.ordinal).as_ref() != Some(anchor) {
            return None;
        }
        let beats = scene.marked_beats();
        let own = |(label, ordinal, _): &(&str, usize, BeatMark)| {
            *label == anchor.label && *ordinal == anchor.ordinal
        };
        Some(HeldBeat {
            file: scene.file.clone(),
            at: beats.iter().position(own)?,
            beats: beats.into_iter().map(|(_, _, mark)| mark).collect(),
        })
    }

    /// What became of a beat since it was held: by its frozen id, or else by
    /// what the edits between then and now leave no doubt about.
    pub fn trace_beat(&self, held: &HeldBeat) -> TracedBeat {
        let Some(was) = held.beats.get(held.at) else {
            return TracedBeat::Gone;
        };
        if let Some(anchor) = self.beat_with_id(was) {
            return TracedBeat::Same { anchor };
        }
        let Some(scene) = self.scene_in(&held.file) else {
            return TracedBeat::Gone;
        };
        let now = scene.marked_beats();
        let marks: Vec<_> = now.iter().map(|(_, _, mark)| mark).collect();
        let at = match counterpart(&held.beats, &marks, held.at) {
            Counterpart::One(at) => at,
            Counterpart::None => return TracedBeat::Gone,
            Counterpart::Several => return TracedBeat::Unclear,
        };
        let (label, ordinal, mark) = &now[at];
        match scene.anchor(label, *ordinal) {
            Some(anchor) if was.is(mark) => TracedBeat::Same { anchor },
            Some(anchor) => TracedBeat::Changed { anchor },
            None => TracedBeat::Gone,
        }
    }

    /// The only beat with the id of `mark`, if it still is of its kind.
    fn beat_with_id(&self, mark: &BeatMark) -> Option<BeatAnchor> {
        let id = mark.id.as_ref()?;
        let all = self.scenes().flat_map(|scene| {
            let beats = scene.marked_beats().into_iter();
            beats.map(move |(label, ordinal, mark)| (scene, label, ordinal, mark))
        });
        let mut own = all.filter(|(_, _, _, mark)| mark.id.as_ref() == Some(id));
        let (scene, label, ordinal, found) = own.next()?;
        (own.next().is_none() && found.kind == mark.kind)
            .then(|| scene.anchor(label, ordinal))
            .flatten()
    }
}

impl Scene {
    /// Every beat an anchor can point at, with its label and its position there.
    fn marked_beats(&self) -> Vec<(&str, usize, BeatMark)> {
        let own = |beats: &&LabelBeats| {
            let named = self.label_beats(&beats.label);
            named.is_some_and(|named| std::ptr::eq(named, *beats))
        };
        let labels = self.beats().iter().filter(own);
        let beats = labels.flat_map(|LabelBeats { label, beats }| {
            let marks = beats.iter().enumerate();
            marks.map(move |(ordinal, beat)| {
                let mark = BeatMark {
                    kind: beat.kind,
                    text_hash: format!("{:016x}", beat.text_hash),
                    id: beat.id.clone(),
                };
                (label.as_str(), ordinal, mark)
            })
        });
        beats.collect()
    }
}

/// What stands for an element after the list was edited.
#[derive(Debug, PartialEq, Eq)]
enum Counterpart {
    One(usize),
    None,
    Several,
}

/// Follows `was[at]` into `now` through the fewest changes that make one list
/// of the other. Often there are several ways to make as few: of two equal lines
/// in a row, either may be the one that was taken out. It is followed only
/// where every one of them agrees.
fn counterpart(was: &[BeatMark], now: &[&BeatMark], at: usize) -> Counterpart {
    let (rows, width) = (was.len() + 1, now.len() + 1);
    let same = |a: usize, b: usize| was[a].is(now[b]);
    if rows.saturating_mul(width) > PAIRS {
        let alike = |beats: usize| match beats {
            0 => Counterpart::None,
            _ => Counterpart::Several,
        };
        let there: Vec<_> = (0..now.len()).filter(|&to| same(at, to)).collect();
        let before = was.iter().filter(|other| other.is(&was[at])).count();
        return match there[..] {
            [only] if before == 1 => Counterpart::One(only),
            _ => alike(there.len()),
        };
    }
    // How many changes make `now[..b]` of `was[..a]`, and `now[b..]` of `was[a..]`.
    let cell = |a: usize, b: usize| a * width + b;
    let mut before = vec![0_u32; rows * width];
    let mut after = vec![0_u32; rows * width];
    for a in 0..rows {
        for b in 0..width {
            before[cell(a, b)] = match (a, b) {
                (0, left) | (left, 0) => left as u32,
                _ => {
                    let other = u32::from(!same(a - 1, b - 1));
                    (before[cell(a - 1, b - 1)] + other)
                        .min(before[cell(a - 1, b)] + 1)
                        .min(before[cell(a, b - 1)] + 1)
                }
            };
        }
    }
    for a in (0..rows).rev() {
        for b in (0..width).rev() {
            after[cell(a, b)] = match (was.len() - a, now.len() - b) {
                (0, left) | (left, 0) => left as u32,
                _ => {
                    let other = u32::from(!same(a, b));
                    (after[cell(a + 1, b + 1)] + other)
                        .min(after[cell(a + 1, b)] + 1)
                        .min(after[cell(a, b + 1)] + 1)
                }
            };
        }
    }
    let fewest = before[cell(was.len(), now.len())];
    let taken_out = (0..width).any(|b| before[cell(at, b)] + 1 + after[cell(at + 1, b)] == fewest);
    let mut stands = (0..now.len()).filter(|&b| {
        let other = u32::from(!same(at, b));
        before[cell(at, b)] + other + after[cell(at + 1, b + 1)] == fewest
    });
    match (stands.next(), stands.next(), taken_out) {
        (Some(only), None, false) => Counterpart::One(only),
        (None, _, true) => Counterpart::None,
        _ => Counterpart::Several,
    }
}

pub(crate) fn label_beats(label: &Label) -> LabelBeats {
    let mut beats = Vec::new();
    collect(&label.body, &mut beats);
    LabelBeats {
        label: label.id.clone(),
        beats,
    }
}

fn collect(blocks: &[Block], beats: &mut Vec<BeatInfo>) {
    for block in blocks {
        let (kind, key, text) = match &block.kind {
            BlockKind::Dialogue(dialogue) => {
                let text = plain_text(&dialogue.text);
                (
                    BeatKind::Dialogue,
                    format!("{}\u{1f}{text}", dialogue.speaker),
                    text,
                )
            }
            BlockKind::Narration(inlines) => {
                let text = plain_text(inlines);
                (BeatKind::Narration, text.clone(), text)
            }
            BlockKind::Choice(choice) => {
                let labels: Vec<_> = choice
                    .options
                    .iter()
                    .map(|option| plain_text(&option.label))
                    .collect();
                let text = labels.join(" / ");
                (BeatKind::Choice, text.clone(), text)
            }
            BlockKind::Directive(directive) => {
                let mut found = directive_beats(directive, *block.span);
                // An id is for one beat, and a directive of the project's own may
                // have several.
                if directive.is_beat() {
                    let id = block.id.as_ref().map(|id| id.id.clone());
                    found.iter_mut().for_each(|beat| beat.id.clone_from(&id));
                }
                beats.append(&mut found);
                continue;
            }
            BlockKind::If(block) => {
                for branch in &block.branches {
                    collect(&branch.body, beats);
                }
                continue;
            }
            BlockKind::Comment(_) | BlockKind::Invalid(_) => continue,
        };
        let speaker = match &block.kind {
            BlockKind::Dialogue(dialogue) => Some(dialogue.speaker.clone()),
            _ => None,
        };
        beats.push(BeatInfo {
            kind,
            speaker,
            id: block.id.as_ref().map(|id| id.id.clone()),
            text_hash: fingerprint(kind, &key),
            text,
            span: *block.span,
        });
        // A call among an option's actions stops the story too.
        if let BlockKind::Choice(choice) = &block.kind {
            for action in choice.options.iter().flat_map(|option| &option.actions) {
                beats.append(&mut directive_beats(&action.directive, *action.span));
            }
        }
    }
}

/// The beats `directive` stands for, without an id.
fn directive_beats(directive: &Directive, span: Span) -> Vec<BeatInfo> {
    let beats = directive.parts().iter().filter(|part| part.is_beat());
    let beats = beats.map(|part| {
        let (kind, text) = match part {
            Directive::Call(call) => (BeatKind::Call, call.target.clone()),
            Directive::Video { key, .. } => (BeatKind::Video, key.clone()),
            _ => (BeatKind::Wait, String::new()),
        };
        BeatInfo {
            kind,
            speaker: None,
            id: None,
            text_hash: fingerprint(kind, &text),
            text,
            span,
        }
    });
    beats.collect()
}

/// What a player reads, with variables as `{{path}}`.
pub(crate) fn plain_text(inlines: &[Inline]) -> String {
    let mut text = String::new();
    push_text(inlines, &mut text);
    text
}

fn push_text(inlines: &[Inline], out: &mut String) {
    for inline in inlines {
        match &inline.kind {
            InlineKind::Text(text)
            | InlineKind::Ruby { base: text, .. }
            | InlineKind::Term { text, .. } => out.push_str(text),
            InlineKind::Var(path) => {
                out.push_str("{{");
                out.push_str(path);
                out.push_str("}}");
            }
            kind => push_text(kind.children().unwrap_or_default(), out),
        }
    }
}

/// FNV-1a over the letters and digits of the text, so that spacing, case and
/// punctuation can change without losing the beat. Text without any, such as
/// `……`, counts as it is.
fn fingerprint(kind: BeatKind, text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |text: &str| {
        for byte in text.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    add(match kind {
        BeatKind::Dialogue => "d",
        BeatKind::Narration => "n",
        BeatKind::Choice => "c",
        BeatKind::Call => "f",
        BeatKind::Wait => "w",
        BeatKind::Video => "v",
    });
    let letters: String = text
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    add(if letters.is_empty() { text } else { &letters });
    hash
}
