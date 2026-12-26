//! The tools that need no Studio, on the starter game.

use std::fs;

use serde_json::{Value, json};

use crate::{Client, starter};

fn names<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
    let items = list.as_array().expect("a list").iter();
    items
        .map(|item| item[key].as_str().expect("a text"))
        .collect()
}

#[test]
fn the_game_at_a_glance() {
    let game = starter();
    let mut client = Client::new(game.path());
    let overview = client.call("project_overview", json!({}));
    assert_eq!(
        names(&overview["scenes"], "id"),
        ["ch01_post_office", "ch02_dusk"]
    );
    assert_eq!(names(&overview["characters"], "id"), ["haru", "rin"]);
    assert_eq!(overview["entry"]["scene"], "ch01_post_office");
    assert_eq!(overview["health"]["errors"], 0);
    let beats = &overview["scenes"][0]["labels"][0]["beats"];
    assert!(beats.as_u64().is_some_and(|beats| beats > 5), "{overview}");

    let graph = client.call("story_graph", json!({}));
    assert_eq!(graph["entry"]["label"], "start");
    let missing = client.call("assets_unresolved", json!({ "kind": "bg" }));
    let assets = missing["assets"].as_array().expect("a list");
    assert!(!assets.is_empty() && assets.iter().all(|asset| asset["kind"] == "bg"));
}

#[test]
fn the_lorebook_answers() {
    let game = starter();
    kuroko_tools::files::write(
        &game.path().join("world/lamp.md"),
        "---\ntags: [lantern]\n---\n\n# The lamp\n\nIt was lit in 1931.\n",
    )
    .expect("written");
    let mut client = Client::new(game.path());
    let found = client.call("lore_search", json!({ "query": "LANTERN 1931" }));
    assert_eq!(found["hits"][0]["file"], "world/lamp.md");
    assert!(
        found["hits"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("1931"))
    );
    let cards = client.call("lore_search", json!({ "query": "rin" }));
    assert_eq!(cards["hits"][0]["kind"], "character");
    let nothing = client.call("lore_search", json!({ "query": "submarine" }));
    assert_eq!(nothing["matches"], 0);
    let all = client.call("lore_search", json!({}));
    assert_eq!(
        all["hits"].as_array().map(Vec::len),
        all["matches"].as_u64().map(|n| n as usize)
    );
}

#[test]
fn a_scene_is_read_and_checked() {
    let game = starter();
    let mut client = Client::new(game.path());
    let scene = client.call("scene_read", json!({ "scene": "ch02_dusk" }));
    let source = scene["source"].as_str().expect("the script");
    let label = &scene["labels"][0];
    let line = |n: &Value| {
        let n = n.as_u64().expect("a line") as usize;
        source.lines().nth(n - 1).unwrap_or_default()
    };
    assert!(line(&label["line"]).starts_with("## "));
    let spoken = label["beats"].as_array().expect("beats");
    let spoken = spoken.iter().find(|beat| beat["kind"] == "dialogue");
    let spoken = spoken.expect("somebody speaks");
    let speaker = spoken["speaker"].as_str().expect("a name");
    assert!(line(&spoken["line"]).starts_with(&format!("**{speaker}**")));

    let first = client.call(
        "scene_read",
        json!({ "scene": "scenes/ch01_post_office.scene.md" }),
    );
    let part = names(&first["labels"], "id")[1].to_owned();
    let part = client.call(
        "scene_read",
        json!({ "scene": "ch01_post_office", "label": part }),
    );
    assert_eq!(part["labels"].as_array().map(Vec::len), Some(1));
    assert_eq!(part["first_line"], part["labels"][0]["line"]);
    assert!(
        client
            .refused("scene_read", json!({ "scene": "ch09" }))
            .contains("ch02_dusk")
    );

    assert_eq!(
        client.call("scene_validate", json!({ "scene": "ch02_dusk" }))["ok"],
        true
    );
    let broken = format!("{source}\n## more\n\n@jump #nowhere\n");
    let checked = json!({ "scene": "ch02_dusk", "source": broken });
    let checked = client.call("scene_validate", checked);
    assert_eq!(checked["ok"], false);
    let found = checked["diagnostics"].as_array().expect("a list").iter();
    let mut errors = found.filter(|found| found["severity"] == "error");
    let error = errors.next().expect("an error");
    assert!(
        error["message"]
            .as_str()
            .is_some_and(|text| text.contains("nowhere"))
    );
    let new = json!({ "scene": "ch03", "source": "## start\n\nHello.\n\n@ending x \"X\"\n" });
    let new = client.call("scene_validate", new);
    assert_eq!(new["file"], "scenes/ch03.scene.md");
    assert_eq!(new["ok"], true, "{new}");
    assert!(!game.path().join("scenes/ch03.scene.md").exists());
    // A comment as it is while it is being written.
    let comment =
        json!({ "scene": "ch03", "source": "## start\n\n<!-->\n\nHello.\n\n@ending x \"X\"\n" });
    assert_eq!(client.call("scene_validate", comment)["ok"], true);
    client.refused("scene_validate", json!({ "scene": "../x", "source": "" }));
    // Without a scene it is `kuroko check`.
    assert_eq!(
        client.call("scene_validate", json!({}))["ui"]["status"],
        "skipped"
    );
}

