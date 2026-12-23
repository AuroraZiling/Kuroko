//! What falls and floats, and the screen effects.

use std::collections::HashMap;

use image::RgbaImage;
use serde_json::{Value, json};

use crate::{GRAY, Set, assert_color, at, state};

fn under(effects: Value) -> Set {
    let mut set = Set::new();
    set.plain("bg.png", GRAY);
    let mut state = state(Some("bg.png"), vec![], json!([]));
    state["snapshot"]["effects"] = effects;
    state["instant"] = json!(true);
    set.show(state);
    set
}

/// How much of the picture is not the background.
fn covered(picture: &RgbaImage, background: [u8; 4]) -> f32 {
    let other = |pixel: &&image::Rgba<u8>| {
        let far = |i: usize| pixel.0[i].abs_diff(background[i]) > 6;
        (0..3).any(far)
    };
    let all = picture.width() * picture.height();
    picture.pixels().filter(other).count() as f32 / all as f32
}

/// The color most of it has: rain darkens the background.
fn most(picture: &RgbaImage) -> [u8; 4] {
    let mut colors = HashMap::<_, u32>::new();
    for pixel in picture.pixels() {
        *colors.entry(pixel.0).or_default() += 1;
    }
    let most = colors.into_iter().max_by_key(|(_, count)| *count);
    most.expect("a pixel").0
}

#[test]
fn weather_moves_and_can_be_seen_again() {
    for name in ["rain", "snow", "sakura", "dust"] {
        let mut set = under(json!([{ "name": name, "intensity": 1.0 }]));
        let first = set.take(3.0);
        let much = covered(&first, most(&first));
        assert!((0.0005..0.2).contains(&much), "{name} covers {much}");
        let later = set.take(3.2);
        assert_ne!(first, later, "{name} stands still");
        let again = under(json!([{ "name": name, "intensity": 1.0 }])).take(3.0);
        assert_eq!(first, again, "{name} is another one");
    }
}

#[test]
fn weaker_weather_is_less_of_it() {
    let seen = |intensity: f64| {
        let mut set = under(json!([{ "name": "snow", "intensity": intensity }]));
        covered(&set.take(3.0), GRAY)
    };
    let (none, some, much) = (seen(0.0), seen(0.3), seen(1.0));
    assert_eq!(none, 0.0);
    assert!(some > 0.0 && some < much, "{some} {much}");
}

#[test]
fn an_unknown_effect_changes_nothing() {
    let mut set = under(json!([{ "name": "confetti", "intensity": 1.0 }]));
    assert_eq!(covered(&set.take(1.0), GRAY), 0.0);
}

#[test]
fn screen_effects_color_the_picture() {
    let mut set = under(json!([{ "name": "vignette", "intensity": 1.0 }]));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.5, 0.5), GRAY, 1);
    assert!(at(&taken, 0.0, 0.0)[0] < 40);

    let mut set = under(json!([{ "name": "sepia", "intensity": 1.0 }]));
    let [red, green, blue, _] = at(&set.take(0.0), 0.5, 0.5);
    assert!(red > green && green > blue);

    // Blurring one color leaves it, also at the edges.
    let mut set = under(json!([
        { "name": "blur", "intensity": 1.0 }, { "name": "flash", "intensity": 0.0 }
    ]));
    let taken = set.take(0.0);
    assert_color(at(&taken, 0.0, 0.0), GRAY, 1);
    assert_color(at(&taken, 0.5, 0.5), GRAY, 1);
}
