//! What Kuroko Studio says to a player it runs, and what it hears back.
//!
//! A player in a view of another app hears them over NSH's `HostChannel`:
//! [`RemoteCommand`]s are the event [`COMMAND_EVENT`], and [`RemoteEvent`]s are
//! posted as [`REPORT_EVENT`]. A player that is a program of its own has a
//! [`KurokoLink`](crate::KurokoLink).

use kuroko_project::{BeatAnchor, ProjectBundle};
use kuroko_script::Value;
use serde::{Deserialize, Serialize};

/// The host event that carries a [`RemoteCommand`].
pub const COMMAND_EVENT: &str = "kuroko.command";
/// The host function a [`RemoteEvent`] is posted to.
pub const REPORT_EVENT: &str = "kuroko.report";

/// What Studio may ask for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RemoteCommand {
    /// Starts a new game.
    Start,
    /// Goes on from a line, a pause or a video.
    Advance,
    /// Chooses an option by its position in the script.
    Choose {
        /// The position, from 0, hidden options included.
        index: usize,
    },
    /// Goes back.
    Rollback {
        /// How many beats.
        steps: usize,
    },
    /// Goes to a beat, playing up to it where the story leads there.
    Jump {
        /// The beat.
        anchor: BeatAnchor,
    },
    /// Takes the edited project and stays at the current beat.
    Reload {
        /// The project.
        bundle: ProjectBundle,
    },
    /// Gives a variable another value at the current beat.
    Set {
        /// The variable, as scripts write it.
        name: String,
        /// Its value.
        value: Value,
    },
}

/// What a player reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum RemoteEvent {
    /// A beat is shown.
    Beat {
        /// Which; `None` before the story and after its end.
        anchor: Option<BeatAnchor>,
        /// Whether the player got there the way the story goes. After a jump
        /// it may have been forced, with variables at their defaults, and
        /// after an edit the story may no longer lead there.
        exact: bool,
        /// Whether it is known that conditions alone are in the way there: a
        /// player would get there if they held, and never makes them hold.
        #[serde(default)]
        barred: bool,
        /// Whether a variable was set on the way there with
        /// [`Set`](RemoteCommand::Set).
        #[serde(default)]
        by_hand: bool,
    },
}