#[test]
fn an_edit_that_breaks_another_scene_is_seen() {
    let game = starter();
    let mut client = Client::new(game.path());
    let source = "---\nid: ch02_renamed\n---\n\n## start\n\nHello.\n\n@ending x \"X\"\n";
    let checked = json!({ "scene": "ch02_dusk", "source": source });
    let checked = client.call("scene_validate", checked);
    assert_eq!(checked["ok"], false);
    let elsewhere = &checked["new_elsewhere"][0];
    assert_eq!(
        elsewhere["file"], "scenes/ch01_post_office.scene.md",
        "{checked}"
    );
}

#[test]
fn the_story_is_played() {
    let game = starter();
    let mut client = Client::new(game.path());
    let sweep = client.call("playtest_run", json!({}));
    assert_eq!(
        (&sweep["ok"], &sweep["endings_reached"]),
        (&json!(true), &json!(2))
    );
    let route = client.call("playtest_run", json!({ "route": [0, 0] }));
    assert_eq!(route["route"], json!([0, 0]));
    assert!(
        route["steps"]
            .as_array()
            .is_some_and(|steps| steps.len() > 10)
    );
    let named = json!({ "route": [0, 0], "returns": ["Mio"] });
    let route = client.call("playtest_run", named);
    assert_eq!(route["vars"]["player.name"], "Mio");
    let set = json!({ "route": [0, 0], "set": { "affection.rin": 40 } });
    let route = client.call("playtest_run", set);
    let affection = route["vars"]["affection.rin"].as_i64();
    assert!(
        affection.is_some_and(|affection| affection >= 40),
        "{route}"
    );
}

#[test]
fn chance_directives_and_the_glossary() {
    let game = starter();
    let write = |file: &str, text: &str| {
        kuroko_tools::files::write(&game.path().join(file), text).expect("written");
    };
    write("glossary/mill.md", "# The old mill\n\nIt stands still.\n");
    write(
        "directives.yaml",
        "heartbeat:\n  description: It beats\n  params: { how: 0.4 }\n  do: [\"@camera shake={how}\"]\n",
    );
    write(
        "scenes/ch02_dusk.scene.md",
        "## start\n@heartbeat\nBy {term:mill|the mill}.\n\n@random affection.rin = 1..6\n@if affection.rin == 6\n\
         @ending six \"Six\"\n@endif\n@ending other \"Other\"\n",
    );
    let mut client = Client::new(game.path());
    let overview = client.call("project_overview", json!({}));
    assert_eq!(overview["health"]["errors"], 0, "{overview}");
    assert_eq!(overview["glossary"][0]["title"], "The old mill");
    let own = &overview["directives"]["heartbeat"];
    assert_eq!(own["description"], "It beats");
    assert_eq!(own["do"], json!(["@camera shake={how}"]));
    let sweep = client.call("playtest_run", json!({}));
    let endings = sweep["endings"].as_array().expect("a list").iter();
    let mut six = endings.filter(|ending| ending["id"] == "six");
    assert_eq!(six.next().expect("an ending")["rolls"], json!([6]));
    let rolled = json!({ "route": [0, 0], "rolls": [6] });
    let route = client.call("playtest_run", rolled);
    assert_eq!(route["ending"]["id"], "six", "{route}");
}

#[test]
fn the_overview_has_the_content_of_the_screens() {
    let game = starter();
    let write = |file: &str, text: &str| {
        kuroko_tools::files::write(&game.path().join(file), text).expect("written");
    };
    let mut calls = fs::read(game.path().join("ui/extensions.json"))
        .ok()
        .and_then(|text| serde_json::from_slice::<Value>(&text).ok())
        .unwrap_or_else(|| json!({ "calls": {} }));
    calls["calls"]["ui:Map"] = json!({
        "kind": "ui", "module": "./Map.tsx",
        "collections": { "places": {
            "display": { "title": "name" }, "fields": { "name": { "type": "string" } }
        } }
    });
    write("ui/extensions.json", &calls.to_string());
    write("ui/Map.tsx", "");
    write("data/places/mill.yaml", "id: mill\nname: The mill\n");
    let mut client = Client::new(game.path());
    let overview = client.call("project_overview", json!({}));
    let places = &overview["collections"]["places"];
    assert_eq!(places["declared_by"], "ui:Map", "{overview}");
    assert_eq!(places["definition"]["fields"]["name"]["type"], "string");
    let mill = json!({ "id": "mill", "file": "data/places/mill.yaml", "title": "The mill" });
    assert_eq!(places["records"], json!([mill]));
}

