//! Holds the skill to what the engine takes: agents copy its examples.

use std::fs;
use std::path::Path;

use crate::{kuroko, starter};

const SKILL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../skills/kuroko");

/// The fenced blocks of `language` in a page.
fn blocks(page: &str, language: &str) -> Vec<String> {
    let text = fs::read_to_string(Path::new(SKILL).join(page)).expect("the page");
    let mut blocks = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("```{language}") {
            let block = lines.by_ref().take_while(|line| line.trim() != "```");
            let block: Vec<_> = block.collect();
            blocks.push(block.join("\n") + "\n");
        }
    }
    blocks
}

/// What `kuroko check` says of the starter game with `text` as `file`.
fn codes(file: &str, text: &str) -> Vec<String> {
    let dir = starter();
    let path = dir.path().join("game").join(file);
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    fs::write(path, text).expect("the file");
    let report = kuroko(dir.path(), &["check", "game", "--json"]).json();
    let found = report["diagnostics"].as_array().expect("a list");
    found
        .iter()
        .filter(|found| found["file"] == file)
        .map(|found| {
            format!(
                "{} {}",
                found["code"].as_str().unwrap_or_default(),
                found["message"]
            )
        })
        .collect()
}

/// What `kuroko check` says of `kuroko.json` with these fields in it.
fn manifest_codes(more: &str) -> Vec<String> {
    let dir = starter();
    let manifest = fs::read_to_string(dir.path().join("game/kuroko.json")).expect("a manifest");
    let mut manifest: serde_json::Value = serde_json::from_str(&manifest).expect("JSON");
    let more: serde_json::Value = serde_json::from_str(more).expect("JSON");
    for (key, value) in more.as_object().expect("an object") {
        manifest[key] = value.clone();
    }
    codes("kuroko.json", &manifest.to_string())
}

fn syntax_errors(file: &str, text: &str) -> Vec<String> {
    let mut found = codes(file, text);
    found.retain(|found| found.starts_with("KRK-E001"));
    found
}

#[test]
fn script_examples_are_read() {
    for page in [
        "references/scene-script.md",
        "references/staging.md",
        "references/custom-ui.md",
    ] {
        for block in blocks(page, "markdown") {
            let scene = match block.starts_with("---") {
                true => block,
                false => format!("## start\n\n{}", block.replace('…', "Words.")),
            };
            let errors = syntax_errors("scenes/example.scene.md", &scene);
            assert!(errors.is_empty(), "{page}:\n{scene}\n{errors:#?}");
        }
    }
}

/// The names and options the tables list, one directive each.
#[test]
fn listed_directives_are_read() {
    let scene = r#"## start

@bg key "description" transition=blinds(300ms) wait
@cg key "description" transition=wipe_left(1s) unlock=false
@bg key transition=rule("clock", 0.8s)
@show rin/shy at=far_left scale=1.1 flip=true z=2 enter=pop(300ms) wait
@show rin/shy outfit=uniform pose=lean
@prop key "description" at=(0.6, 0.55) size=0.3 flip=true z=2 enter=pop(300ms) wait
@prop key at=left duration=600ms ease=spring
@prop key clear exit=fade(300ms) wait
@prop all clear
@move rin at=(0.3, 1) scale=1.2 duration=600ms ease=spring wait
@camera zoom=1.2 pan=(-0.05, 0) shake=0.6(400ms) duration=300ms wait
@camera reset
@fx rain intensity=0.6 duration=1s
@fx rain clear
@fx flash
@fx snow intensity=1
@fx sakura
@fx dust
@video key skippable=false
@video key loop=true
@bgm key fade=1s volume=0.8 loop_start=12.5 loop_end=73.2
@bgs air key fade=1s volume=0.3
@se key volume=0.5 rate=1.2
@voice key char=rin
@stop bgm fade=1s
@stop bgs
@stop bgs:air
@stop voice
@stop all
@hide rin exit=slide_down(1s) wait
@hide all
@mode nvl
@mode nvl_clear
@mode adv
@wait 0.8s
@wait 2s lock
@hud hide
@hud show

**Rin** (shy, voice=rin_012): Text {w} {w=0.5} {speed=0.5}a{/speed} {size=1.2}b{/size} {shake}c{/shake} {wave}d{/wave}

**Rin** as "???": {color=#f472b6}e{/color} {ruby:base|reading} {do: @se slap; @show rin/shy} {{player.name}} {nw}

\{ \* \@ \# \< \- \[ \\

@return
"#;
    let errors = syntax_errors("scenes/example.scene.md", scene);
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn the_theme_and_the_effect_are_read() {
    let [theme, clear, gallery] = &blocks("references/look.md", "json")[..] else {
        panic!("two themes and a part of the manifest")
    };
    for theme in [theme, clear] {
        let found = codes("theme.json", theme);
        assert!(
            found.iter().all(|found| found.starts_with("KRK-W001")),
            "{found:#?}"
        );
    }
    let found = manifest_codes(gallery);
    // The starter has none of these pictures and pieces.
    assert_eq!(found.len(), 5, "{found:#?}");
    assert!(
        found.iter().all(|found| found.contains("no script")),
        "{found:#?}"
    );
    let [effect] = &blocks("references/look.md", "wgsl")[..] else {
        panic!("one effect")
    };
    let found = codes("assets/effects/ripple.wgsl", effect);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_settings_of_releases_are_read() {
    let settings = blocks("references/releasing.md", "json");
    assert_eq!(settings.len(), 3);
    for settings in settings {
        let key = format!("{}=", "A".repeat(43));
        let found = manifest_codes(&format!("{{ {} }}", settings.replace('…', &key)));
        // The starter has no such picture to keep.
        let sound = found.iter().all(|found| found.starts_with("KRK-W001"));
        assert!(sound, "{settings}\n{found:#?}");
    }
}

#[test]
fn the_cards_and_the_calls_are_read() {
    let [rin, haru] = &blocks("references/staging.md", "yaml")[..] else {
        panic!("two cards")
    };
    for (file, card) in [("rin", rin), ("haru", haru)] {
        let found = codes(&format!("characters/{file}.yaml"), card);
        assert!(
            found.iter().all(|found| found.starts_with("KRK-W001")),
            "{found:#?}"
        );
    }
    let [translation] = &blocks("references/translations.md", "json")[..] else {
        panic!("one translation")
    };
    let found = syntax_errors("locales/ja.json", translation);
    assert!(found.is_empty(), "{found:#?}");
    let [calls] = &blocks("references/custom-ui.md", "json")[..] else {
        panic!("one manifest")
    };
    let found = codes("ui/extensions.json", calls);
    assert!(
        found.iter().all(|found| found.starts_with("KRK-W001")),
        "{found:#?}"
    );
}
