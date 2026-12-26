//! Records that the game's own screens show.

use kuroko_project::{
    AssetKind, MemorySource, Project, ProjectBundle, TextKind, TextState, UsedBy, check,
};
use kuroko_script::Value;

use crate::{MANIFEST, assert_only, findings, load, report, source};

const EVIDENCE: &str = r##"{
  "id": "ui:PresentEvidence",
  "kind": "ui",
  "module": "./PresentEvidence.tsx",
  "collections": {
    "evidence": {
      "name": "Evidence",
      "display": { "title": "name", "thumbnail": "image" },
      "fields": {
        "name": { "type": "string", "localized": true },
        "image": { "type": "asset", "kind": "ui" },
        "description": { "type": "string", "multiline": true, "localized": true, "optional": true },
        "owner": { "type": "character", "optional": true },
        "see_also": { "type": "list", "items": { "type": "ref", "collection": "evidence" }, "optional": true }
      }
    }
  },
  "args_schema": {
    "items": { "type": "list", "items": { "type": "ref", "collection": "evidence" }, "editor": { "control": "multi-select" } },
    "first": { "type": "ref", "collection": "evidence", "optional": true }
  },
  "returns_schema": { "type": "string" },
  "mock_return": "access_log"
}"##;

const LOG: &str = "id: access_log\norder: 2\nname: Access log\nimage: evidence/access_log\ndescription: |\n  His card opened the door.\n  At 19:12.\n";
const KEY: &str =
    "id: brass_key\norder: 1\nname: Brass key\nimage: evidence/key\nsee_also: [access_log]\n";

const SCENE: &str = "## start\n@call ui:PresentEvidence(items=[\"access_log\"]) -> player.name\n@if player.name == \"access_log\"\n@set met = true\n@endif\n@ending done \"Done\"\n";

fn game(scene: &str) -> MemorySource {
    let manifest = MANIFEST.replace(
        "\"entry_scene\"",
        "\"locales\": { \"default\": \"en\", \"supported\": [\"en\", \"ja\"] },\n  \"entry_scene\"",
    );
    source(scene)
        .with("kuroko.json", manifest)
        .with(
            "ui/extensions.json",
            r#"{ "components": ["./PresentEvidence/component.json"] }"#,
        )
        .with("ui/PresentEvidence/component.json", EVIDENCE)
        .with_asset("ui/PresentEvidence/PresentEvidence.tsx")
        .with("data/evidence/access_log.yaml", LOG)
        .with("data/evidence/key.yaml", KEY)
        .with_asset("assets/ui/evidence/access_log.png")
        .with_asset("assets/ui/evidence/key.png")
        .with(
            "locales/ja.json",
            r#"{ "schema_version": 1, "language": "ja" }"#,
        )
}

/// What is found besides the texts still to be translated.
fn wrong(source: &MemorySource) -> Vec<String> {
    let mut found = findings(source);
    found.retain(|found| !found.starts_with("KRK-W005"));
    found
}

#[test]
fn records_are_read_in_their_order_and_known_by_their_id() {
    let game = game(SCENE);
    assert_eq!(wrong(&game), Vec::<String>::new());
    let project = load(&game).project;
    let evidence = &project.collections["evidence"];
    let ids: Vec<_> = evidence.records.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["brass_key", "access_log"]);
    assert_eq!(evidence.declared, "ui/PresentEvidence/component.json");
    let log = evidence.record("access_log").expect("the record");
    assert_eq!(evidence.title(log), "Access log");
    let words = Value::String("His card opened the door.\nAt 19:12.".to_owned());
    assert_eq!(log.values["description"], words);
    // Its file may be called anything.
    let key = evidence.record("brass_key").expect("the record");
    assert_eq!(key.file, "data/evidence/key.yaml");
}

#[test]
fn records_without_an_order_come_last() {
    let last = KEY.replace("order: 1\n", "");
    let project = load(&game(SCENE).with("data/evidence/key.yaml", last)).project;
    let ids = project.collections["evidence"].records.iter();
    let ids: Vec<_> = ids.map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["access_log", "brass_key"]);
}

#[test]
fn records_go_with_the_game_to_its_players() {
    let bundle = ProjectBundle::new(&game(SCENE)).expect("a bundle");
    let loaded = Project::load(&bundle).expect("a game");
    assert_eq!(loaded.project.collections["evidence"].records.len(), 2);
    // What only a record names is used by the game.
    let report = check(&loaded);
    let kinds = &report.files["assets/ui/evidence/key.png"];
    assert!(kinds.contains(&AssetKind::Ui));
    let place = &report.places["assets/ui/evidence/key.png"][0];
    let at = place.at.as_ref().expect("a place");
    assert_eq!((at.file.as_str(), at.line), ("data/evidence/key.yaml", 4));
}