#[test]
fn a_picture_takes_the_place_of_its_placeholder() {
    let game = starter();
    let mut client = Client::new(game.path());
    let count = |client: &mut Client| client.call("assets_unresolved", json!({}))["count"].as_u64();
    let before = count(&mut client);
    let hill = "assets/bg/hill.png";
    let background = json!({ "kind": "bg", "key": "post_office", "file": hill });
    let added = client.call("asset_register", background);
    assert_eq!(added["changed"], json!(["assets/bg/post_office.png"]));
    assert_eq!(added["resolved"], true);
    let from = game.path().join(hill);
    let sprite = json!({ "kind": "sprite", "key": "rin/smile", "file": from });
    let added = client.call("asset_register", sprite);
    assert_eq!(added["changed"][1], "characters/rin.yaml");
    assert_eq!(added["resolved"], true, "{added}");
    assert!(count(&mut client) < before);
    assert_eq!(client.call("scene_validate", json!({}))["errors"], 0);
    let prop = json!({ "kind": "prop", "key": "lantern", "file": hill });
    let added = client.call("asset_register", prop);
    assert_eq!(added["changed"], json!(["assets/props/lantern.png"]));
    let sound = json!({ "kind": "bgm", "key": "x", "file": hill });
    assert!(client.refused("asset_register", sound).contains("ogg"));
    let outside = json!({ "kind": "bg", "key": "../../x", "file": hill });
    client.refused("asset_register", outside);
}

#[test]
fn a_drawing_becomes_a_character() {
    const DRAWING: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/kuroko-studio-ui/tests/pictures/Mio.psd"
    );
    let game = starter();
    let mut client = Client::new(game.path());
    let drawn = client.call("character_from_psd", json!({ "file": DRAWING }));
    assert_eq!(drawn["character"], "mio", "{drawn}");
    assert!(
        names(
            &client.call("project_overview", json!({}))["characters"],
            "id"
        )
        .contains(&"mio")
    );
    assert_eq!(client.call("scene_validate", json!({}))["errors"], 0);
}

#[test]
fn a_character_is_played_with_a_model() {
    let game = starter();
    let doll = game.path().join("doll.inp");
    fs::write(&doll, kuroko_model::sample::doll()).expect("written");
    let mut client = Client::new(game.path());
    let model = json!({ "kind": "model", "key": "rin", "file": "doll.inp" });
    let added = client.call("asset_register", model);
    let changed = json!(["assets/models/rin.inp", "characters/rin.yaml"]);
    assert_eq!(
        (&added["changed"], &added["resolved"]),
        (&changed, &json!(true))
    );
    let model = client.call("character_model", json!({ "character": "rin" }));
    assert_eq!(model["file"], "assets/models/rin.inp", "{model}");
    assert!(
        !names(&model["has"]["motions"], "name").is_empty(),
        "{model}"
    );
    let nobody = json!({ "character": "haru", "from": "kuroko.json" });
    client.refused("character_model", nobody);
}

#[test]
fn words_are_counted_and_translated() {
    let game = starter();
    let mut client = Client::new(game.path());
    let stats = client.call("story_stats", json!({}));
    assert_eq!(
        (&stats["language"], &stats["unit"]),
        (&json!("en"), &json!("words"))
    );
    assert!(
        stats["count"].as_u64().is_some_and(|count| count > 50),
        "{stats}"
    );
    assert_eq!(
        names(&stats["scenes"], "scene"),
        ["ch01_post_office", "ch02_dusk"]
    );

    // Nothing holds on to a line without an id.
    let read = |client: &mut Client| {
        let asked = json!({ "language": "ja", "state": "missing", "limit": 1 });
        client.call("translation_read", asked)
    };
    assert_ne!(read(&mut client)["without_id"], 0);
    let project = kuroko_tools::Game::open(game.path()).expect("a game");
    for (file, frozen) in project.project().freeze_ids() {
        kuroko_tools::files::write(&game.path().join(file), frozen.source).expect("written");
    }
    let missing = read(&mut client);
    assert_eq!(missing["without_id"], 0);
    let key = missing["texts"][0]["key"]
        .as_str()
        .expect("a key")
        .to_owned();
    let texts = json!({ key.as_str(): "夕暮れ", "beat:nowhere": "?" });
    let made = client.call(
        "translation_write",
        json!({ "language": "ja", "texts": texts }),
    );
    assert_eq!(made["taken"]["changed"], 1, "{made}");
    assert_eq!(made["taken"]["unknown"], json!(["beat:nowhere"]));
    assert_eq!(
        read(&mut client)["matches"].as_u64(),
        missing["matches"].as_u64().map(|before| before - 1)
    );

    let said = client.call("voice_lines", json!({ "speaker": "rin", "missing": true }));
    let line = &said["speakers"][0]["lines"][0];
    let id = line["id"].as_str().expect("an id");
    let take = game.path().join(format!("takes/{id}_take2.ogg"));
    kuroko_tools::files::write(&take, "a voice").expect("written");
    let taken = client.call("voice_import", json!({ "folder": "takes" }));
    let key = line["key"].as_str().expect("a key");
    assert_eq!(taken["taken"][key], format!("assets/audio/voice/{key}.ogg"));
}
