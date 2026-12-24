//! What moves and changes on one character, and what a game brings itself.

use std::fs;

use image::{Delay, Frame, codecs::png::PngEncoder};
use kuroko_stage_gpu::{StageExtras, StageView};
use nsh_gpu::GpuRenderer;
use serde_json::{Value, json};

use crate::{BLUE, CLEAR, GRAY, GREEN, RED, Set, assert_color, at, halfway, someone, state};

/// A stage with a gray background, and `rin` as `changes` say.
fn with(set: &mut Set, layers: &[&str], changes: Value, cues: Value) {
    set.plain("bg.png", GRAY);
    let mut rin = someone(layers);
    for (key, value) in changes.as_object().expect("changes") {
        rin[key] = value.clone();
    }
    let mut state = state(Some("bg.png"), vec![rin], cues);
    state["instant"] = json!(state["cues"].as_array().is_none_or(Vec::is_empty));
    set.show(state);
}

/// As tall as the stage would have them, and a third as wide.
fn body(set: &Set, name: &str, color: [u8; 4]) {
    set.picture(name, (30, 90), |_, _| color);
}

#[test]
fn someone_is_turned_about_their_anchor() {
    let mut set = Set::new();
    body(&set, "rin.png", RED);
    let changes = json!({ "y": 0.5, "anchor_y": 0.5, "rotate": 90.0 });
    with(&mut set, &["rin.png"], changes, json!([]));
    let taken = set.take(0.0);
    // They lie on their side: wide and low.
    assert_color(at(&taken, 0.3, 0.5), RED, 1);
    assert_color(at(&taken, 0.7, 0.5), RED, 1);
    assert_color(at(&taken, 0.5, 0.2), GRAY, 1);
}

#[test]
fn colors_and_light_are_multiplied_and_laid_over_each_other() {
    let light = [200, 100, 0, 255];
    let over = |blend: &str| {
        let mut set = Set::new();
        body(&set, "rin.png", light);
        with(&mut set, &["rin.png"], json!({ "blend": blend }), json!([]));
        at(&set.take(0.0), 0.5, 0.5)
    };
    assert_color(over("normal"), light, 1);
    assert_color(over("add"), [255, 220, 120, 255], 2);
    assert_color(over("multiply"), [94, 47, 0, 255], 2);
    assert_color(over("screen"), [226, 173, 120, 255], 2);

    let mut set = Set::new();
    body(&set, "rin.png", light);
    let changes = json!({ "tint": "#8080ff", "opacity": 0.5 });
    with(&mut set, &["rin.png"], changes, json!([]));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.5, 0.5), halfway([100, 50, 0, 255], GRAY), 2);
}

#[test]
fn an_effect_on_one_leaves_the_others() {
    let mut set = Set::new();
    body(&set, "rin.png", RED);
    body(&set, "sora.png", RED);
    set.plain("bg.png", GRAY);
    let mut rin = someone(&["rin.png"]);
    rin["x"] = json!(0.25);
    rin["effects"] =
        json!([{ "name": "sepia", "intensity": 1.0 }, { "name": "wash", "intensity": 1.0 }]);
    let mut sora = someone(&["sora.png"]);
    sora["id"] = json!("sora");
    sora["x"] = json!(0.75);
    let mut stage = state(Some("bg.png"), vec![rin, sora], json!([]));
    stage["instant"] = json!(true);
    set.show(stage.clone());
    // Red in sepia is a brown, and only where they are.
    let taken = set.take(0.0);
    let [red, green, blue, _] = at(&taken, 0.25, 0.5);
    assert!(
        red > green && green > blue && red < 160,
        "{red} {green} {blue}"
    );
    assert_color(at(&taken, 0.75, 0.5), RED, 1);
    assert_color(at(&taken, 0.5, 0.5), GRAY, 1);

    // One of the game's own does what it says to them alone.
    let program = "struct Uniforms { amount: f32 }\n\
        fn shade(uv: vec2f) -> vec4f { return vec4f(0.0, 0.0, 1.0, 1.0) * sample_content(uv).a; }";
    let effects = [("wash".to_owned(), program.to_owned())].into();
    let extras = StageExtras {
        effects,
        ..Default::default()
    };
    set.stage = StageView::new().with_root(set.root()).with_extras(extras);
    set.show(stage);
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.25, 0.5), [0, 0, 255, 255], 1);
    assert_color(at(&taken, 0.75, 0.5), RED, 1);
    assert_color(at(&taken, 0.5, 0.5), GRAY, 1);
}