#[test]
fn a_missing_picture_is_no_missing_record() {
    let scene = SCENE.replace("[\"access_log\"]", "[\"access_log\", \"acess_log\"]");
    let found = wrong(&game(&scene));
    assert_only(
        &found,
        "KRK-E004 scenes/main.scene.md:2:47 the collection `evidence` has no record `acess_log`",
    );
    let other = LOG.replace("evidence/access_log", "evidence/other");
    let game = game(SCENE).with("data/evidence/access_log.yaml", other);
    assert_only(
        &wrong(&game),
        "KRK-W001 data/evidence/access_log.yaml:4:8 no file for the picture `evidence/other`; a placeholder stands in",
    );
    let unresolved = report(&game).unresolved;
    assert_eq!(unresolved[0].expected, ["assets/ui/evidence/other.png"]);
}

#[test]
fn records_with_a_mistake_say_where_it_is() {
    let with = |text: &str| wrong(&game(SCENE).with("data/evidence/key.yaml", text));
    for (from, to, expected) in [
        (
            "id: brass_key",
            "id: access_log",
            "KRK-E001 data/evidence/key.yaml:1:1 `data/evidence/access_log.yaml` has the id `access_log` already",
        ),
        (
            "id: brass_key\n",
            "",
            "KRK-E001 data/evidence/key.yaml:1:1 a record needs an `id`",
        ),
        (
            "brass_key",
            "\"brass key\"",
            "KRK-E001 data/evidence/key.yaml:1:1 `\"brass key\"` cannot be an id",
        ),
        (
            "name: Brass key",
            "name: 1984",
            "KRK-E001 data/evidence/key.yaml:3:1 `name` is string, but this is int: put it in quotes",
        ),
        (
            "name: Brass key\n",
            "",
            "KRK-E001 data/evidence/key.yaml:1:1 `brass_key` needs its `name`",
        ),
        (
            "see_also",
            "see_too",
            "KRK-E001 data/evidence/key.yaml:5:1 its collection has no field `see_too`",
        ),
        (
            "[access_log]",
            "[ledger]",
            "KRK-E004 data/evidence/key.yaml:5:12 the collection `evidence` has no record `ledger`",
        ),
        (
            "see_also: [access_log]",
            "owner: nobody",
            "KRK-E004 data/evidence/key.yaml:5:8 there is no character `nobody`",
        ),
        (
            "order: 1",
            "order: first",
            "KRK-E001 data/evidence/key.yaml:2:1 `order` is a whole number",
        ),
        (
            "order: 1",
            "name: Twice",
            "KRK-E001 data/evidence/key.yaml:3:",
        ),
    ] {
        assert!(KEY.contains(from), "{from}");
        assert_only(&with(&KEY.replace(from, to)), expected);
    }
}

#[test]
fn a_record_that_cannot_be_read_is_not_a_missing_one() {
    let game = game(SCENE).with("data/evidence/access_log.yaml", "id: [access_log\n");
    assert_only(&wrong(&game), "KRK-E001 data/evidence/access_log.yaml:");
    let damaged = &load(&game).project.collections["evidence"].damaged;
    assert_eq!(*damaged, ["data/evidence/access_log.yaml"]);
}

