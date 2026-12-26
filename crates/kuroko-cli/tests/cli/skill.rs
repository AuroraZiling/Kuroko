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
            // An entry of the glossary is no script.
            if block.starts_with("# ") {
                let found = codes("glossary/mill.md", &block);
                assert!(found.is_empty(), "{block}\n{found:#?}");
                continue;
            }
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
@show rin/shy rotate=8 opacity=0.5 tint=#8fa8d8 blend=normal
@prop key rotate=-4 opacity=0.5 tint=none blend=add
@move rin rotate=0 opacity=1 tint=none duration=600ms
@animate rin nod wait
@animate prop:key nod
@animate camera nod
@animate rin stop
@fx blur on=rin intensity=0.6 duration=1s
@fx glitch on=prop:key
@fx blur on=rin clear
@camera zoom=1.2 pan=(-0.05, 0) roll=8 shake=0.6(400ms) duration=300ms wait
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
@bgm key next=other pan=-0.5 lowpass=800
@bgs air key fade=1s volume=0.3 pan=1 lowpass=800
@se key volume=0.5 rate=1.2 pan=1 lowpass=800
@se key loop fade=1s
@stop se:key
@stop se fade=1s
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

{b}f{/b} {i}g{/i} {font=letter}h{/font} {term:mill|the old mill}

@local seen = 1
@random mood = 1..3
@call #part
@call ch02_dusk#start(who="Rin", often=2) -> weather

@choice timeout=5s default=2
- One -> @call #part; @jump #part
- Two -> @return

## part

@return "rain"
"#;
    let errors = syntax_errors("scenes/example.scene.md", scene);
    assert!(errors.is_empty(), "{errors:#?}");
}

/// Not only is the example of a call read, it plays: both of its results come back.
#[test]
fn the_part_that_is_called_plays() {
    let calls = blocks("references/scene-script.md", "markdown");
    let part = calls.iter().find(|block| block.starts_with("@call #"));
    let part = part.expect("the example of a call");
    let dir = starter();
    let game = dir.path().join("game");
    let manifest = fs::read_to_string(game.join("kuroko.json")).expect("the manifest");
    let mut manifest: serde_json::Value = serde_json::from_str(&manifest).expect("JSON");
    manifest["variables"]["weather"] = serde_json::json!({ "type": "string", "default": "" });
    fs::write(game.join("kuroko.json"), manifest.to_string()).expect("the manifest");
    fs::remove_file(game.join("scenes/ch02_dusk.scene.md")).expect("the other scene");
    let scene = format!(
        "## start\n\n{part}\n## hall\n\n@if weather == \"rain\"\n@ending rain \"Rain\"\n@endif\n@ending sun \"Sun\"\n"
    );
    fs::write(game.join("scenes/ch01_post_office.scene.md"), &scene).expect("the scene");
    let checked = kuroko(dir.path(), &["check", "game", "--json"]).json();
    assert_eq!(checked["errors"], 0, "{scene}\n{checked:#}");
    let codes = checked["diagnostics"].as_array().expect("a list").iter();
    let codes: Vec<_> = codes.filter(|found| found["code"] != "KRK-W001").collect();
    assert!(codes.is_empty(), "{scene}\n{codes:#?}");
    // One of the endings needs a roll of 5 or 6, which the sweep finds and a route can replay.
    let sweep = kuroko(dir.path(), &["playtest", "game", "--json"]).json();
    assert_eq!(sweep["ok"], true, "{sweep:#}");
    let endings = sweep["endings"].as_array().expect("a list");
    let rain = endings.iter().find(|ending| ending["id"] == "rain");
    assert_eq!(rain.expect("the ending")["rolls"], serde_json::json!([5]));
    let told = kuroko(dir.path(), &["playtest", "game"]).stdout;
    assert!(told.contains("reached by --route --rolls 5"), "{told}");
    let route = ["playtest", "game", "--route", "--rolls", "6"];
    let played = kuroko(dir.path(), &route).stdout;
    assert!(played.contains("Rolled 6"), "{played}");
    assert!(played.contains("Ending rain"), "{played}");
    // They go with a route, too.
    let alone = kuroko(dir.path(), &["playtest", "game", "--rolls", "6"]);
    assert_eq!(alone.code, 2, "{}", alone.stdout);
}