#[test]
fn a_transition_of_the_game_goes_from_one_picture_to_the_next() {
    let mut set = Set::new();
    let program = "fn shade(uv: vec2f) -> vec4f {\n\
        if (uv.x < nsh.progress) { return sample_to(uv); }\n  return sample_from(uv);\n}";
    let transitions = [("curtain".to_owned(), program.to_owned())].into();
    let extras = StageExtras {
        transitions,
        ..Default::default()
    };
    set.stage = StageView::new().with_root(set.root()).with_extras(extras);
    set.plain("a.png", RED);
    set.plain("b.png", BLUE);
    let mut first = state(Some("a.png"), vec![], json!([]));
    first["instant"] = json!(true);
    set.show(first);
    set.take(0.0);
    let cue = |name: &str| json!([{ "cue": "backdrop", "transition": name, "duration_ms": 1000 }]);
    set.show(state(Some("b.png"), vec![], cue("curtain")));
    set.take(1.0);
    let taken = set.take(1.5);
    assert_color(at(&taken, 0.4, 0.5), BLUE, 1);
    assert_color(at(&taken, 0.6, 0.5), RED, 1);
    assert_color(at(&set.take(2.0), 0.9, 0.5), BLUE, 1);
    // One without a program dissolves.
    set.show(state(Some("a.png"), vec![], cue("ripped")));
    set.take(3.0);
    assert_color(at(&set.take(3.5), 0.5, 0.5), halfway(RED, BLUE), 3);
}

#[test]
fn pictures_follow_one_another() {
    let mut set = Set::new();
    for (name, color) in [("1.png", RED), ("2.png", GREEN), ("3.png", BLUE)] {
        body(&set, name, color);
    }
    let files = json!(["1.png", "2.png", "3.png"]);
    let frames = json!({ "frames": { "files": files, "rate": 2.0 } });
    with(&mut set, &["1.png"], frames, json!([]));
    for (time, color) in [(0.1, RED), (0.6, GREEN), (1.1, BLUE), (1.6, RED)] {
        assert_color(at(&set.take(time), 0.5, 0.5), color, 1);
    }

    // A file can have them all.
    let pictures = [RED, GREEN].map(|color| {
        let picture = image::RgbaImage::from_pixel(30, 90, image::Rgba(color));
        Frame::from_parts(picture, 0, 0, Delay::from_numer_denom_ms(500, 1))
    });
    fs::write(set.root().join("both.png"), animated(&pictures)).expect("a picture");
    set.stage = StageView::new().with_root(set.root());
    with(&mut set, &["both.png"], json!({}), json!([]));
    for (time, color) in [(0.1, RED), (0.6, GREEN), (1.1, RED)] {
        assert_color(at(&set.take(time), 0.5, 0.5), color, 1);
    }
}

/// An animated PNG: the pictures of plain ones with the chunks between them
/// that say so.
fn animated(pictures: &[Frame]) -> Vec<u8> {
    let chunk = |name: &[u8; 4], data: &[u8]| {
        let mut body = name.to_vec();
        body.extend_from_slice(data);
        let mut chunk = (data.len() as u32).to_be_bytes().to_vec();
        chunk.extend_from_slice(&body);
        chunk.extend_from_slice(&crc(&body).to_be_bytes());
        chunk
    };
    let mut file = Vec::new();
    let mut number = 0_u32;
    for (i, frame) in pictures.iter().enumerate() {
        let picture = frame.buffer();
        let mut plain = Vec::new();
        picture
            .write_with_encoder(PngEncoder::new(&mut plain))
            .expect("a picture");
        if i == 0 {
            // The signature and the header.
            file.extend_from_slice(&plain[..33]);
            let count = (pictures.len() as u32).to_be_bytes();
            file.extend(chunk(b"acTL", &[count, [0; 4]].concat()));
        }
        let size = [
            picture.width().to_be_bytes(),
            picture.height().to_be_bytes(),
        ]
        .concat();
        let place = [
            number.to_be_bytes().to_vec(),
            size,
            vec![0; 8],
            vec![1, 0xf4, 3, 0xe8, 0, 0],
        ];
        file.extend(chunk(b"fcTL", &place.concat()));
        number += 1;
        let mut rest = &plain[33..];
        while rest.len() >= 12 {
            let length = u32::from_be_bytes(rest[..4].try_into().expect("a length")) as usize;
            let (name, data) = (&rest[4..8], &rest[8..8 + length]);
            if name == b"IDAT" && i == 0 {
                file.extend(chunk(b"IDAT", data));
            } else if name == b"IDAT" {
                file.extend(chunk(b"fdAT", &[&number.to_be_bytes()[..], data].concat()));
                number += 1;
            }
            rest = &rest[12 + length..];
        }
    }
    file.extend(chunk(b"IEND", &[]));
    file
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
        })
    })
}