#[test]
fn a_collection_is_declared_once_and_read_by_others() {
    let map = |collections: &str| {
        let map = format!(
            r#"{{ "calls": {{ "ui:Map": {{ "kind": "ui", "module": "./PresentEvidence/PresentEvidence.tsx",
                 "collections": {{ {collections} }} }} }}, "components": ["./PresentEvidence/component.json"] }}"#
        );
        wrong(&game(SCENE).with("ui/extensions.json", map))
    };
    assert_eq!(
        map(r#""evidence": { "from": "ui:PresentEvidence" }"#),
        Vec::<String>::new()
    );
    // Of two the first counts, and the records are looked at by that one.
    let twice = map(r#""evidence": { "fields": { "name": { "type": "string" } } }"#);
    let expected = "KRK-E001 ui/PresentEvidence/component.json:6:5 the collection `evidence` is declared by `ui:Map` already";
    assert!(twice.contains(&expected.to_owned()), "{twice:#?}");
    assert_only(
        &map(r#""evidnce": { "from": "ui:PresentEvidence" }"#),
        "KRK-E004 ui/extensions.json:2:35 `ui:PresentEvidence` declares no collection `evidnce`",
    );
}

#[test]
fn a_collection_with_a_mistake_is_reported_where_it_is() {
    for (from, to, expected) in [
        (
            r#""name": { "type": "string", "localized": true }"#,
            r#""name": { "type": "int", "localized": true }"#,
            "`name` of `evidence` is `localized`, which only a string can be",
        ),
        (
            r#""name": { "type""#,
            r#""order": { "type""#,
            "every record has its own `order`",
        ),
        (
            r#""thumbnail": "image""#,
            r#""thumbnail": "name""#,
            "the `thumbnail` of `evidence` is one of its fields of the type `asset`, not `name`",
        ),
        (
            r#""type": "asset", "kind": "ui""#,
            r#""type": "asset""#,
            "`image` of `evidence` needs a `kind`",
        ),
        (
            r#"{ "type": "ref", "collection": "evidence", "optional""#,
            r#"{ "type": "ref", "optional""#,
            "`first` of `ui:PresentEvidence` needs the `collection`",
        ),
        (
            r#"{ "type": "ref", "collection": "evidence", "optional""#,
            r#"{ "type": "ref", "collection": "evidense", "optional""#,
            "`first` is of the collection `evidense`, which no call declares",
        ),
    ] {
        assert!(EVIDENCE.contains(from), "{from}");
        let component = EVIDENCE.replacen(from, to, 1);
        let found = wrong(&game(SCENE).with("ui/PresentEvidence/component.json", component));
        let said = found.iter().any(|found| found.contains(expected));
        assert!(said, "{expected}\n{found:#?}");
    }
}

#[test]
fn a_folder_that_is_almost_a_collection_is_no_secret() {
    let game = game(SCENE).with("data/evidences/knife.yaml", "id: knife\n");
    assert_only(
        &wrong(&game),
        "KRK-E004 data/evidences/knife.yaml:1:1 there is no collection `evidences`",
    );
    // Any other data of a game is its own.
    let game = self::game(SCENE).with("data/weather/today.yaml", "rain: [\n");
    assert_eq!(wrong(&game), Vec::<String>::new());
}

#[test]
fn the_places_of_a_record_are_known() {
    let scene = SCENE.replace(
        "@ending",
        "@call ui:PresentEvidence(items=items, first=\"brass_key\") -> player.name\n@ending",
    );
    let report = report(&game(&scene));
    let uses = &report.records["evidence"];
    // The list of a variable can have any of them.
    let whole: Vec<_> = uses.whole.iter().map(|at| at.line).collect();
    assert_eq!(whole, [6]);
    let places = |id: &str| -> Vec<_> {
        let places = uses.named[id].iter();
        places
            .map(|one| (one.by, one.at.file.as_str(), one.at.line))
            .collect()
    };
    assert_eq!(
        places("access_log"),
        [
            (UsedBy::Word, "data/evidence/key.yaml", 5),
            (UsedBy::Word, "scenes/main.scene.md", 2),
            (UsedBy::Result, "scenes/main.scene.md", 3),
        ]
    );
    assert_eq!(
        places("brass_key"),
        [(UsedBy::Word, "scenes/main.scene.md", 6)]
    );
}

#[test]
fn what_players_read_in_a_record_is_translated() {
    let project = load(&game(SCENE)).project;
    let mut made = project.extract("ja");
    let keys: Vec<_> = made.records.keys().map(String::as_str).collect();
    // By their ids: another order is no other file.
    assert_eq!(
        keys,
        [
            "evidence/access_log/name",
            "evidence/access_log/description",
            "evidence/brass_key/name"
        ]
    );
    assert!(made.take("record:evidence/access_log/name", "入退室記録"));
    let text = serde_json::to_string(&made).expect("JSON");
    let renamed = game(SCENE).with("locales/ja.json", text).with(
        "data/evidence/access_log.yaml",
        LOG.replace("Access log", "Door log"),
    );
    let project = load(&renamed).project;
    let rows = project.text_rows("ja");
    let row = rows.iter().find(|row| row.kind == TextKind::Record);
    let row = row.expect("a row");
    assert_eq!(row.key, "record:evidence/access_log/name");
    assert_eq!(
        (row.state, row.was.as_deref()),
        (TextState::Outdated, Some("Access log"))
    );
    let place = (row.file.as_deref(), row.line);
    assert_eq!(place, (Some("data/evidence/access_log.yaml"), Some(3)));
    let found = findings(&renamed);
    let found: Vec<_> = found
        .iter()
        .filter(|found| found.contains("other words"))
        .collect();
    assert_eq!(found.len(), 1, "{found:#?}");

    // A record that goes leaves what was made for it, for when it comes back.
    let gone = renamed.clone().with(
        "data/evidence/access_log.yaml",
        "id: ledger\nname: L\nimage: x\n",
    );
    let unused = load(&gone).project.extract("ja").unused;
    assert_eq!(
        unused.records["evidence/access_log/name"].text,
        "入退室記録"
    );
}
