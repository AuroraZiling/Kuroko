//! Characters that are models.

use std::fs;

use image::RgbaImage;
use kuroko_model::sample;
use serde_json::{Value, json};

use crate::{GRAY, RED, Set, assert_color, at, halfway, someone, state};

/// The color of the doll's clothes.
const CLOTHES: [u8; 4] = [64, 107, 158, 255];

fn set() -> Set {
    let set = Set::new();
    set.plain("bg.png", GRAY);
    fs::write(set.root().join("doll.inp"), sample::doll()).expect("a file");
    set
}

/// The doll in the middle of the stage, with what `more` says of its look.
fn doll(more: Value) -> Value {
    let mut doll = someone(&[]);
    doll["model"] = json!({ "file": "doll.inp" });
    let look = doll["model"].as_object_mut().expect("a model");
    look.extend(more.as_object().expect("an object").clone());
    doll
}

fn shown(doll: Value) -> Value {
    state(Some("bg.png"), vec![doll], json!([]))
}

/// How many pixels of two pictures are not the same.
fn apart(a: &RgbaImage, b: &RgbaImage) -> usize {
    let far = |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| {
        a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 24)
    };
    a.pixels().zip(b.pixels()).filter(|two| far(*two)).count()
}

#[test]
fn a_model_stands_where_a_picture_would() {
    let mut set = set();
    set.show(shown(doll(json!({}))));
    let taken = set.take(0.0);
    // Its clothes are over the lower edge of the stage, its head is not.
    assert_color(at(&taken, 0.5, 0.9), CLOTHES, 3);
    assert_color(at(&taken, 0.5, 0.05), GRAY, 1);
    assert_color(at(&taken, 0.2, 0.9), GRAY, 1);

    let exit = json!([
        { "cue": "exit", "character": doll(json!({})), "animation": "fade", "duration_ms": 1000 }
    ]);
    set.show(state(Some("bg.png"), vec![], exit));
    set.take(1.0);
    // Leaving starts slowly: half of the way is at 0.68 of the time.
    assert_color(at(&set.take(1.685), 0.5, 0.9), halfway(GRAY, CLOTHES), 6);
    assert_color(at(&set.take(2.0), 0.5, 0.9), GRAY, 1);
}

#[test]
fn a_model_does_what_its_look_says() {
    let mut set = set();
    set.show(shown(doll(json!({}))));
    let rest = set.take(0.0);
    set.show(shown(doll(json!({ "motions": [{ "name": "wave" }] }))));
    set.take(1.0);
    let waving = set.take(1.5);
    // The arm is up beside the head, where nobody was.
    assert_color(at(&rest, 0.63, 0.45), GRAY, 1);
    assert!(apart(&rest, &waving) > 800, "{}", apart(&rest, &waving));
    // And down again.
    let after = set.take(3.0);
    let blink = 400;
    assert!(apart(&rest, &after) < blink, "{}", apart(&rest, &after));

    let open = json!({ "parameters": { "Mouth Open": 1.0, "Blush": 1.0 } });
    set.show(shown(doll(open)));
    set.take(3.0);
    assert!(apart(&after, &set.take(4.0)) > 200);
}

#[test]
fn a_model_that_is_read_back_in_looks_as_it_did() {
    let look = json!({
        "idle": "idle",
        "motions": [{ "name": "wave", "end": "stay" }],
        "parameters": { "Blush": 1.0 },
    });
    let mut came = set();
    came.show(shown(doll(json!({ "idle": "idle" }))));
    came.take(0.0);
    came.show(shown(doll(look.clone())));
    came.take(0.5);
    // What swings has come to rest where nothing else moves; here it is
    // at another place of its swing.
    let came = came.take(10.0);
    let mut read = set();
    read.take(0.0);
    let mut state = shown(doll(look));
    state["instant"] = json!(true);
    read.show(state);
    let read = read.take(10.0);
    assert!(apart(&came, &read) < 60, "{}", apart(&came, &read));
}

#[test]
fn a_mouth_follows_the_voice() {
    use nsh_gpu::GpuRenderer as _;
    let mut set = set();
    set.show(shown(doll(json!({}))));
    let closed = set.take(0.0);
    let speech = json!({ "mouths": { "rin": 1.0 }, "talking": null });
    set.stage.set_prop("speech", Some(&speech));
    let open = set.take(0.1);
    assert!(apart(&closed, &open) > 60, "{}", apart(&closed, &open));
}

#[test]
fn without_a_reader_or_a_file_there_are_the_pictures() {
    for file in ["doll.model3.json", "lost.inp", "broken.inp"] {
        let mut set = set();
        set.plain("body.png", RED);
        fs::write(set.root().join("broken.inp"), b"TRNSRTS\0").expect("a file");
        let mut someone = someone(&["body.png"]);
        someone["model"] = json!({ "file": file });
        set.show(shown(someone));
        set.take(0.0);
        assert_color(at(&set.take(0.1), 0.5, 0.8), RED, 1);
    }
}

#[test]
fn a_turned_camera_leaves_no_corner_empty() {
    let mut set = set();
    for (roll, zoom, x) in [(12.0, 1.0, 0.0), (-30.0, 1.4, 0.1), (90.0, 1.0, 0.0)] {
        let mut state = shown(doll(json!({})));
        state["snapshot"]["camera"] = json!({ "zoom": zoom, "x": x, "y": 0.0, "roll": roll });
        state["instant"] = json!(true);
        set.show(state);
        let taken = set.take(0.0);
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            assert_color(at(&taken, x, y), GRAY, 1);
        }
    }
}
