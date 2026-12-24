//! Why the VM refuses.

use std::fmt;

use kuroko_script::ValueType;
use serde::Serialize;
use thiserror::Error;

/// A place in a script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    /// Project-relative path of the scene.
    pub file: String,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub col: u32,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.col)
    }
}

/// Why the VM refuses a command. The VM is as it was before the command.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum VmError {
    /// The manifest's entry does not exist.
    #[error("the story has no entry `{0}`")]
    NoEntry(String),
    /// The command does not fit the current beat.
    #[error("cannot {command} here: the story is {state}")]
    WrongState {
        /// The command.
        command: &'static str,
        /// What the story is doing.
        state: &'static str,
    },
    /// The option does not exist or cannot be chosen now.
    #[error("option {0} cannot be chosen")]
    InvalidChoice(usize),
    /// The result belongs to a call that is no longer waiting.
    #[error("call {0} is not waiting for a result")]
    StaleCall(u32),
    /// The call's result is not what its contract says.
    #[error("`{target}` must return {expected}, not `{found}`")]
    InvalidReturn {
        /// The call's target.
        target: String,
        /// The declared type.
        expected: ValueType,
        /// The JSON it returned.
        found: String,
    },
    /// The script loops without ever stopping for the player (`KRK-E005`).
    #[error("{0}: the story loops here without stopping for the player")]
    InfiniteLoop(Location),
    /// Labels call labels that call labels, without coming back (`KRK-E005`).
    #[error("{0}: too many calls are waiting to be gone back to")]
    TooDeep(Location),
    /// The game has no such variable.
    #[error("the game has no variable `{0}`")]
    UnknownVariable(String),
    /// The variable is of another type.
    #[error("`{name}` is {expected}, not `{found}`")]
    WrongValue {
        /// The variable, as scripts write it.
        name: String,
        /// Its declared type.
        expected: ValueType,
        /// What it was to be.
        found: String,
    },
    /// There is no earlier beat to go back to.
    #[error("there is no earlier beat to go back to")]
    NothingToRollBack,
    /// No choice comes before, or none that the history still has.
    #[error("there is no earlier choice to go back to")]
    NoEarlierChoice,
    /// The save is of another game or a newer format.
    #[error("the save cannot be loaded: {0}")]
    IncompatibleSave(String),
    /// The anchor's label no longer exists.
    #[error("the story no longer has `{0}`")]
    UnknownAnchor(String),
}
