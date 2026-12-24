//! What is in the model of a character.

use std::fs;

use crate::{kuroko, starter};

#[test]
fn a_model_is_taken_in_and_told_about() {
    let dir = starter();
    let none = kuroko(dir.path(), &["model", "rin", "game"]);
    assert_ne!(none.code, 0);
    assert!(
        none.stderr.contains("`rin` has no model"),
        "{}",
        none.stderr
    );

    fs::write(dir.path().join("doll.inp"), kuroko_model::sample::doll()).expect("written");
    let taken = ["model", "rin", "game", "--from", "doll.inp"];
    let taken = kuroko(dir.path(), &taken);
    assert_eq!(taken.code, 0, "{}{}", taken.stdout, taken.stderr);
    let card = fs::read_to_string(dir.path().join("game/characters/rin.yaml")).expect("a card");
    assert!(card.contains("assets/models/rin.inp"), "{card}");

    let model = kuroko(dir.path(), &["model", "rin", "game", "--json"]).json();
    assert_eq!(model["kind"], "Inochi2D", "{model}");
    let motions = model["has"]["motions"].as_array().expect("motions");
    assert!(!motions.is_empty(), "{model}");
    assert!(
        !model["has"]["mouth"]
            .as_array()
            .expect("a mouth")
            .is_empty()
    );

    // Two of what the model has to do are still to be said.
    let check = kuroko(dir.path(), &["check", "game", "--json"]);
    assert_eq!(check.code, 0, "{}", check.stdout);
}
