//! A character out of a file with layers.

use std::{fs, path::Path};

use crate::{kuroko, starter};

/// A drawing of a character with folders for the clothes and the faces.
const DRAWING: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/kuroko-studio-ui/tests/pictures/Mio.psd"
);

#[test]
fn a_drawing_becomes_a_character() {
    let dir = starter();
    fs::copy(DRAWING, dir.path().join("Mio.psd")).expect("copied");
    let read = |arguments: &[&str]| {
        let mut all = vec!["psd", "Mio.psd", "game", "--json"];
        all.extend(arguments);
        kuroko(dir.path(), &all)
    };
    let run = read(&[]);
    assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
    let drawn = run.json();
    assert_eq!(
        (&drawn["character"], &drawn["new"]),
        (&"mio".into(), &true.into())
    );
    let files = drawn["files"].as_array().expect("files");
    assert!(files.len() > 3, "{drawn}");
    for file in files {
        let file = Path::new("game").join(file.as_str().expect("a path"));
        assert!(dir.path().join(file).exists(), "{drawn}");
    }

    // Read again it is the same character, and for one that is there it is theirs.
    let again = read(&[]).json();
    assert_eq!(
        (&again["character"], &again["new"]),
        (&"mio".into(), &false.into())
    );
    let rin = read(&["--character", "rin"]).json();
    assert_eq!(
        (&rin["character"], &rin["new"]),
        (&"rin".into(), &false.into())
    );
    assert_eq!(kuroko(dir.path(), &["check", "game"]).code, 0);

    let refused = kuroko(dir.path(), &["psd", "game/kuroko.json", "game"]);
    assert_ne!(refused.code, 0);
    assert!(refused.stderr.contains("kuroko.json"), "{}", refused.stderr);
}