#[test]
fn the_directives_of_a_game_are_read() {
    let hinted = &blocks("references/staging.md", "yaml")[2];
    let found = codes("directives.yaml", hinted);
    assert!(
        found.iter().all(|found| found.starts_with("KRK-W001")),
        "{found:#?}"
    );
    let own = &blocks("references/staging.md", "yaml")[1];
    let found = codes("directives.yaml", own);
    assert!(found.is_empty(), "{found:#?}");
    let dir = starter();
    let game = dir.path().join("game");
    fs::write(game.join("directives.yaml"), own).expect("the directives");
    let scene = game.join("scenes/ch01_post_office.scene.md");
    let used = "## start\n\n@heartbeat strength=0.8\n\nOne. {do: @heartbeat}\n\n@heartbeat streng=1\n\n@jump ch02_dusk#start\n";
    fs::write(scene, used).expect("the scene");
    let found = kuroko(dir.path(), &["check", "game", "--json"]).json();
    let found = found["diagnostics"].as_array().expect("a list");
    let wrong: Vec<_> = found.iter().filter(|f| f["severity"] == "error").collect();
    assert_eq!(wrong.len(), 1, "{wrong:#?}");
    assert_eq!(wrong[0]["line"], 7);
    assert_eq!(wrong[0]["help"], "did you mean `strength`?");
}

