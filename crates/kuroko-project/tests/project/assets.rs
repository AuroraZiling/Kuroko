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
            ..Sprite::default()
        })
    );
    // Without the base layer nothing is drawn.
    assert_eq!(sprite("lost").unwrap().layers, Vec::<String>::new());
    assert_eq!(sprite("angry"), None);
}

#[test]
fn a_look_is_stacked_from_the_layers_of_the_card() {
    let card = "id: rin\nname: Rin\noutfits: [casual, uniform]\nlayers:\n  \
                - assets/chars/body.png\n  \
                - image: assets/chars/{outfit}.png\n    offset: [12, 40]\n  \
                - image: assets/chars/face/{expression}.png\n    offset: [30, 8]\n  \
                - image: assets/chars/tie.png\n    when:\n      outfit: uniform\n      \
                expression: [smile, sad]\n\
                expressions:\n  normal:\n  smile:\n";
    let mut source = source(SCENE).with("characters/rin.yaml", card);
    for file in [
        "body",
        "casual",
        "uniform",
        "face/normal",
        "face/smile",
        "tie",
    ] {
        source = source.with_asset(format!("assets/chars/{file}.png"));
    }
    let project = load(&source).project;
    let look = |expression, outfit| {
        let dress = Dress {
            outfit: Some(outfit),
            pose: None,
        };
        let sprite = project.sprite("rin", expression, dress).unwrap();
        assert_eq!(sprite.missing, Vec::<String>::new());
        let named = |file: &String| {
            let name = file.trim_start_matches("assets/chars/");
            name.trim_end_matches(".png").to_owned()
        };
        let layers = sprite.layers.iter().map(named).collect::<Vec<_>>();
        (layers.join(" "), sprite.offsets)
    };
    let (body, clothes, face) = (None, Some((12, 40)), Some((30, 8)));
    assert_eq!(
        look("normal", "casual"),
        (
            "body casual face/normal".to_owned(),
            vec![body, clothes, face]
        )
    );
    assert_eq!(
        look("smile", "uniform"),
        (
            "body uniform face/smile tie".to_owned(),
            vec![body, clothes, face, None]
        )
    );
    assert_eq!(look("smile", "casual").0, "body casual face/smile");
}

#[test]
fn frames_a_mouth_and_a_blink_are_pictures_too() {
    let card = format!(
        "{RIN}  wave:\n    frames: [\"assets/chars/wave_1.png\", \"assets/chars/wave_2.png\"]\n    \
         rate: 8\n  gone:\n    frames: [\"assets/chars/gone.png\"]\n\
         mouth: [\"assets/chars/{{expression}}_half.png\", \"assets/chars/{{expression}}_open.png\"]\n\
         blink: [\"assets/chars/closed.png\"]\n"
    );
    let source = source("## start\n@prop flame\n@ending done\n")
        .with("characters/rin.yaml", card)
        .with(
            "assets/props/flame.yaml",
            "frames: [flame/1.png, flame/2.png]\nonce: true\n",
        )
        .with_asset("assets/props/flame/1.png")
        .with_asset("assets/props/flame/2.png")
        .with_asset("assets/chars/wave_1.png")
        .with_asset("assets/chars/wave_2.png")
        .with_asset("assets/chars/normal_open.png");
    let loaded = load(&source);
    let sprite = |expression| loaded.project.sprite("rin", expression, Dress::default());
    let wave = sprite("wave").unwrap();
    assert_eq!(wave.layers, ["assets/chars/wave_1.png"]);
    let frames = wave.frames.unwrap();
    assert_eq!(
        (frames.files.len(), frames.rate, frames.once),
        (2, 8.0, false)
    );
    assert_eq!(sprite("gone").unwrap().frames, None);
    let normal = sprite("normal").unwrap();
    assert_eq!(normal.mouth, ["assets/chars/normal_open.png"]);
    assert_eq!(normal.blink, Vec::<String>::new());

    let project = &loaded.project;
    let flame = project.asset(AssetKind::Prop, "flame");
    assert_eq!(flame, Some("assets/props/flame/1.png"));
    assert!(project.prop_frames("flame").unwrap().once);

    let report = kuroko_project::check(&loaded);
    let missing = report.unresolved.iter().map(|asset| asset.key.as_str());
    // Of a mouth that differs by the expression some pictures are enough.
    assert_eq!(
        missing.collect::<Vec<_>>(),
        ["rin/blink", "rin/gone", "rin/mouth"]
    );
    assert!(report.files.contains_key("assets/props/flame/2.png"));
    assert!(report.files.contains_key("assets/props/flame.yaml"));
}
