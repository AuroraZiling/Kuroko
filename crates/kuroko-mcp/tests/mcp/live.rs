//! The whole way through a real Studio, as an agent goes it: see where the
//! author is, edit the script, have it read, go there, and look.
//!
//! `KUROKO_STUDIO` names the program of a packaged Studio:
//! `cargo test -p kuroko-mcp -- --ignored`

use std::{
    env, fs,
    path::Path,
    process::{Child, Command},
    thread,
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use crate::{Client, protocol::OFFLINE, starter};

const SCENE: &str = "scenes/ch01_post_office.scene.md";
const LINE: &str = "The clock over the counter has stopped at seven.";

/// A Studio, closed as its user would.
struct Studio(Child);

impl Studio {
    fn open(game: &Path) -> Self {
        let program = env::var_os("KUROKO_STUDIO").expect("`KUROKO_STUDIO` names a Studio");
        let studio = Command::new(program).arg(game).spawn();
        Self(studio.expect("Studio starts"))
    }

    /// Whether it ended by itself once its window was closed.
    fn close(mut self) -> bool {
        let pid = self.0.id().to_string();
        let asked = match cfg!(windows) {
            true => Command::new("taskkill").args(["/PID", &pid]).status(),
            false => Command::new("kill").arg(&pid).status(),
        };
        assert!(asked.expect("it can be asked").success());
        wait(|| self.0.try_wait().expect("it can be asked").is_some())
    }
}

impl Drop for Studio {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Whether `done` comes true within a minute.
fn wait(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..300 {
        if done() {
            return true;
        }
        thread::sleep(Duration::from_millis(200));
    }
    false
}

#[test]
#[ignore = "needs a packaged Studio, named by `KUROKO_STUDIO`, and a screen"]
fn an_agent_edits_and_looks() {
    let game = starter();
    let studio = Studio::open(game.path());
    let mut client = Client::new(game.path());
    assert!(
        wait(|| client.tools().len() == OFFLINE.len() + 4),
        "Studio never listened"
    );

    // Studio opens the first scene a moment after it listens.
    let mut focus = Value::Null;
    assert!(wait(|| {
        focus = client.call("studio_get_focus", json!({}));
        !focus["place"].is_null()
    }));
    assert_eq!(focus["game"], "The Last Lamp on Lantern Hill");
    assert_eq!(focus["unsaved"], json!([]));
    assert_eq!(focus["playing"], false);

    // The agent writes with its own tools, on the disk.
    let path = game.path().join(SCENE);
    let script = fs::read_to_string(&path).expect("the script");
    let first = script
        .find("The post office on Lantern Hill")
        .expect("its first line");
    let (before, after) = script.split_at(first);
    fs::write(&path, format!("{before}{LINE}\n\n{after}")).expect("written");
    let checked = client.call("scene_validate", json!({ "scene": "ch01_post_office" }));
    assert_eq!(checked["errors"], 0, "{checked}");

    // Studio may have seen it by itself already.
    client.call("studio_reload", json!({}));
    let read = client.call("scene_read", json!({ "scene": "ch01_post_office" }));
    let line = before.lines().count() + 1;
    let beats = read["labels"][0]["beats"].as_array().expect("beats");
    assert!(beats.iter().any(|beat| beat["line"] == line), "{read}");
    let place = client.call(
        "studio_jump_to",
        json!({ "scene": "ch01_post_office", "line": line }),
    );
    assert_eq!(place["line"], line, "{place}");
    let focus = client.call("studio_get_focus", json!({}));
    assert_eq!(focus["place"]["line"], line, "{focus}");

    let (words, stage) = (picture(&mut client, "words"), picture(&mut client, "stage"));
    assert_eq!(stage, (1280, 720));
    let window = picture(&mut client, "window");
    assert!(
        window.0 > words.0 && window.1 > words.1,
        "{window:?} {words:?}"
    );

    // It leaves nothing behind that says it is there.
    assert!(studio.close(), "Studio did not close");
    assert!(!game.path().join(".cache/studio-ipc.json").exists());
    assert!(wait(|| client.tools().len() == OFFLINE.len()));
}

/// Has the server take a picture, and returns its size. It is in the folder for
/// temporary files afterwards, to be looked at.
fn picture(client: &mut Client, show: &str) -> (u32, u32) {
    let answer = client.ask(
        "tools/call",
        json!({ "name": "studio_capture_stage", "arguments": { "show": show } }),
    );
    let result = &answer["result"];
    assert_eq!(result["isError"], false, "{answer}");
    let picture = result["content"][0]["data"].as_str().expect("a picture");
    let picture = STANDARD.decode(picture).expect("Base64");
    fs::write(
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{show}.png")),
        &picture,
    )
    .expect("written");
    let mut reader = png::Decoder::new(std::io::Cursor::new(&picture))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    let size = &result["structuredContent"];
    assert_eq!(
        (info.width, info.height),
        (number(&size["width"]), number(&size["height"]))
    );
    assert!(info.width > 200 && info.height > 100, "{info:?}");
    let bytes = info.color_type.samples();
    let mut colors: Vec<_> = pixels.chunks(bytes).collect();
    colors.sort_unstable();
    colors.dedup();
    assert!(colors.len() > 100, "{} colors are no scene", colors.len());
    (info.width, info.height)
}

fn number(value: &Value) -> u32 {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .expect("a size")
}
