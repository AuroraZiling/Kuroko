//! The player as TSX drives it, without NSH.

mod comfort;
mod languages;
#[cfg(not(target_arch = "wasm32"))]
mod large;
#[cfg(not(target_arch = "wasm32"))]
mod packs;
mod player;
#[cfg(not(target_arch = "wasm32"))]
mod releases;
mod remote;
mod revisits;
mod stories;

use kuroko_project::{MemorySource, ProjectBundle};
use kuroko_runtime::{Game, Player};

const MANIFEST: &str = r#"{
  "schema_version": 1,
  "id": "com.example.tea",
  "title": "Tea",
  "version": "1.2.0",
  "entry_scene": "ch01",
  "variables": { "sugar": { "type": "int", "default": 0 } },
  "persistent_variables": { "cups": { "type": "int", "default": 0 } }
}"#;

const SCENE: &str = "\
---
id: ch01
title: The Tea Shop
---

## start
@bg shop \"A tea shop at dusk\"
@bgm calm
Rain on the window.

**Ren** (normal, voice=ren_001): Sugar?

@choice
- One -> @set sugar += 1; @jump #sweet
- None -> @jump #bitter

## sweet
@cg smile \"Ren smiles\"
@set persistent.cups += 1
**Ren**: Good.
@ending sweet \"Sweet Tea\"

## bitter
@call ui:Stir(times=3) -> sugar
**Ren**: As you like.
@ending bitter \"Bitter Tea\"
";

const EXTENSIONS: &str = r#"{ "calls": { "ui:Stir": {
  "kind": "ui",
  "module": "Stir.tsx",
  "args_schema": { "times": { "type": "int" } },
  "returns_schema": { "type": "int" },
  "mock_return": 2
} } }"#;

fn source() -> MemorySource {
    MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("scenes/ch01.scene.md", SCENE)
        .with(
            "characters/ren.yaml",
            "id: ren\nname: Ren\nvoice_gain: 1.5\n",
        )
        .with("ui/extensions.json", EXTENSIONS)
        .with_asset("ui/Stir.tsx")
        .with_asset("assets/audio/bgm/calm.ogg")
        .with_asset("assets/audio/bgm/title.ogg")
        .with_asset("assets/audio/voice/ren_001.ogg")
        .with_asset("assets/bg/title.jpg")
}

fn bundle() -> ProjectBundle {
    ProjectBundle::new(&source()).unwrap()
}

/// A player as the web has it: from the text of a bundle.
fn player() -> Player {
    let bundle = serde_json::to_string(&bundle()).unwrap();
    Player::new(Game::from_bundle(&bundle).unwrap())
}

#[test]
fn the_test_game_is_sound() {
    let loaded = kuroko_project::Project::load(&source()).unwrap();
    let report = kuroko_project::check(&loaded);
    let errors: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|diagnostic| !diagnostic.code.as_str().starts_with("KRK-W"))
        .map(ToString::to_string)
        .collect();
    assert_eq!(errors, [""; 0]);
}
