//! Backdrops and characters.

use kuroko_project::EFFECT_UNIFORMS;
use kuroko_stage_gpu::{StageExtras, StageView};
use nsh_gpu::GpuRenderer as _;
use serde_json::json;

use crate::{BLUE, CLEAR, GRAY, GREEN, RED, Set, assert_color, at, halfway, someone, state};

#[test]
fn a_backdrop_covers_the_stage_and_keeps_its_shape() {
    let mut set = Set::new();
    // A square: what is above and below the stage is cut off.
    set.picture("bg.png", (400, 400), |_, y| match y {
        y if y < 0.2 => RED,
        y if y > 0.8 => BLUE,
        _ => GREEN,
    });
    set.show(state(Some("bg.png"), vec![], json!([])));
    let taken = set.take(0.0);
    for place in [(0.0, 0.0), (0.99, 0.0), (0.5, 0.5), (0.99, 0.99)] {
        assert_color(at(&taken, place.0, place.1), GREEN, 1);
    }
}

#[test]
fn layers_fade_as_one() {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    set.plain("body.png", RED);
    set.plain("dress.png", BLUE);
    let dressed = someone(&["body.png", "dress.png"]);
    set.show(state(Some("bg.png"), vec![], json!([])));
    set.take(0.0);
    let enter = json!([
        { "cue": "enter", "character": "rin", "animation": "fade", "duration_ms": 1000 }
    ]);
    set.show(state(Some("bg.png"), vec![dressed.clone()], enter));
    set.take(1.0);

    // Halfway there is the dress over the background, and nothing of the body.
    let mut faded = 0;
    for step in 1..10 {
        let seen = at(&set.take(1.0 + f64::from(step) / 10.0), 0.5, 0.8);
        let there = (f32::from(GRAY[1]) - f32::from(seen[1])) / f32::from(GRAY[1] - BLUE[1]);
        let mixed = |i: usize| {
            let (from, to) = (f32::from(GRAY[i]), f32::from(BLUE[i]));
            (from + (to - from) * there).round() as u8
        };
        assert_color(seen, [mixed(0), mixed(1), mixed(2), 255], 2);
        faded += usize::from((0.1..0.9).contains(&there));
    }
    assert!(faded >= 4, "it never was half there");
    assert_color(at(&set.take(2.5), 0.5, 0.8), BLUE, 1);

    let exit = json!([
        { "cue": "exit", "character": dressed, "animation": "fade", "duration_ms": 1000 }
    ]);
    set.show(state(Some("bg.png"), vec![], exit));
    set.take(3.0);
    let seen = at(&set.take(3.6), 0.5, 0.8);
    assert!(seen[0] <= GRAY[0] && seen[2] > GRAY[2], "{seen:?}");
    assert_color(at(&set.take(4.1), 0.5, 0.8), GRAY, 1);
}

#[test]
fn props_stand_among_the_characters() {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    set.plain("body.png", RED);
    set.plain("letter.png", BLUE);
    let prop = |z: usize| {
        let mut letter = someone(&["letter.png"]);
        letter["id"] = json!("prop:letter");
        letter["prop"] = json!(true);
        letter["y"] = json!(0.5);
        letter["anchor_y"] = json!(0.5);
        letter["scale"] = json!(0.4);
        letter["z"] = json!(z);
        letter
    };
    let stage = |letter: serde_json::Value| {
        let mut body = someone(&["body.png"]);
        body["z"] = json!(1);
        let mut state = state(Some("bg.png"), vec![body], json!([]));
        state["snapshot"]["props"] = json!([letter]);
        state
    };
    set.show(stage(prop(2)));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.5, 0.5), BLUE, 1);
    assert_color(at(&taken, 0.5, 0.9), RED, 1);
    set.show(stage(prop(0)));
    assert_color(at(&set.take(1.0), 0.5, 0.5), RED, 1);
}

