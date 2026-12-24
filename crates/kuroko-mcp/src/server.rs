//! The protocol: requests in, answers and notifications out.

use std::{
    collections::HashSet,
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Map, Value, json};

use crate::{
    game, language, studio,
    tool::{Answer, Tool},
};

/// The versions that name themselves in every request.
const MODERN: [&str; 1] = ["2026-07-28"];

/// The versions that open with a handshake, newest first.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the protocol calls its own fields.
const PREFIX: &str = "io.modelcontextprotocol/";

/// How often to look whether Studio came or went.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How long calls may take that were made just before the client left.
const LAST_CALLS: Duration = Duration::from_secs(2);

const INSTRUCTIONS: &str = "Tools for one visual novel made with Kuroko: a folder of text files \
that you edit yourself. Read `project_overview` first. After an edit, `scene_validate` finds \
mistakes and `playtest_run` plays the story. While Kuroko Studio has the game open there are \
`studio_*` tools too: go to what you wrote with `studio_jump_to` and look at it with \
`studio_capture_stage`.";

/// A refused request, by the codes of JSON-RPC and MCP.
struct Refusal {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl Refusal {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    fn params(message: impl Into<String>) -> Self {
        Self::new(-32602, message)
    }
}

/// How a client talks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Era {
    /// After a handshake.
    Legacy,
    /// With its version in every request.
    Modern,
}

/// What the client wants to hear, and what it no longer waits for.
#[derive(Default)]
struct Client {
    /// It did the handshake, and hears of every change.
    greeted: bool,
    /// The requests that stay open to hear of new tools.
    listening: Vec<Value>,
    /// The requests being worked on.
    running: HashSet<String>,
}

/// The server of one game for one client.
pub struct Server {
    shared: Arc<Shared>,
}

struct Shared {
    game: PathBuf,
    out: Mutex<Box<dyn Write + Send>>,
    client: Mutex<Client>,
}

impl Server {
    /// Serves the game in `folder`, and writes to `out`.
    pub fn new(folder: PathBuf, out: impl Write + Send + 'static) -> Self {
        Self {
            shared: Arc::new(Shared {
                game: folder,
                out: Mutex::new(Box::new(out)),
                client: Mutex::default(),
            }),
        }
    }

    /// Answers what comes in on `input` until it ends.
    pub fn run(&self, input: impl BufRead) -> io::Result<()> {
        let shared = Arc::downgrade(&self.shared);
        let game = self.shared.game.clone();
        let mut open = studio::is_open(&game);
        thread::spawn(move || {
            loop {
                thread::sleep(LOOK_EVERY);
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                let now = studio::is_open(&game);
                if now != open {
                    open = now;
                    shared.tools_changed();
                }
            }
        });
        for line in input.lines() {
            let line = line?;
            if !line.trim().is_empty() {
                self.hear(&line);
            }
        }
        // What was asked last may still be on its way.
        let ended = Instant::now();
        while !self.shared.client().running.is_empty() && ended.elapsed() < LAST_CALLS {
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    fn hear(&self, line: &str) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            let refusal = Refusal::new(-32700, "this is not JSON");
            return self.shared.answer(&Value::Null, Err(refusal), Era::Legacy);
        };
        // Batches were in one version of the protocol.
        match message {
            Value::Array(messages) => messages.into_iter().for_each(|m| self.take(m)),
            message => self.take(message),
        }
    }

    fn take(&self, mut message: Value) {
        if !message.is_object() {
            let refusal = Refusal::new(-32600, "this is not a request");
            return self.shared.answer(&Value::Null, Err(refusal), Era::Legacy);
        }
        let method = message["method"].as_str().map(str::to_owned);
        let params = message["params"].take();
        let id = message.get("id").cloned();
        let (Some(method), Some(id)) = (method.clone(), id) else {
            return match method {
                Some(method) => self.shared.note(&method, &params),
                None => {
                    let refusal = Refusal::new(-32600, "this is not a request");
                    self.shared
                        .answer(&message["id"], Err(refusal), Era::Legacy);
                }
            };
        };
        let version = params["_meta"][format!("{PREFIX}protocolVersion")].as_str();
        let era = if version.is_some() {
            Era::Modern
        } else {
            Era::Legacy
        };
        if let Some(version) = version
            && !MODERN.contains(&version)
        {
            let refusal = Refusal {
                data: Some(json!({ "supported": MODERN, "requested": version })),
                ..Refusal::new(-32022, "Unsupported protocol version")
            };
            return self.shared.answer(&id, Err(refusal), era);
        }
        let shared = Arc::clone(&self.shared);
        if method != "tools/call" {
            return shared.serve(&id, &method, &params, era);
        }
        // A long playtest does not keep the client from asking for more.
        shared.client().running.insert(id.to_string());
        thread::spawn(move || {
            let answer = shared.call(&params);
            let waits = shared.client().running.contains(&id.to_string());
            if waits {
                shared.answer(&id, answer, era);
            }
            shared.client().running.remove(&id.to_string());
        });
    }
}

