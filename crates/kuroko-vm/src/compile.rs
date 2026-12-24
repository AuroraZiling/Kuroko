//! Scenes as a flat list of operations.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_project::{AssetKind, LOCAL_PREFIX, NodeId, PERSISTENT_PREFIX, Project};
use kuroko_script::{
    Expr,
    ast::{
        AssignOp, Block, BlockKind, CallDirective, Choice, ChoiceLimit, Dialogue, DialogueMode,
        Directive, DisabledIf, Inline, JumpTarget, LabelCall, ModeChange,
    },
    expr::{BinaryOp, ExprKind},
    name_vars,
};

use crate::{
    replay::Within,
    story::{GalleryImage, MusicPiece},
};

/// The operations of every scene, one after the other.
#[derive(Debug, Default)]
pub(crate) struct Program {
    pub(crate) ops: Vec<Op>,
    /// Where each op was written.
    pub(crate) origins: Vec<Origin>,
    pub(crate) beats: Vec<BeatPlace>,
    /// The first op of each label, by scene and label.
    pub(crate) labels: BTreeMap<(String, String), usize>,
    /// Whether a label begins at an op.
    pub(crate) starts: Vec<bool>,
    /// The calls of labels.
    pub(crate) calls: Vec<CallPlace>,
    /// Scene ids, by [`Origin::scene`].
    pub(crate) scenes: Vec<String>,
    pub(crate) gallery: Vec<GalleryImage>,
    pub(crate) music: Vec<MusicPiece>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Origin {
    pub(crate) scene: usize,
    pub(crate) offset: usize,
}

/// Which beat of the project a beat op is.
#[derive(Debug)]
pub(crate) struct BeatPlace {
    pub(crate) scene: usize,
    pub(crate) label: String,
    pub(crate) ordinal: usize,
    pub(crate) op: usize,
}

/// Where a call of a label is.
#[derive(Debug)]
pub(crate) struct CallPlace {
    pub(crate) scene: usize,
    pub(crate) label: String,
    /// Its position among the calls of its label.
    pub(crate) ordinal: usize,
    pub(crate) op: usize,
    /// The scene and the label that are called.
    pub(crate) target: (String, String),
}

#[derive(Debug)]
pub(crate) enum Op {
    /// Staging, `@mode` included.
    Stage(Directive),
    /// `@set`, and `@local`, whose variable has the prefix scripts read it with.
    Set {
        var: String,
        op: AssignOp,
        value: Expr,
        /// Set where a `persistent.` variable grows out of its own value: the
        /// place of the assignment. The profile does not go back when the
        /// player does, so that passing here again must not count again.
        once: Option<String>,
    },
    /// Goes on at `otherwise` unless the condition holds.
    Branch {
        condition: Expr,
        otherwise: usize,
    },
    Goto(usize),
    /// A jump to a label that does not exist.
    Dangling(String),
    /// `@call` of a label: goes on at `target`, and once that is over at the
    /// next op.
    Enter {
        target: usize,
        args: Vec<(String, Expr)>,
        /// The variable receiving what comes back.
        bind: Option<String>,
        /// The mode of the label's scene, when that is another one.
        mode: Option<DialogueMode>,
    },
    /// The call of a label that does not exist: it is passed over.
    Uncalled(String),
    /// `@random`.
    Random {
        var: String,
        low: Expr,
        high: Expr,
    },
    Ending {
        id: String,
        title: Option<String>,
    },
    /// `@return`, or the end of a scene: back to where the label was called,
    /// or the end of the story.
    Return {
        value: Option<Expr>,
    },
    /// The story stops here.
    Beat {
        beat: usize,
        stop: StopOp,
    },
}

#[derive(Debug)]
pub(crate) enum StopOp {
    Dialogue(Dialogue),
    Narration(Vec<Inline>),
    /// `end` follows the menu.
    Choice {
        options: Vec<OptionOp>,
        limit: Option<ChoiceLimit>,
        end: usize,
    },
    Call(CallDirective),
    Wait {
        duration_ms: u32,
        locked: bool,
    },
    Video {
        key: String,
        skippable: bool,
    },
}

#[derive(Debug)]
pub(crate) struct OptionOp {
    pub(crate) label: Vec<Inline>,
    pub(crate) condition: Option<Expr>,
    pub(crate) disabled_if: Option<DisabledIf>,
    /// The option's first action.
    pub(crate) target: usize,
}

const PENDING: usize = usize::MAX;

impl Program {
    /// Compiles `project`. What is `within` some labels is over where the story
    /// goes on to others.
    pub(crate) fn new(project: &Project, within: Option<&Within>) -> Self {
        let mut compiler = Compiler {
            project,
            within,
            program: Self::default(),
            jumps: Vec::new(),
            shown: BTreeSet::new(),
            played: BTreeSet::new(),
            label: String::new(),
            ordinal: 0,
            counters: 0,
            called: 0,
        };
        for scene in project.scenes() {
            compiler.program.scenes.push(scene.id.clone());
            let labels = &scene.ast.labels;
            for (label, next) in labels
                .iter()
                .zip(labels.iter().skip(1).map(Some).chain([None]))
            {
                let start = compiler.program.ops.len();
                let key = (scene.id.clone(), label.id.clone());
                // Of two labels with one id, which is an error, the first counts.
                compiler.program.labels.entry(key).or_insert(start);
                compiler.label.clone_from(&label.id);
                compiler.ordinal = 0;
                compiler.counters = 0;
                compiler.called = 0;
                compiler.blocks(&label.body);
                if next.is_some_and(|next| compiler.ends(&scene.id, &next.id)) {
                    compiler.push(Op::Return { value: None }, label.span.start);
                }
            }
            compiler.push(Op::Return { value: None }, scene.source.len());
        }
        compiler.finish()
    }

