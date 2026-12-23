use kuroko_project::{AssetKind, Dress, Sprite};

use crate::{RIN, load, source};

const SCENE: &str = "## start\n@ending done\n";

#[test]
fn keys_find_files_by_kind() {
    let source = source(SCENE)
        .with_asset("assets/bg/cg_kiss.png")
        .with_asset("assets/cg/both.png")
        .with_asset("assets/bg/both.png")
        .with_asset("assets/bg/night/roof.jpg")
        .with_asset("assets/audio/bgm/theme.v2.ogg")
        .with_asset("assets/audio/voice/rin/001.ogg");
    let project = load(&source).project;
    for (kind, key, expected) in [
        (AssetKind::Bg, "roof", Some("assets/bg/roof.webp")),
        (AssetKind::Bg, "roof.webp", Some("assets/bg/roof.webp")),
        (
            AssetKind::Bg,
            "assets/bg/roof.webp",
            Some("assets/bg/roof.webp"),
        ),
        (AssetKind::Bg, "Roof", None),
        (
            AssetKind::Bg,
            "night/roof",
            Some("assets/bg/night/roof.jpg"),
        ),
        (AssetKind::Cg, "cg_kiss", Some("assets/bg/cg_kiss.png")),
        (AssetKind::Cg, "both", Some("assets/cg/both.png")),
        (
            AssetKind::Bgm,
            "theme.v2",
            Some("assets/audio/bgm/theme.v2.ogg"),
        ),
        (AssetKind::Se, "theme.v2", None),
        (
            AssetKind::Voice,
            "rin/001",
            Some("assets/audio/voice/rin/001.ogg"),
        ),
    ] {
        assert_eq!(project.asset(kind, key), expected, "{kind:?} {key}");
    }
}

#[test]
fn a_mask_is_found_however_it_is_written() {
    let source = source(SCENE)
        .with_asset("assets/masks/clock.png")
        .with_asset("assets/masks/soft/blinds.webp");
    let project = load(&source).project;
    for (key, expected) in [
        ("clock", Some("assets/masks/clock.png")),
        ("clock.png", Some("assets/masks/clock.png")),
        ("masks/clock.png", Some("assets/masks/clock.png")),
        ("assets/masks/clock.png", Some("assets/masks/clock.png")),
        ("soft/blinds", Some("assets/masks/soft/blinds.webp")),
        ("masks/gone.png", None),
    ] {
        assert_eq!(project.asset(AssetKind::Mask, key), expected, "{key}");
    }
}

#[test]
fn sprites_resolve_to_what_can_be_drawn() {
    let card = format!(
        "{RIN}  crying:\n    placeholder: \"Tears\"\n  shy:\n    layers: [\"assets/chars/body.png\", \"assets/chars/blush.png\"]\n  lost:\n    layers: [\"assets/chars/gone.png\", \"assets/chars/body.png\"]\n"
    );
    let source = source(SCENE)
        .with("characters/rin.yaml", card)
        .with_asset("assets/chars/body.png");
    let project = load(&source).project;
    let sprite = |expression| project.sprite("rin", expression, Dress::default());
    let layers = |layers: &[&str]| {
        layers
            .iter()
            .map(|path| (*path).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sprite("normal").unwrap().layers,
        ["assets/chars/rin_normal.png"]
    );
    assert_eq!(
        sprite("crying").unwrap().description.as_deref(),
        Some("Tears")
    );
    assert_eq!(
        sprite("shy"),
        Some(Sprite {
            layers: layers(&["assets/chars/body.png"]),
            missing: layers(&["assets/chars/blush.png"]),
            description: None
        })
    );
    // Without the base layer nothing is drawn.
    assert_eq!(sprite("lost").unwrap().layers, Vec::<String>::new());
    assert_eq!(sprite("angry"), None);
}
