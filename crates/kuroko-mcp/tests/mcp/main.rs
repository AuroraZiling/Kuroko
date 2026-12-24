//! Speaks to the server as an agent's client does: over its stdin and stdout.

mod game;
mod live;
mod protocol;
mod studio;

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use kuroko_tools::init::Template;
use serde_json::{Value, json};
use tempfile::TempDir;

/// A running server and the client at its other end.
pub(crate) struct Client {
    server: Child,
    input: Option<ChildStdin>,
    output: Receiver<Value>,
    next: u32,
}

impl Client {
    /// Starts the server of the game in `dir`.
    pub(crate) fn new(dir: &Path) -> Self {
        let mut server = Command::new(env!("CARGO_BIN_EXE_kuroko-mcp"))
            .arg(dir)
            .env("PATH", "")
            .env_remove("KUROKO_NSH")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the server starts");
        let input = server.stdin.take();
        let lines = BufReader::new(server.stdout.take().expect("its output")).lines();
        let (say, output) = mpsc::channel();
        thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                let message = serde_json::from_str(&line).expect("a line is a message");
                if say.send(message).is_err() {
                    break;
                }
            }
        });
        Self {
            server,
            input,
            output,
            next: 0,
        }
    }

    pub(crate) fn send(&mut self, message: &Value) {
        let input = self.input.as_mut().expect("it is open");
        writeln!(input, "{message}").expect("the server reads");
    }

    /// The next message, if one comes soon.
    pub(crate) fn hear(&self) -> Option<Value> {
        self.output.recv_timeout(Duration::from_secs(20)).ok()
    }

    /// Asks as clients of 2026-07-28 do.
    pub(crate) fn ask(&mut self, method: &str, mut params: Value) -> Value {
        self.next += 1;
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let answer = self.hear().expect("an answer");
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// Calls a tool; what it found.
    pub(crate) fn call(&mut self, name: &str, arguments: Value) -> Value {
        let answer = self.ask(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = &answer["result"];
        assert_eq!(result["isError"], false, "{answer}");
        result["structuredContent"].clone()
    }

    /// Calls a tool that cannot do it; why.
    pub(crate) fn refused(&mut self, name: &str, arguments: Value) -> String {
        let answer = self.ask(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        assert_eq!(answer["result"]["isError"], true, "{answer}");
        let error = &answer["result"]["structuredContent"]["error"];
        error.as_str().expect("a reason").to_owned()
    }

    /// The names of the tools there are.
    pub(crate) fn tools(&mut self) -> Vec<String> {
        let answer = self.ask("tools/list", json!({}));
        let tools = answer["result"]["tools"].as_array().expect("tools");
        let names = tools.iter().map(|tool| tool["name"].as_str());
        names.map(|name| name.expect("a name").to_owned()).collect()
    }

    /// Closes the server's input; whether it ends by itself.
    pub(crate) fn close(mut self) -> bool {
        self.input = None;
        for _ in 0..100 {
            if let Some(status) = self.server.try_wait().expect("it can be asked") {
                return status.success();
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// A folder with the starter game.
pub(crate) fn starter() -> TempDir {
    let dir = tempfile::tempdir().expect("a folder");
    kuroko_tools::init::run(dir.path(), Template::Starter, None, None).expect("a new game");
    dir
}
