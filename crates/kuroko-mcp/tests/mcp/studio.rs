//! The tools for a Studio that has the game open, with one that is made up.

use std::fs;

use kuroko_tools::live::{Ask, Listener};
use serde_json::{Value, json};

use crate::{Client, protocol::OFFLINE, starter};

#[test]
fn the_tools_come_and_go_with_studio() {
    let game = starter();
    let mut client = Client::new(game.path());
    assert_eq!(client.tools().len(), OFFLINE.len());
    client.send(&json!({
        "jsonrpc": "2.0", "id": "news", "method": "subscriptions/listen",
        "params": {
            "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" },
            "notifications": { "toolsListChanged": true, "promptsListChanged": true },
        },
    }));
    let agreed = client.hear().expect("an acknowledgment");
    assert_eq!(agreed["method"], "notifications/subscriptions/acknowledged");
    assert_eq!(
        agreed["params"]["notifications"],
        json!({ "toolsListChanged": true })
    );
    let refused = client.refused("studio_get_focus", json!({}));
    assert!(
        refused.contains("does not have this game open"),
        "{refused}"
    );

    let folder = game.path().to_owned();
    let studio = Listener::open(game.path(), move |ask| match ask {
        Ask::Focus => Ok(json!({ "view": "scenes", "scene": "ch02_dusk" })),
        Ask::Jump(place) if place.scene == "ch09" => Err("there is no scene `ch09`".to_owned()),
        Ask::Jump(place) => Ok(json!({ "scene": place.scene, "line": place.line })),
        Ask::Capture { show, width } => {
            fs::write(folder.join(".cache/stage.png"), b"a picture").expect("written");
            let asked = json!({ "show": show, "width": width });
            Ok(json!({ "file": ".cache/stage.png", "width": 8, "height": 4, "asked": asked }))
        }
        Ask::Reload => Ok(json!({ "changed": [] })),
    });
    let changed = |client: &Client| {
        let news: Value = client.hear().expect("news");
        assert_eq!(news["method"], "notifications/tools/list_changed");
        assert_eq!(
            news["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
            "news"
        );
    };
    changed(&client);
    let tools = client.tools();
    assert_eq!(tools.len(), OFFLINE.len() + 4);
    assert_eq!(
        &tools[OFFLINE.len()..],
        [
            "studio_get_focus",
            "studio_jump_to",
            "studio_capture_stage",
            "studio_reload"
        ]
    );

    // The skill tells agents of each.
    let page = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../skills/kuroko/references/agent-tools.md"
    );
    let page = fs::read_to_string(page).expect("the page");
    for tool in &tools {
        assert!(page.contains(&format!("| `{tool}` |")), "{tool}");
    }

    assert_eq!(
        client.call("studio_get_focus", json!({}))["scene"],
        "ch02_dusk"
    );
    let place = json!({ "scene": "ch02_dusk", "line": 12 });
    assert_eq!(client.call("studio_jump_to", place.clone()), place);
    let nowhere = client.refused("studio_jump_to", json!({ "scene": "ch09" }));
    assert_eq!(nowhere, "there is no scene `ch09`");
    assert_eq!(
        client.call("studio_reload", json!({})),
        json!({ "changed": [] })
    );
    let mut capture = |arguments: Value| {
        let call = json!({ "name": "studio_capture_stage", "arguments": arguments });
        client.ask("tools/call", call)["result"].clone()
    };
    let words = capture(json!({ "show": "words" }));
    assert_eq!(words["structuredContent"]["asked"]["show"], "words");
    let picture = capture(json!({ "width": 640 }));
    let asked = &picture["structuredContent"]["asked"];
    assert_eq!(asked, &json!({ "show": "stage", "width": 640 }));
    assert_eq!(picture["content"][0]["type"], "image");
    assert_eq!(picture["content"][0]["mimeType"], "image/png");
    assert_eq!(picture["content"][0]["data"], "YSBwaWN0dXJl");
    assert_eq!(picture["structuredContent"]["width"], 8);

    drop(studio);
    changed(&client);
    assert_eq!(client.tools().len(), OFFLINE.len());
}
