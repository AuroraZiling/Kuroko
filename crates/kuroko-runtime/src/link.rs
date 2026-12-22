//! The player's end of the line to a Studio that started it as a program.
//!
//! Each message is a line of JSON: [`RemoteCommand`](crate::RemoteCommand)s
//! come over the standard input, and [`RemoteEvent`](crate::RemoteEvent)s
//! leave over the standard output.

use nsh_core::{JsonValue, prelude::*};

/// The environment variable that says that a Studio listens.
pub const STUDIO_VARIABLE: &str = "KUROKO_STUDIO";

/// The line to the Studio this player was started by.
#[class]
pub struct KurokoLink {}

#[class]
impl KurokoLink {
    /// The line; `null` where no Studio started this player.
    pub fn open() -> Option<Instance<KurokoLink>> {
        let started = !cfg!(target_arch = "wasm32") && std::env::var_os(STUDIO_VARIABLE).is_some();
        started.then(|| Instance::new(KurokoLink {}))
    }

    /// Waits for the Studio's next command; `null` once it hung up.
    pub async fn next(this: Instance<Self>) -> JsonValue {
        drop(this);
        read().await
    }

    /// Tells the Studio something.
    pub fn report(&mut self, event: JsonValue) {
        use std::io::Write as _;
        let mut out = std::io::stdout().lock();
        // A Studio that is gone has no use for it.
        let _ = writeln!(out, "{event}").and_then(|()| out.flush());
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn read() -> JsonValue {
    let line = blocking(|| {
        loop {
            let mut line = String::new();
            match std::io::stdin().read_line(&mut line) {
                Ok(0) | Err(_) => return JsonValue::Null,
                Ok(_) => {}
            }
            match serde_json::from_str(&line) {
                Ok(command) => return command,
                Err(error) => log::warn!("the Studio sent a line that is no command: {error}"),
            }
        }
    });
    line.await.unwrap_or(JsonValue::Null)
}

#[cfg(target_arch = "wasm32")]
async fn read() -> JsonValue {
    JsonValue::Null
}
