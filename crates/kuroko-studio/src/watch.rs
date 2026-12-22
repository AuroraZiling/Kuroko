//! Hearing that other programs changed the game's files.

use std::{
    path::Path,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// How long the files have to be quiet: programs write in several steps.
const QUIET: Duration = Duration::from_millis(120);
/// The longest wait while they are not.
const PATIENCE: Duration = Duration::from_millis(1200);

/// Watches a folder for as long as it is kept.
pub struct Watch {
    _watcher: RecommendedWatcher,
}

impl Watch {
    /// Calls `changed` on another thread after files in `root` changed.
    pub fn new(root: &Path, changed: impl Fn() + Send + 'static) -> notify::Result<Self> {
        let (sender, events) = mpsc::channel();
        let folder = root.to_owned();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                // An error means that something was missed.
                let matters = event.map_or(true, |event| {
                    !matches!(event.kind, EventKind::Access(_))
                        && (event.paths.is_empty()
                            || event.paths.iter().any(|path| is_ours(&folder, path)))
                });
                if matters {
                    // The thread below ends only after this closure is gone.
                    let _ = sender.send(());
                }
            })?;
        watcher.watch(root, RecursiveMode::Recursive)?;
        thread::Builder::new()
            .name("kuroko-watch".to_owned())
            .spawn(move || {
                while events.recv().is_ok() {
                    let first = Instant::now();
                    while first.elapsed() < PATIENCE {
                        match events.recv_timeout(QUIET) {
                            Ok(()) => {}
                            Err(RecvTimeoutError::Timeout) => break,
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    changed();
                }
            })
            .map_err(notify::Error::io)?;
        Ok(Self { _watcher: watcher })
    }
}

/// Whether the game's own files are there: not in a hidden or generated folder.
fn is_ours(root: &Path, path: &Path) -> bool {
    let Ok(path) = path.strip_prefix(root) else {
        return true;
    };
    let mut parts = path.iter().map(|part| part.to_string_lossy());
    let first = parts.next().unwrap_or_default();
    !["node_modules", "target", "dist", "out"].contains(&&*first)
        && !first.starts_with('.')
        && !parts.any(|part| part.starts_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::Folder;

    #[test]
    fn a_burst_of_changes_is_heard_once() {
        let folder = Folder::new("watch");
        folder.write("scenes/a.scene.md", "one");
        folder.write(".cache/x", "one");
        let (sender, heard) = mpsc::channel();
        let watch = Watch::new(&folder.0, move || {
            let _ = sender.send(());
        });
        let watch = watch.expect("watching");
        folder.write(".cache/x", "two");
        assert!(heard.recv_timeout(Duration::from_millis(500)).is_err());
        folder.write("scenes/a.scene.md", "two");
        folder.write("scenes/b.scene.md", "two");
        heard
            .recv_timeout(Duration::from_secs(5))
            .expect("a change");
        assert!(heard.recv_timeout(Duration::from_millis(500)).is_err());
        drop(watch);
        assert!(
            heard.recv_timeout(Duration::from_secs(5)).is_err(),
            "it ended"
        );
    }
}
