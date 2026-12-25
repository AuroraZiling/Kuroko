//! The game in a program of its own, so that nothing it does can harm the
//! Studio, with a line to follow it and to send it edits.

use std::{
    collections::VecDeque,
    io::{BufRead as _, BufReader, Write as _},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use kuroko_runtime::{GAME_VARIABLE, RemoteCommand, RemoteEvent, STUDIO_VARIABLE};
use serde::Serialize;

/// How long a game has to close by itself: it may be keeping a save.
const GRACE: Duration = Duration::from_millis(2500);
/// How many lines of what a game logged are kept.
const LOG_LINES: usize = 40;

/// What a running game says.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Said {
    /// Where the story is.
    Event(RemoteEvent),
    /// How it ended.
    Ended(Ended),
}

/// How a game ended.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ended {
    /// Always `ended`.
    pub event: &'static str,
    /// Whether it closed as it should.
    pub ok: bool,
    /// Its exit code, if it had one.
    pub code: Option<i32>,
    /// The last lines it logged, when it did not.
    pub log: Vec<String>,
}

/// A running game.
pub struct Playtest {
    child: Arc<Mutex<Child>>,
    /// Closing it asks the game to close.
    commands: Option<ChildStdin>,
}

impl Playtest {
    /// Starts `program` with the game in `folder`. What it says goes to `say`,
    /// on another thread, its end last.
    pub fn start(
        program: &Path,
        folder: &Path,
        say: impl Fn(Said) + Send + 'static,
    ) -> std::io::Result<Self> {
        let mut command = Command::new(program);
        command.env(GAME_VARIABLE, folder);
        Self::spawn(command, say)
    }

    fn spawn(mut command: Command, say: impl Fn(Said) + Send + 'static) -> std::io::Result<Self> {
        let mut child = command
            .env(STUDIO_VARIABLE, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let commands = child.stdin.take();
        let (out, errors) = (child.stdout.take(), child.stderr.take());
        let child = Arc::new(Mutex::new(child));
        let log = Arc::new(Mutex::new(VecDeque::new()));
        let kept = Arc::clone(&log);
        let logging = thread::spawn(move || {
            for line in lines(errors) {
                let mut log = lock(&kept);
                if log.len() == LOG_LINES {
                    log.pop_front();
                }
                log.push_back(line);
            }
        });
        let running = Arc::clone(&child);
        thread::spawn(move || {
            for line in lines(out) {
                // Other lines are the game's own logs.
                if let Ok(event) = serde_json::from_str(&line) {
                    say(Said::Event(event));
                }
            }
            let status = loop {
                match lock(&running).try_wait() {
                    Ok(None) => {}
                    Ok(Some(status)) => break Some(status),
                    Err(_) => break None,
                }
                thread::sleep(Duration::from_millis(20));
            };
            let _ = logging.join();
            let ok = status.is_some_and(|status| status.success());
            let log = match ok {
                true => Vec::new(),
                false => lock(&log).drain(..).collect(),
            };
            say(Said::Ended(Ended {
                event: "ended",
                ok,
                code: status.and_then(|status| status.code()),
                log,
            }));
        });
        Ok(Self { child, commands })
    }

    /// Asks the game for something. Whether it still listens.
    pub fn send(&mut self, command: &RemoteCommand) -> bool {
        let Some(commands) = &mut self.commands else {
            return false;
        };
        let Ok(line) = serde_json::to_string(command) else {
            return false;
        };
        let sent = writeln!(commands, "{line}").and_then(|()| commands.flush());
        sent.is_ok()
    }

    /// Asks the game to close, and makes it close when it does not.
    pub fn stop(&mut self) {
        if self.commands.take().is_none() {
            return;
        }
        let child = Arc::clone(&self.child);
        thread::spawn(move || {
            let asked = Instant::now();
            while asked.elapsed() < GRACE {
                if !matches!(lock(&child).try_wait(), Ok(None)) {
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
            let _ = lock(&child).kill();
        });
    }
}

impl Drop for Playtest {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lines(out: Option<impl std::io::Read>) -> impl Iterator<Item = String> {
    let lines = out
        .into_iter()
        .flat_map(|out| BufReader::new(out).split(b'\n'));
    lines
        .map_while(Result::ok)
        .map(|line| String::from_utf8_lossy(&line).trim_end().to_owned())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const WAIT: Duration = Duration::from_secs(10);

    /// This test program again, as the game: see `a_game`.
    fn game(does: &str) -> (Playtest, mpsc::Receiver<Said>) {
        let program = std::env::current_exe().expect("this program");
        let mut command = Command::new(program);
        command
            .args(["--exact", "playtest::tests::a_game", "--nocapture"])
            .env("KUROKO_TEST_GAME", does);
        let (say, said) = mpsc::channel();
        let playtest = Playtest::spawn(command, move |what| {
            let _ = say.send(what);
        });
        (playtest.expect("started"), said)
    }

    #[test]
    fn a_game() {
        let Ok(does) = std::env::var("KUROKO_TEST_GAME") else {
            return;
        };
        println!("\nnot json");
        println!(r#"{{"event":"beat","anchor":null,"exact":true}}"#);
        if does == "crash" {
            eprintln!("everything is lost");
            std::process::exit(3);
        }
        for line in std::io::stdin().lines().map_while(Result::ok) {
            assert_eq!(line, r#"{"op":"advance"}"#);
            println!(r#"{{"event":"beat","anchor":null,"exact":false}}"#);
        }
        std::process::exit(0);
    }

    #[test]
    fn a_game_is_followed_until_it_is_closed() {
        let (mut playtest, said) = game("listen");
        let beat = |exact| {
            Said::Event(RemoteEvent::Beat {
                anchor: None,
                exact,
                barred: false,
                by_hand: false,
            })
        };
        assert_eq!(said.recv_timeout(WAIT).expect("a beat"), beat(true));
        assert!(playtest.send(&RemoteCommand::Advance));
        assert_eq!(said.recv_timeout(WAIT).expect("a beat"), beat(false));
        playtest.stop();
        assert!(!playtest.send(&RemoteCommand::Advance));
        let end = said.recv_timeout(WAIT).expect("its end");
        assert!(
            matches!(
                end,
                Said::Ended(Ended {
                    ok: true,
                    code: Some(0),
                    ..
                })
            ),
            "{end:?}"
        );
    }

    #[test]
    fn a_crash_says_why() {
        let (_playtest, said) = game("crash");
        let end = said.iter().last().expect("its end");
        let Said::Ended(end) = end else {
            panic!("{end:?}");
        };
        assert_eq!((end.ok, end.code), (false, Some(3)));
        assert!(end.log.contains(&"everything is lost".to_owned()));
    }
}
