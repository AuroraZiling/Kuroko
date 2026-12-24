//! What the player needs for the words to look up, timed menus and chance.

use kuroko_runtime::{Game, Player};
use kuroko_vm::{Beat, Preferences};
use serde_json::json;

use crate::{MANIFEST, source};

const SCENE: &str = "---\nid: ch01\n---\n\n## start\n@random sugar = 1..1000000\n\nThe {term:mill|old mill}. {{sugar}}\n\n\
                     @choice timeout=8s default=2\n- On -> @jump #end\n- Back -> @jump #end\n\n## end\nOver.\n\n@ending done\n";

fn player() -> Player {
    let look = r#"{ "typography": { "fonts": { "hand": "assets/fonts/Hand.ttf" } } }"#;
    let source = source()
        .with("kuroko.json", MANIFEST)
        .with("scenes/ch01.scene.md", SCENE)
        .with("theme.json", look)
        .with("glossary/mill.md", "# The mill\n\nTurns {i}slowly{/i}.\n")
        .with("glossary/pond.md", "# The pond\n\nDeep.\n")
        .with_asset("assets/fonts/Hand.ttf");
    Player::new(Game::from_source(&source).unwrap())
}

#[test]
fn a_game_says_what_its_player_needs() {
    let info = player().info();
    assert!(info.glossary && info.timed);
    assert_eq!(info.fonts, ["assets/fonts/Hand.ttf"]);
    let plain = crate::player().info();
    assert!(!plain.glossary && !plain.timed);
}

#[test]
fn words_that_were_met_stand_in_the_glossary() {
    let mut player = player();
    let page = player.glossary();
    assert_eq!((page.entries.len(), page.count), (0, 2));
    player.start().unwrap();
    let page = serde_json::to_value(player.glossary()).unwrap();
    assert_eq!(
        page,
        json!({
            "entries": [{
                "key": "mill",
                "title": "The mill",
                "paragraphs": [[{ "text": "Turns " }, { "text": "slowly", "italic": true }, { "text": "." }]],
            }],
            "count": 2,
        })
    );
    // They are the player's, not the story's.
    player.title();
    assert_eq!(player.glossary().entries.len(), 1);
}

#[test]
fn a_new_game_has_the_chance_of_its_seed() {
    let mut player = player();
    let mut said = |seed: Option<u32>| {
        let step = match seed {
            Some(seed) => player.start_with(seed),
            None => player.start(),
        };
        let Beat::Line(line) = step.unwrap().view.beat else {
            panic!("a line")
        };
        line.runs
            .iter()
            .map(|run| run.text.as_str())
            .collect::<String>()
    };
    assert_eq!(said(None), said(Some(0)));
    assert_eq!(said(Some(7)), said(Some(7)));
    assert_ne!(said(Some(7)), said(Some(8)));
}

#[test]
fn a_menu_says_how_long_it_waits() {
    let mut player = player();
    player.start().unwrap();
    let step = player.advance().unwrap();
    let view = serde_json::to_value(&step.view.beat).unwrap();
    assert_eq!(view["limit"], json!({ "timeout_ms": 8000, "default": 1 }));
    for (asked, kept) in [(2.0, 2.0), (0.0, 0.0), (-3.0, 0.0), (99.0, 10.0)] {
        player.set_preferences(Preferences {
            choice_time: asked,
            ..Preferences::default()
        });
        assert_eq!(player.preferences().choice_time, kept);
    }
}