#[test]
fn a_game_has_effects_of_its_own() {
    let program = |body: &str| {
        let shade = format!("fn shade(uv: vec2f) -> vec4f {{ {body} }}");
        format!("{EFFECT_UNIFORMS}{shade}")
    };
    // Red and blue change places, the left half goes to the right, and a
    // third is not a program at all.
    let swap = "let c = sample_content(uv); return mix(c, c.bgra, uniforms.amount);";
    let turn = "return sample_content(vec2f(1.0 - uv.x, uv.y));";
    let effects = [("broken", "return 1;"), ("swap", swap), ("turn", turn)];
    let effects = effects.map(|(name, body)| (name.to_owned(), program(body)));
    let mut set = Set::new();
    set.stage = StageView::new()
        .with_root(set.root())
        .with_extras(StageExtras {
            effects: effects.into(),
            ..Default::default()
        });
    set.picture("bg.png", (64, 36), |x, _| if x < 0.5 { RED } else { GREEN });
    let stage = |effects: &[(&str, f64)]| {
        let mut state = state(Some("bg.png"), vec![], json!([]));
        let effects = effects.iter();
        let effects = effects.map(|(name, amount)| json!({ "name": name, "intensity": amount }));
        state["snapshot"]["effects"] = effects.collect();
        state["instant"] = json!(true);
        state
    };
    let swapped = [RED[2], RED[1], RED[0], 255];

    set.show(stage(&[("swap", 1.0)]));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.2, 0.5), swapped, 1);
    // Half as strong it is halfway there.
    set.show(stage(&[("swap", 0.5)]));
    let middle = RED[0].midpoint(RED[2]);
    assert_color(
        at(&set.take(1.0), 0.2, 0.5),
        [middle, RED[1], middle, 255],
        1,
    );
    // One goes over the other, over what Kuroko draws itself.
    set.show(stage(&[
        ("broken", 1.0),
        ("swap", 1.0),
        ("turn", 1.0),
        ("unknown", 1.0),
    ]));
    let taken = set.take(2.0);
    assert_color(at(&taken, 0.8, 0.5), swapped, 1);
    set.show(stage(&[("swap", 1.0), ("flash", 1.0)]));
    assert_color(at(&set.take(3.0), 0.2, 0.5), [255; 4], 1);
    set.show(stage(&[]));
    assert_color(at(&set.take(4.0), 0.2, 0.5), RED, 1);
}

#[test]
fn a_face_changes_without_a_hole() {
    let mut set = Set::new();
    set.plain("bg.png", GREEN);
    set.plain("calm.png", RED);
    set.plain("smile.png", BLUE);
    set.show(state(
        Some("bg.png"),
        vec![someone(&["calm.png"])],
        json!([]),
    ));
    assert_color(at(&set.take(0.0), 0.5, 0.8), RED, 1);
    set.show(state(
        Some("bg.png"),
        vec![someone(&["smile.png"])],
        json!([]),
    ));
    set.take(1.0);
    for step in 1..16 {
        let seen = at(&set.take(1.0 + f64::from(step) / 100.0), 0.5, 0.8);
        assert!(seen[1] <= BLUE[1] + 1, "the background shows: {seen:?}");
    }
    assert_color(at(&set.take(1.3), 0.5, 0.8), BLUE, 1);
}

#[test]
fn layers_of_other_shapes_stand_on_the_same_ground() {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    // The body is twice as high as wide; the hat as wide as high.
    set.picture("body.png", (100, 200), |_, _| RED);
    set.picture(
        "hat.png",
        (100, 100),
        |_, y| if y < 0.5 { BLUE } else { CLEAR },
    );
    set.show(state(
        Some("bg.png"),
        vec![someone(&["body.png", "hat.png"])],
        json!([]),
    ));
    let taken = set.take(0.0);
    // The character is 0.9 of the stage high; the hat fills its lower half.
    assert_color(at(&taken, 0.5, 0.2), RED, 1);
    assert_color(at(&taken, 0.5, 0.6), BLUE, 1);
    assert_color(at(&taken, 0.5, 0.9), RED, 1);
}

#[test]
fn a_layer_lies_where_the_card_has_it() {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    set.picture("body.png", (100, 200), |_, _| RED);
    // A face as large as a quarter of the body, in the middle of its top.
    set.picture("face.png", (50, 50), |_, _| BLUE);
    let mut rin = someone(&["body.png", "face.png"]);
    rin["offsets"] = json!([null, [25, 20]]);
    set.show(state(Some("bg.png"), vec![rin], json!([])));
    let taken = set.take(0.0);
    // The body is 0.9 of the stage high, from 0.1 down: a pixel is 0.0045.
    let down = |pixels: f32| 0.1 + pixels * 0.0045;
    assert_color(at(&taken, 0.5, down(10.0)), RED, 1);
    assert_color(at(&taken, 0.5, down(45.0)), BLUE, 1);
    assert_color(at(&taken, 0.5, down(80.0)), RED, 1);
    // Left and right of the face is the body still.
    let aside = 35.0 * 0.0045 * 9.0 / 16.0;
    for x in [0.5 - aside, 0.5 + aside] {
        assert_color(at(&taken, x, down(45.0)), RED, 1);
    }
}

