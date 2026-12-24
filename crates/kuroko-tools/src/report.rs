//! What is said about a game: whether it is sound, how its story branches,
//! and how it plays. The command prints these with `--json`, and agents get
//! them from the MCP server.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use anyhow::Context as _;
use kuroko_project::{Project, StoryGraph, UnresolvedAsset};
use kuroko_script::ValueType;
use kuroko_vm::{PlaytestRunner, RouteReport, Story, SweepReport};
use serde::Serialize;
use serde_json::Value;

use crate::{
    Finding, Game,
    ui::{UiCheck, UiProject},
};

/// Everything wrong with a game.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    /// Whether nothing keeps the game from being played.
    pub ok: bool,
    /// How many of the diagnostics are errors.
    pub errors: usize,
    /// How many of them are warnings.
    pub warnings: usize,
    /// What is wrong, and where.
    pub diagnostics: Vec<Finding>,
    /// The assets still to be made, each with what the script says of it.
    pub unresolved_assets: Vec<UnresolvedAsset>,
    /// Whether the game's own screens were checked too.
    pub ui: UiCheck,
}

impl Check {
    /// Checks the game in `dir`, its own screens included.
    pub fn run(dir: &Path) -> anyhow::Result<Self> {
        let game = Game::open(dir)?;
        let mut diagnostics = game.findings();
        let ui = match UiProject::prepare(&game, dir)? {
            Some(ui) => {
                let (found, check) = ui.check()?;
                diagnostics.extend(found);
                check
            }
            None => UiCheck::None,
        };
        let errors = diagnostics.iter().filter(|found| found.is_error()).count();
        Ok(Self {
            ok: errors == 0,
            errors,
            warnings: diagnostics.len() - errors,
            diagnostics,
            unresolved_assets: game.report.unresolved,
            ui,
        })
    }
}

/// The story's labels and the ways between them.
#[derive(Debug, Clone, Serialize)]
pub struct Graph {
    /// Whether every way leads somewhere.
    pub ok: bool,
    /// The labels and ways.
    #[serde(flatten)]
    pub graph: StoryGraph,
}

impl Graph {
    /// The graph of `game`.
    pub fn of(game: &Game) -> Self {
        let graph = game.report.graph.clone();
        Self {
            ok: !graph.edges.iter().any(|edge| edge.dangling),
            graph,
        }
    }
}

/// How to play a game without a window.
#[derive(Debug, Clone, Default)]
pub struct Playthrough {
    /// The options to choose, one per menu; every way is tried without it.
    pub route: Option<Vec<usize>>,
    /// What the calls on the route return, in turn, before their mocks.
    pub returns: Vec<Value>,
    /// What `@random` gives on the route, in turn, before the lowest it can.
    pub rolls: Vec<i64>,
    /// What variables start as, by their names in scripts, instead of what the
    /// manifest says.
    pub set: BTreeMap<String, Value>,
}

/// Lets the variable `path` of `project` start as `value`. Where that is a
/// string and the variable is something else, the string is read as JSON, as it
/// comes from a command line.
fn start_with(project: &mut Project, path: &str, value: Value) -> anyhow::Result<()> {
    let manifest = &mut project.manifest;
    let declared = match path.strip_prefix("persistent.") {
        Some(name) => manifest.persistent_variables.get_mut(name),
        None => manifest.variables.get_mut(path),
    };
    let declared = declared.with_context(|| format!("the game has no variable `{path}`"))?;
    let expected = declared.value_type;
    let read = match &value {
        Value::String(text) if expected != ValueType::String => serde_json::from_str(text).ok(),
        _ => Some(value.clone()),
    };
    let read = read.and_then(|value| serde_json::from_value::<kuroko_script::Value>(value).ok());
    let read = read.and_then(|value| value.coerce(expected));
    declared.default = read.with_context(|| format!("`{path}` is {expected}, not `{value}`"))?;
    Ok(())
}

/// How a game plays without a window.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Playtest {
    /// It cannot be played as it is.
    Unplayable {
        /// `false`.
        ok: bool,
        /// The errors that keep it from being played.
        diagnostics: Vec<Finding>,
    },
    /// One way through it.
    Route(Route),
    /// Every way through it.
    Sweep(Sweep),
}

/// One way through a game.
#[derive(Debug, Clone, Serialize)]
pub struct Route {
    /// Whether it leads to an end and nothing went wrong.
    pub ok: bool,
    /// The options chosen.
    pub route: Vec<usize>,
    /// What was shown.
    #[serde(flatten)]
    pub report: RouteReport,
}

/// Every way through a game.
#[derive(Debug, Clone, Serialize)]
pub struct Sweep {
    /// Whether every ending is reached, every replay comes to its end and
    /// nothing goes wrong.
    pub ok: bool,
    /// How many endings some way leads to.
    pub endings_reached: usize,
    /// How many there are.
    pub endings_total: usize,
    /// What was found.
    #[serde(flatten)]
    pub report: SweepReport,
}

impl Playtest {
    /// Plays `game` in one way or in every way there is. Fails when `how` sets
    /// a variable that the game does not have, or to what it cannot be.
    pub fn run(game: Game, how: Playthrough) -> anyhow::Result<Self> {
        let mut project = game.loaded.project.clone();
        for (path, value) in how.set {
            start_with(&mut project, &path, value)?;
        }
        if !game.report.is_playable() {
            return Ok(Self::Unplayable {
                ok: false,
                diagnostics: game.errors(),
            });
        }
        Ok(Self::play(project, how.route, &how.returns, &how.rolls))
    }

    fn play(project: Project, route: Option<Vec<usize>>, returns: &[Value], rolls: &[i64]) -> Self {
        let runner = PlaytestRunner::new(Arc::new(Story::new(project)));
        if let Some(route) = route {
            let report = runner.route(&route, returns, rolls);
            return Self::Route(Route {
                ok: report.finished && report.diagnostics.is_empty(),
                route,
                report,
            });
        }
        let report = runner.sweep();
        let reached = report.endings.iter().filter(|ending| ending.reached);
        Self::Sweep(Sweep {
            ok: report.passed(),
            endings_reached: reached.count(),
            endings_total: report.endings.len(),
            report,
        })
    }

    /// Whether nothing went wrong.
    pub fn ok(&self) -> bool {
        match self {
            Self::Unplayable { ok, .. } => *ok,
            Self::Route(route) => route.ok,
            Self::Sweep(sweep) => sweep.ok,
        }
    }
}
