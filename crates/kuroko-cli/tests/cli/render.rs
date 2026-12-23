//! Pictures of the stage. They need something that draws: a graphics card, or
//! the system's software renderer.

use std::{fs, path::Path};

use serde_json::Value;

use crate::{Run, kuroko, starter};

fn render(dir: &Path, beat: &[&str], out: &str) -> Run {
    let mut arguments = vec!["render", "game", "--scene", "ch01_post_office", "--json"];
    arguments.extend(["--out", out, "--width", "640"]);
    arguments.extend(beat);
    kuroko(dir, &arguments)
}

/// The size a PNG file says it has.
fn size(file: &Path) -> (u32, u32) {
    let bytes = fs::read(file).expect("a picture");
    assert_eq!(bytes[..8], *b"\x89PNG\r\n\x1a\n");
    let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
    (number(16), number(20))
}

#[test]
fn a_beat_is_pictured_by_any_of_its_names() {
    let dir = starter();
    let run = render(dir.path(), &[], "shots/start.png");
    assert_eq!(run.code, 0, "{}", run.stdout);
    let first = run.json();
    assert_eq!(size(&dir.path().join("shots/start.png")), (640, 360));
    assert_eq!(first["out"], "shots/start.png");
    assert_eq!(
        (&first["ok"], &first["exact"]),
        (&Value::from(true), &Value::from(true))
    );
    assert_eq!(
        (&first["width"], &first["height"]),
        (&640.into(), &360.into())
    );

    // The same beat by its label and by its line.
    let label = first["label"].as_str().expect("a label").to_owned();
    let line = first["line"].to_string();
    for name in [&label, &line] {
        let run = render(dir.path(), &["--beat", name], "again.png");
        let mut again = run.json();
        again["out"] = first["out"].clone();
        assert_eq!(again, first);
    }
    let bytes = |file: &str| fs::read(dir.path().join(file)).expect("a picture");
    assert_eq!(bytes("shots/start.png"), bytes("again.png"));

    // A frozen id names it too, and another beat is another picture.
    assert_eq!(kuroko(dir.path(), &["freeze-ids", "game"]).code, 0);
    let run = render(dir.path(), &["--beat", "ch01_post_office_004"], "later.png");
    let later = run.json();
    assert_eq!(later["beat"], "ch01_post_office_004", "{later:#}");
    assert_ne!(bytes("later.png"), bytes("again.png"));
}

#[test]
fn a_place_that_does_not_exist_is_an_error_of_use() {
    let dir = starter();
    for (beat, words) in [("nobody", "no beat `nobody`"), ("99999", "lines")] {
        let run = render(dir.path(), &["--beat", beat], "none.png");
        assert_eq!(run.code, 2);
        let error = run.json()["error"].to_string();
        assert!(error.contains(words), "{error}");
    }
    let run = render(dir.path(), &[], "none.jpg");
    assert_eq!(run.code, 2);
    assert!(run.json()["error"].to_string().contains("PNG"));
    assert!(!dir.path().join("none.png").exists());
}