/// As the interface tells it: a state on the stage, and nothing on it again.
#[test]
fn a_stage_without_a_state_is_empty_again() {
    let mut set = Set::new();
    set.plain("from.png", RED);
    let shown = json!({ "turn": 1, "state": state(Some("from.png"), vec![], json!([])) });
    set.stage.set_prop("stage", Some(&shown));
    assert_color(at(&set.take(0.0), 0.5, 0.5), RED, 1);
    let empty = json!({ "turn": 2, "state": null });
    set.stage.set_prop("stage", Some(&empty));
    assert_color(at(&set.take(1.0), 0.5, 0.5), CLEAR, 0);
    // What cannot be read changes nothing.
    set.stage.set_prop("stage", Some(&shown));
    set.stage
        .set_prop("stage", Some(&json!({ "turn": "three" })));
    assert_color(at(&set.take(2.0), 0.5, 0.5), RED, 1);
}

#[test]
fn a_mask_decides_what_changes_first() {
    let mut set = Set::new();
    set.plain("from.png", RED);
    set.plain("to.png", BLUE);
    set.picture("mask.png", (256, 144), |x, _| {
        let gray = (x * 255.0) as u8;
        [gray, gray, gray, 255]
    });
    set.show(state(Some("from.png"), vec![], json!([])));
    set.take(0.0);
    let cues = json!([
        { "cue": "backdrop", "transition": "rule", "mask": "mask.png", "duration_ms": 1000 }
    ]);
    set.show(state(Some("to.png"), vec![], cues));
    assert_color(at(&set.take(1.0), 0.0, 0.5), RED, 1);
    let halfway = set.take(1.5);
    assert_color(at(&halfway, 0.1, 0.5), BLUE, 1);
    assert_color(at(&halfway, 0.9, 0.5), RED, 1);
    // The edge is soft.
    let edge: Vec<_> = (0..640).map(|x| halfway.get_pixel(x, 180).0[0]).collect();
    let mixed = edge.iter().filter(|red| (60..190).contains(*red)).count();
    assert!((20..90).contains(&mixed), "{mixed} pixels");
    assert_color(at(&set.take(2.0), 0.99, 0.5), BLUE, 1);
}

#[test]
fn a_transition_crosses_both_pictures() {
    let mut set = Set::new();
    set.plain("from.png", RED);
    set.plain("to.png", BLUE);
    set.show(state(Some("from.png"), vec![], json!([])));
    set.take(0.0);
    let cue = |name: &str| json!([{ "cue": "backdrop", "transition": name, "duration_ms": 1000 }]);
    set.show(state(Some("to.png"), vec![], cue("dissolve")));
    set.take(1.0);
    assert_color(at(&set.take(1.5), 0.5, 0.5), halfway(RED, BLUE), 2);
    set.show(state(Some("from.png"), vec![], cue("fade_black")));
    set.take(3.0);
    assert_color(at(&set.take(3.5), 0.5, 0.5), [0, 0, 0, 255], 2);
    set.show(state(Some("to.png"), vec![], cue("fade_white")));
    set.take(5.0);
    assert_color(at(&set.take(5.5), 0.5, 0.5), [255, 255, 255, 255], 2);
}

#[test]
fn a_file_that_is_gone_does_not_stop_the_stage() {
    let mut set = Set::new();
    set.plain("bg.png", GREEN);
    let ghost = someone(&["nowhere.png"]);
    set.show(state(Some("bg.png"), vec![ghost], json!([])));
    assert_color(at(&set.take(0.0), 0.5, 0.8), GREEN, 1);
    // One layer less is better than nobody.
    set.plain("body.png", RED);
    let half = someone(&["body.png", "nowhere.png"]);
    set.show(state(Some("nothing.png"), vec![half], json!([])));
    let taken = set.take(1.0);
    assert_color(at(&set.take(2.0), 0.5, 0.8), RED, 1);
    assert_eq!(taken.dimensions(), (640, 360));
}

#[test]
fn the_camera_goes_close() {
    let mut set = Set::new();
    set.picture(
        "bg.png",
        (640, 360),
        |x, _| if x < 0.75 { RED } else { BLUE },
    );
    let mut close = state(Some("bg.png"), vec![], json!([]));
    close["snapshot"]["camera"] = json!({ "zoom": 2.0, "x": 0.25, "y": 0.0 });
    set.show(close);
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.45, 0.5), RED, 1);
    assert_color(at(&taken, 0.55, 0.5), BLUE, 1);
}

#[test]
fn a_backdrop_fills_a_view_of_another_shape() {
    let mut set = Set::new();
    set.size = (400, 400);
    set.plain("bg.png", GREEN);
    set.plain("body.png", RED);
    set.show(state(
        Some("bg.png"),
        vec![someone(&["body.png"])],
        json!([]),
    ));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.5, 0.02), GREEN, 1);
    // The stage is in the middle: its lower edge is at (400 + 225) / 2.
    assert_color(at(&taken, 0.5, 0.76), RED, 1);
    assert_color(at(&taken, 0.5, 0.8), GREEN, 1);
}
