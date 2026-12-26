//! `cargo xtask check`: all that has to pass before work is done.
//!
//! What waits for the same Cargo lock is one lane, whose steps run one after
//! another; the lanes run side by side. What a step prints goes to a file of
//! its own in `target/check/`, and only the end of one that failed is shown.
//! No step stops another one, so that a single run finds everything.
//!
//! Tests that need a window, or package the player, are left for `--all`.

use std::{
    env, fs,
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context as _, bail};

use crate::dist;

/// The crates that also have to compile for browsers, without any system.
const CORE: &[&str] = &["kuroko-script", "kuroko-project", "kuroko-vm"];
const WASM: &str = "wasm32-unknown-unknown";

const PLAYER: &str = "kuroko-player-ui";
const STUDIO: &str = "kuroko-studio-ui";
const AUDIO: &str = "kuroko-web-audio";

/// The test files that check something only in a window, by package. They run
/// without one as well, and leave that out.
const IN_A_WINDOW: &[(&str, &[&str])] = &[
    (PLAYER, &["stage"]),
    (
        STUDIO,
        &[
            "board",
            "finder",
            "glance",
            "motion",
            "preview",
            "reference",
            "script",
            "stage",
        ],
    ),
];

/// The test files of Studio that play a game in a program of its own, for
/// which the player is packaged.
const WITH_A_PLAYER: &[&str] = &["playtest", "whole"];

/// How much of what a failed step printed is shown.
const SHOWN: usize = 40;

/// A program that has to end well.
struct Step {
    name: String,
    command: Command,
}

/// How a step ended.
struct Outcome {
    name: String,
    log: PathBuf,
    passed: bool,
}

/// Where the steps run, and what has become of them.
struct Run {
    root: PathBuf,
    nsh: PathBuf,
    logs: PathBuf,
    /// How many things a program of one lane does at once.
    jobs: String,
    outcomes: Mutex<Vec<Outcome>>,
}

