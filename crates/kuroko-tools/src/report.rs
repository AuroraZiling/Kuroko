//! What is said about a game: whether it is sound, how its story branches,
//! and how it plays. The command prints these with `--json`, and agents get
//! them from the MCP server.

use std::{path::Path, sync::Arc};

use kuroko_project::{Project, StoryGraph, UnresolvedAsset};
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
    /// Plays `game`: by the options of `route`, with calls returning `returns`
    /// in turn and then their mocks, and `@random` giving `rolls` in turn and
    /// then the lowest it can; or every way there is.
    pub fn run(game: Game, route: Option<Vec<usize>>, returns: &[Value], rolls: &[i64]) -> Self {
        if !game.report.is_playable() {
            return Self::Unplayable {
                ok: false,
                diagnostics: game.errors(),
            };
        }
        Self::play(game.loaded.project, route, returns, rolls)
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