    /// The first op of a label.
    pub(crate) fn label(&self, scene: &str, label: &str) -> Option<usize> {
        self.labels
            .get(&(scene.to_owned(), label.to_owned()))
            .copied()
    }

    /// Calls `visit` with every op that can follow `op` in the same label or one
    /// it goes on to, conditions left aside. A call is over in one step, and
    /// nothing follows a `@return`.
    pub(crate) fn successors(&self, op: usize, visit: &mut impl FnMut(usize)) {
        match &self.ops[op] {
            Op::Goto(to) => visit(*to),
            Op::Branch { otherwise, .. } => {
                visit(op + 1);
                visit(*otherwise);
            }
            Op::Dangling(_) | Op::Ending { .. } | Op::Return { .. } => {}
            Op::Beat {
                stop: StopOp::Choice { options, end, .. },
                ..
            } => {
                options.iter().for_each(|option| visit(option.target));
                visit(*end);
            }
            Op::Beat { .. }
            | Op::Stage(_)
            | Op::Set { .. }
            | Op::Random { .. }
            | Op::Enter { .. }
            | Op::Uncalled(_) => visit(op + 1),
        }
    }

    /// The op of a beat, by its position in the project.
    pub(crate) fn beat(&self, scene: &str, label: &str, ordinal: usize) -> Option<usize> {
        self.beats
            .iter()
            .find(|beat| {
                beat.ordinal == ordinal && beat.label == label && self.scenes[beat.scene] == scene
            })
            .map(|beat| beat.op)
    }
}

struct Compiler<'a> {
    project: &'a Project,
    within: Option<&'a Within>,
    program: Program,
    /// Jumps by op, resolved once every label is known.
    jumps: Vec<(usize, (String, String))>,
    /// CGs already in the gallery.
    shown: BTreeSet<String>,
    /// Music already listed.
    played: BTreeSet<String>,
    label: String,
    ordinal: usize,
    /// How many ops of the label have a place in [`Op::Set::once`].
    counters: usize,
    /// How many labels the label has called.
    called: usize,
}