impl Shared {
    fn client(&self) -> MutexGuard<'_, Client> {
        self.client.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, message: &Value) {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        // A client that is gone also ends the input.
        let _ = writeln!(out, "{message}").and_then(|()| out.flush());
    }

    fn answer(&self, id: &Value, result: Result<Value, Refusal>, era: Era) {
        let mut answer = json!({ "jsonrpc": "2.0", "id": id });
        match result {
            Ok(mut result) => {
                if era == Era::Modern {
                    result["resultType"] = json!("complete");
                    result["_meta"][format!("{PREFIX}serverInfo")] = info();
                }
                answer["result"] = result;
            }
            Err(refusal) => {
                answer["error"] = json!({ "code": refusal.code, "message": refusal.message });
                if let Some(data) = refusal.data {
                    answer["error"]["data"] = data;
                }
            }
        }
        self.send(&answer);
    }

    /// Something the client says without waiting for an answer.
    fn note(&self, method: &str, params: &Value) {
        let mut client = self.client();
        match method {
            "notifications/initialized" => client.greeted = true,
            "notifications/cancelled" => {
                let id = &params["requestId"];
                client.running.remove(&id.to_string());
                client.listening.retain(|listening| listening != id);
            }
            _ => {}
        }
    }

    fn serve(&self, id: &Value, method: &str, params: &Value, era: Era) {
        let result = match (method, era) {
            ("initialize", Era::Legacy) => Ok(initialize(params)),
            ("ping", Era::Legacy) => Ok(json!({})),
            ("server/discover", Era::Modern) => Ok(cached(
                json!({
                    "supportedVersions": MODERN,
                    "capabilities": capabilities(),
                    "instructions": INSTRUCTIONS,
                }),
                Duration::from_secs(3600),
            )),
            ("subscriptions/listen", Era::Modern) => return self.listen(id, params),
            ("tools/list", _) => {
                let tools: Vec<Value> = self.tools().iter().map(Tool::describe).collect();
                let listed = json!({ "tools": tools });
                Ok(match era {
                    // Studio may open at any time.
                    Era::Modern => cached(listed, LOOK_EVERY),
                    Era::Legacy => listed,
                })
            }
            _ => Err(Refusal::new(-32601, format!("there is no `{method}`"))),
        };
        self.answer(id, result, era);
    }

    /// Keeps a request open for news.
    fn listen(&self, id: &Value, params: &Value) {
        let wanted = params["notifications"]["toolsListChanged"] == json!(true);
        let mut agreed = Map::new();
        if wanted {
            agreed.insert("toolsListChanged".to_owned(), json!(true));
        }
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/subscriptions/acknowledged",
            "params": { "_meta": subscription(id), "notifications": agreed },
        }));
        if wanted {
            self.client().listening.push(id.clone());
        }
    }

    fn tools_changed(&self) {
        let (greeted, listening) = {
            let client = self.client();
            (client.greeted, client.listening.clone())
        };
        let method = "notifications/tools/list_changed";
        if greeted {
            self.send(&json!({ "jsonrpc": "2.0", "method": method }));
        }
        for id in listening {
            let params = json!({ "_meta": subscription(&id) });
            self.send(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
        }
    }

    /// The tools there are now.
    fn tools(&self) -> Vec<Tool> {
        let mut tools = game::tools();
        tools.extend(language::tools());
        if studio::is_open(&self.game) {
            tools.extend(studio::tools());
        }
        tools
    }

    fn call(&self, params: &Value) -> Result<Value, Refusal> {
        let Some(name) = params["name"].as_str() else {
            return Err(Refusal::params("which tool to call is missing"));
        };
        // A tool of a Studio that was closed says so itself.
        let tools = game::tools().into_iter().chain(language::tools());
        let mut tools = tools.chain(studio::tools());
        let Some(tool) = tools.find(|tool| tool.name == name) else {
            return Err(Refusal::params(format!("there is no tool `{name}`")));
        };
        let arguments = match &params["arguments"] {
            Value::Null => json!({}),
            arguments => arguments.clone(),
        };
        let answer = tool.call(&self.game, arguments);
        Ok(answer
            .unwrap_or_else(|error| Answer::refusal(&error))
            .into_json())
    }
}

fn info() -> Value {
    json!({ "name": "kuroko", "title": "Kuroko", "version": env!("CARGO_PKG_VERSION") })
}

fn capabilities() -> Value {
    json!({ "tools": { "listChanged": true } })
}

fn initialize(params: &Value) -> Value {
    let asked = params["protocolVersion"].as_str();
    let version = asked.filter(|version| LEGACY.contains(version));
    json!({
        "protocolVersion": version.unwrap_or(LEGACY[0]),
        "capabilities": capabilities(),
        "serverInfo": info(),
        "instructions": INSTRUCTIONS,
    })
}

/// A result that clients may keep for `time`. It says something about this
/// computer, so nobody in between keeps it.
fn cached(mut result: Value, time: Duration) -> Value {
    result["ttlMs"] = json!(time.as_millis() as u64);
    result["cacheScope"] = json!("private");
    result
}

fn subscription(id: &Value) -> Value {
    json!({ format!("{PREFIX}subscriptionId"): id })
}