#[test]
fn the_theme_and_the_effect_are_read() {
    let [theme, layout, clear, gallery, replays] = &blocks("references/look.md", "json")[..] else {
        panic!("three themes and two parts of the manifest")
    };
    for theme in [theme, &format!("{{ {layout} }}"), clear] {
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
    let replays = replays
        .replace("ch04_roof", "ch01_post_office")
        .replace("\"confess\"", "\"start\"")
        .replace("\"answer\"", "\"read\"")
        .replace("\"met\"", "\"read_letter\"");
    let found = manifest_codes(&format!("{{ {replays} }}"));
    let sound = found.iter().all(|found| found.starts_with("KRK-W001"));
    assert!(sound, "{found:#?}");
    let [effect, transition] = &blocks("references/look.md", "wgsl")[..] else {
        panic!("an effect and a transition")
    };
    let [particles] = &blocks("references/look.md", "yaml")[..] else {
        panic!("one weather")
    };
    for (file, text) in [
        ("assets/effects/ripple.wgsl", effect),
        ("assets/transitions/ink.wgsl", transition),
        ("assets/particles/embers.yaml", particles),
    ] {
        let found = codes(file, text);
        assert!(found.is_empty(), "{file}: {found:#?}");
    }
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
    let blocks_of = blocks("references/staging.md", "yaml");
    let [nod, _, _, rin, haru, layers, cut, pictures, moving] = &blocks_of[..] else {
        panic!("a movement, directives twice, two cards, layers, two faces and pictures that move")
    };
    let found = codes("animations/nod.yaml", nod);
    assert!(found.is_empty(), "{found:#?}");
    let with = |face: &str| format!("{haru}{face}voiced: true\n");
    // These have expressions of their own.
    let moving = format!("id: haru\nname: Haru\n{moving}");
    let layers = format!("id: haru\nname: Haru\noutfits: [casual, uniform]\n{layers}");
    for (file, card) in [
        ("rin", rin),
        ("haru", haru),
        ("haru", &with(cut)),
        ("haru", &with(pictures)),
        ("haru", &moving),
        ("haru", &layers),
    ] {
        let found = codes(&format!("characters/{file}.yaml"), card);
        assert!(
            found.iter().all(|found| found.starts_with("KRK-W001")),
            "{found:#?}"
        );
    }
    let [translation, menu] = &blocks("references/translations.md", "json")[..] else {
        panic!("one translation, and the words of the menus")
    };
    let found = syntax_errors("locales/ja.json", translation);
    assert!(found.is_empty(), "{found:#?}");
    let menu = format!(r#"{{ "schema_version": 1, "language": "he", {menu} }}"#);
    let found = codes("locales/he.json", &menu);
    // Nobody can choose the language, and nothing else is wrong with it.
    assert!(
        found.iter().all(|found| !found.contains("menu")),
        "{found:#?}"
    );
    assert!(
        found.iter().all(|found| found.starts_with("KRK-W0")),
        "{found:#?}"
    );
    let [calls, listed, component, content] = &blocks("references/custom-ui.md", "json")[..] else {
        panic!("two manifests, a component, and a collection")
    };
    let dir = starter();
    let ui = dir.path().join("game/ui");
    fs::create_dir_all(ui.join("Tuner")).expect("a folder");
    for (file, text) in [
        ("extensions.json", listed.as_str()),
        ("Tuner/component.json", component),
        ("Tuner/Tuner.tsx", ""),
    ] {
        fs::write(ui.join(file), text).expect("written");
    }
    let report = kuroko(dir.path(), &["check", "game", "--json"]).json();
    let mut found = report["diagnostics"].as_array().expect("a list").clone();
    found.retain(|found| {
        found["file"]
            .as_str()
            .is_some_and(|file| file.starts_with("ui/"))
    });
    assert!(found.is_empty(), "{found:#?}");
    let [record] = &blocks("references/custom-ui.md", "yaml")[..] else {
        panic!("one record")
    };
    let dir = starter();
    let game = dir.path().join("game");
    fs::create_dir_all(game.join("data/stations")).expect("a folder");
    for (file, text) in [
        ("ui/extensions.json", content.as_str()),
        ("ui/Radio.tsx", ""),
        ("data/stations/music.yaml", record),
    ] {
        fs::write(game.join(file), text).expect("written");
    }
    let report = kuroko(dir.path(), &["check", "game", "--json"]).json();
    let mut found = report["diagnostics"].as_array().expect("a list").clone();
    found.retain(|found| {
        (found["file"].as_str())
            .is_some_and(|file| file.starts_with("ui/") || file.starts_with("data/"))
    });
    assert!(found.is_empty(), "{found:#?}");
    let found = codes("ui/extensions.json", calls);
    assert!(
        found.iter().all(|found| found.starts_with("KRK-W001")),
        "{found:#?}"
    );
}

#[test]
fn the_cards_of_models_are_read() {
    let [whole, slides] = &blocks("references/models.md", "yaml")[..] else {
        panic!("a card's model, and what moves its mouth and eyes")
    };
    for model in [whole, slides] {
        let card = format!(
            "id: haru\nname: Haru\noutfits: [casual, uniform]\nposes: [stand, wave]\n\
             expressions:\n  normal: Calm\n  smile: Glad\n  shy: Turned away\n{model}"
        );
        let found = codes("characters/haru.yaml", &card);
        // The files are missing, and nothing else is wrong.
        assert!(
            found.iter().all(|found| found.starts_with("KRK-W001")),
            "{found:#?}"
        );
    }
}

#[test]
fn the_settings_of_a_game_are_read() {
    let [settings] = &blocks("references/project.md", "json")[..] else {
        panic!("one manifest")
    };
    let found = manifest_codes(settings);
    let sound = found.iter().all(|found| found.starts_with("KRK-W0"));
    assert!(sound, "{found:#?}");
    let [lore] = &blocks("references/project.md", "markdown")[..] else {
        panic!("one page of the lorebook")
    };
    let found = codes("world/post_office.md", lore);
    assert!(found.is_empty(), "{found:#?}");
}

/// The fields that `file` may have where `text` has a `zzz`, as the engine
/// lists them when it refuses that one.
fn fields(file: &str, text: &str) -> Vec<String> {
    let dir = starter();
    let path = dir.path().join("game").join(file);
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    fs::write(path, text).expect("the file");
    let said = kuroko(dir.path(), &["check", "game", "--json"]).json();
    let said = said.to_string();
    let known = said.split("unknown field `zzz`, expected ").nth(1);
    let known = known.unwrap_or_else(|| panic!("{file} takes `{text}`"));
    let known = known.split(['"', '\\']).next().unwrap_or_default();
    let known = known.split(" at line").next().unwrap_or_default();
    known
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The other way around: a directive, an option or a field that the skill does
/// not know of is one that no agent will use.
#[test]
fn what_the_engine_takes_is_described() {
    let references = fs::read_dir(Path::new(SKILL).join("references")).expect("the pages");
    let pages = references.map(|page| page.expect("a page").path());
    let skill: String = pages
        .map(|page| fs::read_to_string(page).expect("the page"))
        .collect();
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let names = |name: &str| {
        skill.match_indices(name).any(|(at, _)| {
            !skill[..at].ends_with(is_word) && !skill[at + name.len()..].starts_with(is_word)
        })
    };
    let mut missing = Vec::new();
    for (name, usage) in kuroko_script::directive_usage() {
        let options = usage.split(['[', ' ', '|']).filter_map(|part| {
            let (option, _) = part.split_once('=')?;
            option.chars().all(is_word).then(|| format!("{option}="))
        });
        let options = options.filter(|option| option.len() > 2);
        let all = options.chain([format!("@{name}")]);
        missing.extend(all.filter(|word| !skill.contains(word.as_str())));
    }
    let manifest =
        r#""schema_version": 1, "id": "a.b", "title": "A", "version": "1.0.0", "entry_scene": "a""#;
    let manifest = |more: &str| ("kuroko.json", format!("{{ {manifest}, {more} }}"));
    let theme = |text: &str| ("theme.json", text.to_owned());
    let card = |more: &str| {
        (
            "characters/haru.yaml",
            format!("id: haru\nname: Haru\n{more}"),
        )
    };
    let calls = |text: &str| {
        (
            "ui/extensions.json",
            format!(r#"{{ "calls": {{ "ui:A": {text} }} }}"#),
        )
    };
    for (file, text) in [
        manifest(r#""zzz": 1"#),
        manifest(r#""stage": { "zzz": 1 }"#),
        manifest(r#""audio": { "zzz": 1 }"#),
        manifest(r#""gallery": { "groups": [{ "zzz": 1 }] }"#),
        manifest(r#""music": { "a": { "zzz": 1 } }"#),
        manifest(r#""flowchart": { "zzz": 1 }"#),
        manifest(r#""replays": [{ "zzz": 1 }]"#),
        manifest(r#""export": { "zzz": 1 }"#),
        manifest(r#""updates": { "zzz": 1 }"#),
        theme(r#"{ "zzz": 1 }"#),
        theme(r#"{ "tokens": { "zzz": 1 } }"#),
        theme(r#"{ "typography": { "zzz": 1 } }"#),
        theme(r#"{ "menu": { "zzz": 1 } }"#),
        theme(r#"{ "dialogue": { "zzz": 1 } }"#),
        theme(r#"{ "boxes": { "zzz": 1 } }"#),
        theme(r#"{ "layout": { "zzz": 1 } }"#),
        theme(r#"{ "sounds": { "zzz": 1 } }"#),
        card("zzz: 1\n"),
        card("model: { zzz: 1 }\n"),
        calls(r#"{ "zzz": 1 }"#),
        ("animations/nod.yaml", "zzz: 1\n".to_owned()),
        (
            "animations/nod.yaml",
            "duration: 1s\ntracks: { zzz: 1 }\n".to_owned(),
        ),
        ("assets/particles/ash.yaml", "zzz: 1\n".to_owned()),
        ("assets/props/lamp.yaml", "zzz: 1\n".to_owned()),
        ("directives.yaml", "beat: { zzz: 1 }\n".to_owned()),
        ("locales/ja.json", r#"{ "zzz": 1 }"#.to_owned()),
    ] {
        let unknown = fields(file, &text)
            .into_iter()
            .filter(|field| !names(field));
        missing.extend(unknown.map(|field| format!("`{field}` of {file}")));
    }
    assert!(missing.is_empty(), "the skill says nothing of {missing:#?}");
}