impl Compiler<'_> {
    fn finish(mut self) -> Program {
        for (op, target) in self.jumps {
            self.program.ops[op] = match self.program.labels.get(&target) {
                Some(start) => Op::Goto(*start),
                None => Op::Dangling(format!("{}#{}", target.0, target.1)),
            };
        }
        let Program {
            ops,
            calls,
            labels,
            starts,
            ..
        } = &mut self.program;
        starts.resize(ops.len(), false);
        for start in labels.values() {
            starts[*start] = true;
        }
        for call in calls {
            let Op::Enter { target, .. } = &mut ops[call.op] else {
                continue;
            };
            match labels.get(&call.target) {
                Some(start) => *target = *start,
                None => {
                    let (scene, label) = &call.target;
                    ops[call.op] = Op::Uncalled(format!("{scene}#{label}"));
                }
            }
        }
        self.program
    }

    fn push(&mut self, op: Op, offset: usize) -> usize {
        self.program.ops.push(op);
        let scene = self.program.scenes.len() - 1;
        self.program.origins.push(Origin { scene, offset });
        self.program.ops.len() - 1
    }

    /// Whether it is over where the current label goes on to this one.
    fn ends(&self, scene: &str, label: &str) -> bool {
        let current = &self.program.scenes[self.program.scenes.len() - 1];
        self.within.is_some_and(|within| {
            let from = NodeId::new(current, &self.label);
            within.ends(&from, &NodeId::new(scene, label))
        })
    }

    fn next(&self) -> usize {
        self.program.ops.len()
    }

    fn beat(&mut self, stop: StopOp, offset: usize) -> usize {
        let beat = self.program.beats.len();
        let op = self.push(Op::Beat { beat, stop }, offset);
        let scene = self.program.scenes.len() - 1;
        let place = BeatPlace {
            scene,
            label: self.label.clone(),
            ordinal: self.ordinal,
            op,
        };
        self.program.beats.push(place);
        self.ordinal += 1;
        op
    }

    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            let offset = block.span.start;
            match &block.kind {
                BlockKind::Comment(_) | BlockKind::Invalid(_) => {}
                BlockKind::Directive(directive) => self.directive(directive, offset),
                BlockKind::Dialogue(dialogue) => {
                    self.beat(StopOp::Dialogue(dialogue.clone()), offset);
                }
                BlockKind::Narration(text) => {
                    self.beat(StopOp::Narration(text.clone()), offset);
                }
                BlockKind::If(block) => {
                    let mut ends = Vec::new();
                    for branch in &block.branches {
                        let test = branch.condition.clone().map(|condition| {
                            let op = Op::Branch {
                                condition,
                                otherwise: PENDING,
                            };
                            self.push(op, branch.span.start)
                        });
                        self.blocks(&branch.body);
                        ends.push(self.push(Op::Goto(PENDING), offset));
                        let next = self.next();
                        if let Some(Op::Branch { otherwise, .. }) =
                            test.map(|test| &mut self.program.ops[test])
                        {
                            *otherwise = next;
                        }
                    }
                    self.land(&ends);
                }
                BlockKind::Choice(choice) => self.choice(choice, offset),
            }
        }
    }

    /// Points `ops`, which wait for it, at the next op.
    fn land(&mut self, ops: &[usize]) {
        let next = self.next();
        for op in ops {
            self.program.ops[*op] = Op::Goto(next);
        }
    }

    fn choice(&mut self, choice: &Choice, offset: usize) {
        let menu = self.beat(
            StopOp::Choice {
                options: Vec::new(),
                limit: choice.limit,
                end: PENDING,
            },
            offset,
        );
        let mut ends = Vec::new();
        let mut compiled = Vec::new();
        for option in &choice.options {
            compiled.push(OptionOp {
                label: option.label.clone(),
                condition: option.condition.clone(),
                disabled_if: option.disabled_if.clone(),
                target: self.next(),
            });
            for action in &option.actions {
                self.directive(&action.directive, action.span.start);
            }
            ends.push(self.push(Op::Goto(PENDING), option.span.start));
        }
        self.land(&ends);
        let next = self.next();
        if let Op::Beat {
            stop: StopOp::Choice { options, end, .. },
            ..
        } = &mut self.program.ops[menu]
        {
            *options = compiled;
            *end = next;
        }
    }

    /// The keys a script's `key` can mean: every file that the variables in it
    /// can choose.
    fn keys(&self, kind: AssetKind, key: &str) -> Vec<String> {
        match name_vars(key).next() {
            Some(_) => self.project.asset_choices(kind, key),
            None => vec![key.to_owned()],
        }
    }

    /// The scene and the label `target` means here, and the mode the scene
    /// starts in when that is another one.
    fn target(&self, target: &JumpTarget) -> ((String, String), Option<DialogueMode>) {
        let current = &self.program.scenes[self.program.scenes.len() - 1];
        let scene = target.scene.as_ref().unwrap_or(current).clone();
        // Every scene starts in its own mode, whichever label is entered.
        let other = (scene != *current).then(|| self.project.scene(&scene));
        let mode = other.flatten().map(|scene| scene.default_mode());
        ((scene, target.label.clone()), mode)
    }

    fn call(&mut self, call: &LabelCall, offset: usize) {
        let (target, mode) = self.target(&call.target);
        let enter = Op::Enter {
            target: PENDING,
            args: call.args.clone(),
            bind: call.bind.clone(),
            mode,
        };
        let op = self.push(enter, offset);
        self.program.calls.push(CallPlace {
            scene: self.program.scenes.len() - 1,
            label: self.label.clone(),
            ordinal: self.called,
            op,
            target,
        });
        self.called += 1;
    }

    fn directive(&mut self, directive: &Directive, offset: usize) {
        match directive {
            Directive::Custom(custom) => {
                for part in &custom.body {
                    self.directive(part, offset);
                }
            }
            Directive::Local { var, value, .. } => {
                let set = Op::Set {
                    var: format!("{LOCAL_PREFIX}{var}"),
                    op: AssignOp::Set,
                    value: value.clone(),
                    once: None,
                };
                self.push(set, offset);
            }
            Directive::Random { var, low, high, .. } => {
                let (var, low, high) = (var.clone(), low.clone(), high.clone());
                self.push(Op::Random { var, low, high }, offset);
            }
            Directive::Set { var, op, value, .. } => {
                let once = var.starts_with(PERSISTENT_PREFIX)
                    && (*op != AssignOp::Set || accumulates(value, var));
                let once = once.then(|| {
                    self.counters += 1;
                    let scene = &self.program.scenes[self.program.scenes.len() - 1];
                    format!("{scene}#{}:{}", self.label, self.counters)
                });
                self.push(
                    Op::Set {
                        var: var.clone(),
                        op: *op,
                        value: value.clone(),
                        once,
                    },
                    offset,
                );
            }
            Directive::Jump(target) => {
                let (target, mode) = self.target(target);
                if self.ends(&target.0, &target.1) {
                    self.push(Op::Return { value: None }, offset);
                    return;
                }
                if let Some(mode) = mode {
                    let mode = ModeChange::starting(mode);
                    self.push(Op::Stage(Directive::Mode { mode, own: None }), offset);
                }
                let op = self.push(Op::Goto(PENDING), offset);
                self.jumps.push((op, target));
            }
            Directive::CallLabel(call) => self.call(call, offset),
            Directive::Call(call) => {
                self.beat(StopOp::Call(call.clone()), offset);
            }
            Directive::Wait { duration_ms, lock } => {
                self.beat(
                    StopOp::Wait {
                        duration_ms: *duration_ms,
                        locked: *lock,
                    },
                    offset,
                );
            }
            Directive::Video { key, skippable, .. } if directive.is_beat() => {
                let skippable = skippable.unwrap_or(true);
                self.beat(
                    StopOp::Video {
                        key: key.clone(),
                        skippable,
                    },
                    offset,
                );
            }
            Directive::Ending { id, title } => {
                self.push(
                    Op::Ending {
                        id: id.clone(),
                        title: title.clone(),
                    },
                    offset,
                );
            }
            Directive::Return { value } => {
                let value = value.clone();
                self.push(Op::Return { value }, offset);
            }
            staging => {
                if let Directive::Cg {
                    key,
                    description,
                    unlock,
                    ..
                } = staging
                    && *unlock != Some(false)
                {
                    for key in self.keys(AssetKind::Cg, key) {
                        if self.shown.insert(key.clone()) {
                            let path = self.project.asset(AssetKind::Cg, &key);
                            self.program.gallery.push(GalleryImage {
                                path: path.map(str::to_owned),
                                description: description.clone(),
                                key,
                            });
                        }
                    }
                }
                if let Directive::Bgm {
                    key,
                    next,
                    loop_start,
                    loop_end,
                    ..
                } = staging
                {
                    let ends = (*loop_start, *loop_end);
                    match next {
                        None => self.music(key, ends),
                        // The one that follows is the one that repeats.
                        Some(next) => {
                            self.music(key, (None, None));
                            self.music(next, ends);
                        }
                    }
                }
                self.push(Op::Stage(staging.clone()), offset);
            }
        }
    }

    /// Notes the pieces of music that `key` can mean, for the music room.
    fn music(&mut self, key: &str, (loop_start, loop_end): (Option<f64>, Option<f64>)) {
        for key in self.keys(AssetKind::Bgm, key) {
            if self.played.insert(key.clone()) {
                let path = self.project.asset(AssetKind::Bgm, &key);
                self.program.music.push(MusicPiece {
                    path: path.map(str::to_owned),
                    loop_start,
                    loop_end,
                    key,
                });
            }
        }
    }
}

/// Whether giving `var` the value of `expr` again and again changes it each
/// time, as `x = x + 1` does and `x = max(x, score)` does not.
fn accumulates(expr: &Expr, var: &str) -> bool {
    let reads = || {
        let mut reads = false;
        expr.visit_vars(&mut |name, _| reads |= name == var);
        reads
    };
    match &expr.kind {
        ExprKind::Literal(_) | ExprKind::Var(_) => false,
        ExprKind::Binary {
            op: BinaryOp::And | BinaryOp::Or,
            left,
            right,
        } => accumulates(left, var) || accumulates(right, var),
        ExprKind::Call { args, .. } => args.iter().any(|arg| accumulates(arg, var)),
        ExprKind::Unary { .. } | ExprKind::Binary { .. } | ExprKind::List(_) => reads(),
    }
}