pub(crate) fn run(all: bool) -> anyhow::Result<()> {
    let root = std::path::absolute(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let logs = root.join("target").join("check");
    fs::create_dir_all(&logs)?;
    let cores = thread::available_parallelism().map_or(2, usize::from);
    let run = Run {
        nsh: dist::nsh()?,
        logs,
        root,
        jobs: (cores / 2).max(2).to_string(),
        outcomes: Mutex::default(),
    };
    let start = Instant::now();

    let lanes = [
        run.rust(),
        run.package(STUDIO)?,
        [run.package(PLAYER)?, run.package(AUDIO)?]
            .into_iter()
            .flatten()
            .collect(),
    ];
    thread::scope(|scope| {
        for lane in lanes {
            scope.spawn(|| run.lane(lane));
        }
    });
    let waits = all && !run.failed().is_empty();
    if all && !waits {
        // One at a time: a window has the keyboard, and waits by the real clock.
        run.lane(run.slow()?);
    }

    let failed = run.failed();
    let ran = run.outcomes.lock().expect("no step panics").len();
    let took = took(start.elapsed());
    if failed.is_empty() {
        println!("All {ran} passed in {took}");
        if !all {
            println!("Not run: what needs a window or a packaged player (`--all`)");
        }
        return Ok(());
    }
    if waits {
        eprintln!("\nWhat needs a window or a packaged player waits until the rest passes");
    }
    bail!(
        "{} of {ran} failed in {took}: {}",
        failed.len(),
        failed.join(", ")
    )
}

impl Run {
    /// The checks of the Rust workspace.
    fn rust(&self) -> Vec<Step> {
        let mut steps = vec![
            self.cargo("fmt", &["fmt", "--all", "--", "--check"]),
            self.cargo("clippy", &["clippy", "--workspace", "--all-targets"]),
            self.cargo("cargo-test", &["test", "--workspace", "--no-fail-fast"]),
        ];
        if has_wasm() {
            let mut core = self.cargo("core-wasm32", &["check", "--target", WASM]);
            core.command
                .args(CORE.iter().map(|name| format!("--package={name}")));
            steps.push(core);
        } else {
            say(&format!(
                "skipped: core-wasm32 (`rustup target add {WASM}`)"
            ));
        }
        steps
    }

    /// The checks of an NSH package that need no window.
    fn package(&self, package: &str) -> anyhow::Result<Vec<Step>> {
        let mut test = self.nsh("test", package, &["test", "--jobs", &self.jobs]);
        let files = test_files(&self.root.join("packages").join(package))?;
        let files = files
            .iter()
            .filter(|name| package != STUDIO || !WITH_A_PLAYER.contains(&stem(name)));
        test.command.args(files.map(|name| format!("tests/{name}")));
        Ok(vec![self.nsh("check", package, &["check"]), test])
    }

    /// What takes minutes: exports with the `nsh` command, and the tests that
    /// need a window or a packaged player.
    fn slow(&self) -> anyhow::Result<Vec<Step>> {
        let exports = ["--test", "cli", "export::", "--", "--ignored"];
        let mut steps = vec![self.cargo(
            "exports",
            &[&["test", "--package", "kuroko-cli"], &exports[..]].concat(),
        )];
        let windows = IN_A_WINDOW
            .iter()
            .map(|(package, files)| ("window", *package, *files));
        for (what, package, files) in windows.chain([("own-window", STUDIO, WITH_A_PLAYER)]) {
            let arguments = ["test", "--headless", "--target", env::consts::OS];
            let mut step = self.nsh(what, package, &arguments);
            let folder = self.root.join("packages").join(package);
            // Tests keep pictures of their window there, and make no folder.
            fs::create_dir_all(folder.join(".nsh/shots"))?;
            for name in test_files(&folder)? {
                if files.contains(&stem(&name)) {
                    step.command.arg(format!("tests/{name}"));
                }
            }
            steps.push(step);
        }
        Ok(steps)
    }

    fn cargo(&self, name: &str, arguments: &[&str]) -> Step {
        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        self.step(name.to_owned(), Command::new(cargo), &self.root, arguments)
    }

    fn nsh(&self, what: &str, package: &str, arguments: &[&str]) -> Step {
        let folder = self.root.join("packages").join(package);
        let name = format!("{package}-{what}");
        self.step(name, Command::new(&self.nsh), &folder, arguments)
    }

    fn step(&self, name: String, mut command: Command, folder: &Path, arguments: &[&str]) -> Step {
        command
            .args(arguments)
            .current_dir(folder)
            // What they print goes to a file.
            .envs([("NO_COLOR", "1"), ("CARGO_TERM_COLOR", "never")]);
        // Three compilers with a job for every core each leave none for the tests.
        if env::var_os("CARGO_BUILD_JOBS").is_none() {
            command.env("CARGO_BUILD_JOBS", &self.jobs);
        }
        Step { name, command }
    }

    /// Runs steps one after another.
    fn lane(&self, steps: Vec<Step>) {
        for step in steps {
            let start = Instant::now();
            let log = self.logs.join(format!("{}.log", step.name));
            let ended = finish(step.command, &log);
            let took = took(start.elapsed());
            let said = fs::read(&log).unwrap_or_default();
            let said = String::from_utf8_lossy(&said);
            let passed = matches!(ended, Ok(true));
            let mut outcomes = self.outcomes.lock().expect("no step panics");
            match (&ended, warnings(&said)) {
                (Ok(true), 0) => say(&format!("passed  {took:>7}  {}", step.name)),
                (Ok(true), count) => say(&format!(
                    "passed  {took:>7}  {} ({count} warnings: {})",
                    step.name,
                    log.display()
                )),
                (Ok(false), _) => {
                    say(&format!("FAILED  {took:>7}  {}", step.name));
                    eprintln!("{}\n  All of it: {}", why(&said), log.display());
                }
                (Err(error), _) => say(&format!("FAILED  {}: {error:#}", step.name)),
            }
            outcomes.push(Outcome {
                name: step.name,
                log,
                passed,
            });
        }
    }

    fn failed(&self) -> Vec<String> {
        let outcomes = self.outcomes.lock().expect("no step panics");
        let failed = outcomes.iter().filter(|outcome| !outcome.passed);
        failed
            .map(|outcome| format!("{} ({})", outcome.name, outcome.log.display()))
            .collect()
    }
}

fn say(what: &str) {
    eprintln!("  {what}");
}

/// Runs a program to its end, with all it prints in the file `log`.
fn finish(mut command: Command, log: &Path) -> anyhow::Result<bool> {
    let name = command.get_program().to_string_lossy().into_owned();
    let out = File::create(log)?;
    let status = command
        .stdin(Stdio::null())
        .stderr(out.try_clone()?)
        .stdout(out)
        .status()
        .with_context(|| format!("cannot run `{name}`"))?;
    Ok(status.success())
}

/// How many warnings of the compiler are in what a step said, without the
/// lines that count them.
fn warnings(said: &str) -> usize {
    let warnings = said.lines().filter(|line| line.starts_with("warning: "));
    warnings
        .filter(|line| !line.contains(" generated "))
        .count()
}

/// What a failed step said about it: the first tests of Rust that failed, as
/// others ran after them, or else its last lines.
fn why(said: &str) -> String {
    let failures = said.lines().skip_while(|line| *line != "failures:");
    let failures: Vec<_> = failures.take(SHOWN).collect();
    match failures[..] {
        [] => end(said, SHOWN),
        _ => failures.join("\n"),
    }
}

/// The last `count` lines.
fn end(said: &str, count: usize) -> String {
    let lines: Vec<_> = said.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

fn took(time: Duration) -> String {
    match (time.as_secs() / 60, time.as_secs() % 60) {
        (0, seconds) => format!("{seconds}s"),
        (minutes, seconds) => format!("{minutes}m {seconds:02}s"),
    }
}

/// Whether the compiler has what it needs for browsers.
fn has_wasm() -> bool {
    let asked = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", WASM])
        .output();
    asked.is_ok_and(|asked| Path::new(String::from_utf8_lossy(&asked.stdout).trim()).is_dir())
}

/// The names of the test files of a package, in order.
fn test_files(package: &Path) -> anyhow::Result<Vec<String>> {
    let tests = package.join("tests");
    let entries = fs::read_dir(&tests).with_context(|| format!("no {}", tests.display()))?;
    let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    let mut names: Vec<_> = names
        .filter(|name| name.ends_with(".test.ts") || name.ends_with(".test.tsx"))
        .collect();
    names.sort();
    Ok(names)
}

/// The name of a test file, without `.test.tsx`.
fn stem(name: &str) -> &str {
    name.split_once(".test.").map_or(name, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test that begins to need a window has to be in the lists.
    #[test]
    fn the_lists_name_the_tests_that_need_a_window() {
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        for (package, files) in IN_A_WINDOW {
            let there = test_files(&packages.join(package)).expect("tests");
            let there: Vec<_> = there.iter().map(|name| stem(name)).collect();
            assert!(files.iter().all(|name| there.contains(name)), "{package}");
        }
        let studio = packages.join(STUDIO);
        let (_, in_a_window) = IN_A_WINDOW[1];
        for name in test_files(&studio).expect("tests") {
            let text = fs::read_to_string(studio.join("tests").join(&name)).expect("a test");
            let is = |list: &[&str]| list.contains(&stem(&name));
            assert_eq!(text.contains("ownWindow("), is(WITH_A_PLAYER), "{name}");
            assert_eq!(text.contains("windowed("), is(in_a_window), "{name}");
        }
    }

    #[test]
    fn what_a_step_said_is_cut_and_counted() {
        let said = "warning: unused\n  --> a.rs\nwarning: `a` (lib) generated 1 warning\nerror: no";
        assert_eq!(warnings(said), 1);
        assert_eq!(end(said, 1), "error: no");
        assert_eq!(end(said, 9), said);
        assert_eq!(why(said), said);
        let tests = "test a ... FAILED\n\nfailures:\n\n---- a stdout ----\ntest result: FAILED";
        assert!(why(tests).starts_with("failures:"));
        assert_eq!(took(Duration::from_secs(65)), "1m 05s");
        assert_eq!(stem("whole.test.tsx"), "whole");
    }
}