#[test]
fn a_mouth_opens_with_the_voice_and_never_in_a_still() {
    let mut set = Set::new();
    body(&set, "rin.png", RED);
    let part = |on: bool, color| if on { color } else { CLEAR };
    set.picture("open.png", (30, 90), |_, y| part(y > 0.6 && y < 0.8, BLUE));
    let changes = json!({ "mouth": ["open.png"] });
    with(&mut set, &["rin.png"], changes, json!([]));
    assert_color(at(&set.take(0.0), 0.5, 0.75), RED, 1);
    let speech = |level: f64| json!({ "mouths": { "rin": level } });
    set.stage.set_prop("speech", Some(&speech(0.9)));
    assert_color(at(&set.take(0.1), 0.5, 0.75), BLUE, 1);
    set.stage.set_prop("speech", Some(&speech(0.0)));
    assert_color(at(&set.take(0.2), 0.5, 0.75), RED, 1);
    // Whoever asked for less motion sees none.
    set.stage.set_prop("speech", Some(&speech(0.9)));
    set.stage.set_prop("calm", Some(&json!(true)));
    assert_color(at(&set.take(0.3), 0.5, 0.75), RED, 1);
}

#[test]
fn under_a_video_the_stage_has_no_backdrop() {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    body(&set, "rin.png", RED);
    let mut first = state(Some("bg.png"), vec![someone(&["rin.png"])], json!([]));
    first["instant"] = json!(true);
    set.show(first.clone());
    set.take(0.0);
    let cues = json!([{ "cue": "backdrop", "transition": "dissolve", "duration_ms": 1000 }]);
    let mut playing = state(None, vec![someone(&["rin.png"])], cues);
    playing["snapshot"]["backdrop"] = json!(null);
    playing["snapshot"]["video"] = json!({ "key": "sea", "path": "sea.mp4" });
    playing["snapshot"]["effects"] = json!([{ "name": "flash", "intensity": 0.5 }]);
    set.show(playing);
    set.take(1.0);
    assert!(at(&set.take(1.5), 0.1, 0.5)[3] > 128);
    let taken = set.take(3.0);
    // The flash whitens the video as well.
    assert_color(at(&taken, 0.1, 0.5), [128, 128, 128, 128], 2);
    assert_color(at(&taken, 0.5, 0.5), halfway(RED, [255; 4]), 2);
}

#[test]
fn particles_have_pictures_of_the_game() {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    set.plain("leaf.png", GREEN);
    let leaves = json!({ "leaves": {
        "pictures": ["leaf.png"], "shape": "flake", "amount": 60, "drift": [0.0, 0.2],
        "speed": [1.0, 1.0], "sway": 0.0, "sway_ms": 1000, "spin": 0.0, "tumble": false,
        "size": [0.1, 0.1], "depth": [0.0, 0.0], "colors": ["#ffffff", "#ffffff"],
        "opacity": [1.0, 1.0], "glint": 0.0, "glow": false
    } });
    set.stage.set_prop("particles", Some(&leaves));
    let mut state = state(Some("bg.png"), vec![], json!([]));
    state["snapshot"]["effects"] = json!([{ "name": "leaves", "intensity": 1.0 }]);
    state["instant"] = json!(true);
    set.show(state);
    let taken = set.take(1.0);
    let green = taken.pixels().filter(|pixel| pixel.0 == GREEN).count();
    let much = green as f32 / (taken.width() * taken.height()) as f32;
    assert!((0.1..0.6).contains(&much), "{much}");
}
