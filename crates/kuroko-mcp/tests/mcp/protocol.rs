//! The two ways clients talk, and what the server says of itself.

use kuroko_tools::init::Template;
use serde_json::{Value, json};

use crate::{Client, starter};

pub(crate) const OFFLINE: [&str; 15] = [
    "project_overview",
    "lore_search",
    "story_graph",
    "assets_unresolved",
    "scene_read",
    "scene_validate",
    "playtest_run",
    "asset_register",
    "story_stats",
    "translation_read",
    "translation_write",
    "voice_lines",
    "voice_import",
    "character_from_psd",
    "character_model",
];

#[test]
fn a_client_with_a_handshake() {
    let game = starter();
    let mut client = Client::new(game.path());
    let ask = |id: u32, method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
    // A newer client first tries what the server may not know.
    for (asked, given) in [
        ("2025-06-18", "2025-06-18"),
        ("2024-11-05", "2024-11-05"),
        ("1999-01-01", "2025-11-25"),
    ] {
        client.send(&ask(1, "initialize", json!({ "protocolVersion": asked })));
        let result = client.hear().expect("an answer")["result"].take();
        assert_eq!(result["protocolVersion"], given);
        assert_eq!(result["serverInfo"]["name"], "kuroko");
        assert_eq!(result["capabilities"]["tools"]["listChanged"], true);
    }
    client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    client.send(&ask(2, "tools/list", json!({})));
    let listed = client.hear().expect("an answer");
    assert_eq!(
        listed["result"]["tools"].as_array().map(Vec::len),
        Some(OFFLINE.len())
    );
    assert_eq!(listed["result"]["resultType"], Value::Null);
    client.send(&ask(3, "tools/call", json!({ "name": "story_graph" })));
    let called = client.hear().expect("an answer");
    assert_eq!(called["id"], 3);
    assert_eq!(called["result"]["structuredContent"]["ok"], true);
    client.send(&ask(4, "ping", json!({})));
    assert_eq!(client.hear().expect("an answer")["result"], json!({}));
    assert!(client.close(), "it ends with its input");
}

#[test]
fn a_client_with_the_version_in_every_request() {
    let game = starter();
    let mut client = Client::new(game.path());
    let found = client.ask("server/discover", json!({}));
    let result = &found["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "kuroko"
    );
    assert!(result["ttlMs"].is_u64() && result["cacheScope"] == "private");
    assert_eq!(client.tools(), OFFLINE);

    client.send(&json!({
        "jsonrpc": "2.0", "id": "x", "method": "tools/list",
        "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2031-01-01" } },
    }));
    let refused = client.hear().expect("an answer");
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["supported"], json!(["2026-07-28"]));
}

#[test]
fn what_cannot_be_understood_is_refused() {
    let game = starter();
    let mut client = Client::new(game.path());
    assert_eq!(
        client.ask("resources/list", json!({}))["error"]["code"],
        -32601
    );
    let unknown = client.ask("tools/call", json!({ "name": "delete_everything" }));
    assert_eq!(unknown["error"]["code"], -32602);
    let wrong = client.refused("scene_read", json!({ "scen": "a" }));
    assert!(wrong.contains("unknown field `scen`"), "{wrong}");
    client.send(&json!(3));
    assert_eq!(client.hear().expect("an answer")["error"]["code"], -32600);
    // What nobody waits for gets no answer.
    client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 9 } }));
    assert_eq!(client.tools().len(), OFFLINE.len());
}

#[test]
fn every_argument_is_described() {
    let game = starter();
    let mut client = Client::new(game.path());
    let answer = client.ask("tools/list", json!({}));
    for tool in answer["result"]["tools"].as_array().expect("tools") {
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{tool}");
        assert_eq!(schema["additionalProperties"], false, "{tool}");
        assert!(
            tool["description"]
                .as_str()
                .is_some_and(|text| text.len() > 40)
        );
        let arguments = schema["properties"].as_object().expect("arguments");
        for (name, argument) in arguments {
            assert!(argument["description"].is_string(), "{name}: {argument}");
            assert!(argument["type"].is_string(), "{name}: {argument}");
        }
    }
    let kinds = &answer["result"]["tools"][7]["inputSchema"]["properties"]["kind"]["enum"];
    assert_eq!(kinds.as_array().map(Vec::len), Some(15), "{answer}");
}

#[test]
fn a_folder_without_a_game_is_no_reason_to_stop() {
    let empty = tempfile::tempdir().expect("a folder");
    let mut client = Client::new(empty.path());
    let refused = client.refused("project_overview", json!({}));
    assert!(refused.contains("is not a game"), "{refused}");
    kuroko_tools::init::run(empty.path(), Template::Starter, None, None).expect("a new game");
    assert!(client.call("project_overview", json!({}))["title"].is_string());
}
