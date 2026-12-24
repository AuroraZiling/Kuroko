//! The line between an agent's tools and the Studio that has the game open.
//!
//! Studio listens on a named pipe (a socket on systems other than Windows)
//! and writes where to `.cache/studio-ipc.json` in the game's folder. Whoever
//! can read that file may ask: it holds a token that is made anew each time.
//! A connection carries one question and one answer, each a line of JSON.

use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};
use kuroko_project::{Project, Scene};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cache;

/// The file in `.cache` that says where Studio listens.
pub const FILE: &str = "studio-ipc.json";

/// The version of what is said on the line.
const VERSION: u32 = 1;

/// The longest question, in bytes.
const LONGEST: u64 = 64 * 1024;

/// How long an answer may take.
const PATIENCE: Duration = Duration::from_secs(20);

/// Where Studio listens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    /// The version of what is said.
    pub version: u32,
    /// Studio's process.
    pub pid: u32,
    /// The pipe's name, or the socket's path.
    pub address: String,
    /// What a question has to carry.
    pub token: String,
}

/// What Studio can be asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Ask {
    /// What its user is looking at.
    Focus,
    /// To go to a place of the script, on the page and on the stage.
    Jump(Place),
    /// For a picture.
    Capture {
        /// Of what.
        #[serde(default)]
        show: Show,
        /// How many pixels wide the stage alone is drawn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<u32>,
    },
    /// To read the files again now.
    Reload,
}

/// What a picture shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    /// The stage alone, drawn for the picture, whatever is on the screen.
    #[default]
    Stage,
    /// The stage in Studio's window, with the words and choices on it.
    Words,
    /// All of Studio's window.
    Window,
}

/// A place in the script.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// The scene's id.
    pub scene: String,
    /// A label of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// A line of its file, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// The frozen id of a beat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<String>,
}

impl Place {
    /// The scene and where in its source it is: a line, else a beat, else the
    /// first beat of a label, else the scene's.
    pub fn find<'a>(&self, project: &'a Project) -> Result<(&'a Scene, usize), String> {
        let scene = project
            .scene(&self.scene)
            .or_else(|| project.scene_in(&self.scene))
            .ok_or_else(|| format!("there is no scene `{}`", self.scene))?;
        if let Some(line) = self.line {
            let mut lines = scene.source.split_inclusive('\n');
            let count = lines.clone().count();
            let before = line as usize;
            if !(1..=count).contains(&before) {
                return Err(format!("`{}` has {count} lines", scene.file));
            }
            return Ok((scene, lines.by_ref().take(before - 1).map(str::len).sum()));
        }
        let mut beats = scene.beats().iter().flat_map(|label| &label.beats);
        if let Some(id) = &self.beat {
            let beat = beats.find(|beat| beat.id.as_ref() == Some(id));
            let beat = beat.ok_or_else(|| format!("`{}` has no beat `{id}`", scene.id))?;
            return Ok((scene, beat.span.start));
        }
        if let Some(id) = &self.label {
            let label = scene.label(id);
            let label = label.ok_or_else(|| format!("`{}` has no label `{id}`", scene.id))?;
            let beats = scene.label_beats(id);
            let first = beats.and_then(|beats| beats.beats.first());
            return Ok((
                scene,
                first.map_or(label.span.start, |beat| beat.span.start),
            ));
        }
        Ok((scene, beats.next().map_or(0, |beat| beat.span.start)))
    }
}

#[derive(Serialize, Deserialize)]
struct Question {
    token: String,
    #[serde(flatten)]
    ask: Ask,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Answer {
    Ok(Value),
    Error(String),
}

/// Where the Studio that has the game at `root` open listens, if one has.
pub fn find(root: &Path) -> Option<Endpoint> {
    let file = root.join(cache::CACHE).join(FILE);
    let endpoint: Endpoint = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    // A Studio that did not close properly leaves the file behind.
    (endpoint.version == VERSION && connect(&endpoint).is_ok()).then_some(endpoint)
}

/// Asks the Studio at `endpoint`.
pub fn ask(endpoint: &Endpoint, ask: Ask) -> anyhow::Result<Value> {
    let question = Question {
        token: endpoint.token.clone(),
        ask,
    };
    let mut question = serde_json::to_string(&question)?;
    question.push('\n');
    let mut stream = connect(endpoint)?;
    let (say, heard) = mpsc::channel();
    // Pipes have no timeouts, so the wait is on another thread.
    thread::spawn(move || {
        let mut exchange = || -> io::Result<String> {
            stream.write_all(question.as_bytes())?;
            let mut answer = String::new();
            BufReader::new(&mut stream).read_line(&mut answer)?;
            Ok(answer)
        };
        let _ = say.send(exchange());
    });
    let Ok(answer) = heard.recv_timeout(PATIENCE) else {
        anyhow::bail!("Studio does not answer");
    };
    match serde_json::from_str(&answer?)? {
        Answer::Ok(value) => Ok(value),
        Answer::Error(message) => Err(anyhow::anyhow!(message)),
    }
}

fn connect(endpoint: &Endpoint) -> io::Result<Stream> {
    Stream::connect(name(&endpoint.address)?)
}

#[cfg(windows)]
fn name(address: &str) -> io::Result<Name<'_>> {
    address.to_ns_name::<interprocess::local_socket::GenericNamespaced>()
}

#[cfg(not(windows))]
fn name(address: &str) -> io::Result<Name<'_>> {
    address.to_fs_name::<interprocess::local_socket::GenericFilePath>()
}

/// An address nothing else has.
fn address(random: &str) -> String {
    let name = format!("kuroko-studio-{random}");
    match cfg!(windows) {
        true => name,
        // The path of a socket is short, unlike that of many a game.
        false => std::env::temp_dir()
            .join(format!("{name}.sock"))
            .to_string_lossy()
            .into_owned(),
    }
}

fn random() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Studio's end of the line, open until it is dropped.
pub struct Listener {
    endpoint: Endpoint,
    file: PathBuf,
    closing: Arc<AtomicBool>,
}

impl Listener {
    /// Listens for the game at `root`. Every question gets the answer of
    /// `answer`, which is called on a thread of its own.
    pub fn open(
        root: &Path,
        answer: impl Fn(Ask) -> Result<Value, String> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let endpoint = Endpoint {
            version: VERSION,
            pid: std::process::id(),
            address: address(&random()?),
            token: random()?,
        };
        let options = ListenerOptions::new().name(name(&endpoint.address)?);
        let listener = options.create_sync()?;
        let closing = Arc::new(AtomicBool::new(false));
        let (token, closed) = (endpoint.token.clone(), Arc::clone(&closing));
        let answer = Arc::new(answer);
        thread::Builder::new()
            .name("studio-ipc".to_owned())
            .spawn(move || {
                for stream in listener.incoming() {
                    if closed.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let (token, answer) = (token.clone(), Arc::clone(&answer));
                    thread::spawn(move || {
                        let _ = reply(stream, &token, &*answer);
                    });
                }
            })?;
        let file = cache::folder(root)?.join(FILE);
        fs::write(&file, serde_json::to_vec_pretty(&endpoint)?)?;
        restrict(&file)?;
        Ok(Self {
            endpoint,
            file,
            closing,
        })
    }

    /// Where it listens.
    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let written = fs::read(&self.file).ok();
        let written = written.and_then(|text| serde_json::from_slice::<Endpoint>(&text).ok());
        // Another Studio may have opened the game since.
        if written.as_ref() == Some(&self.endpoint) {
            let _ = fs::remove_file(&self.file);
        }
        self.closing.store(true, Ordering::Release);
        // The listener looks at that when somebody comes.
        let _ = connect(&self.endpoint);
    }
}

/// Leaves the file to its owner. On Windows it has the rights of the game's
/// folder.
fn restrict(file: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
    }
    let _ = file;
    Ok(())
}

fn reply(
    mut stream: Stream,
    token: &str,
    answer: &(impl Fn(Ask) -> Result<Value, String> + ?Sized),
) -> io::Result<()> {
    let mut question = String::new();
    BufReader::new((&mut stream).take(LONGEST)).read_line(&mut question)?;
    // `find` only looks whether somebody is there.
    if question.is_empty() {
        return Ok(());
    }
    let answer = match serde_json::from_str::<Question>(&question) {
        Ok(question) if question.token == token => match answer(question.ask) {
            Ok(value) => Answer::Ok(value),
            Err(message) => Answer::Error(message),
        },
        Ok(_) => Answer::Error("this is not the token of studio-ipc.json".to_owned()),
        Err(error) => Answer::Error(format!("the question cannot be read: {error}")),
    };
    let mut answer = serde_json::to_string(&answer)?;
    answer.push('\n');
    stream.write_all(answer.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_question_gets_its_answer() {
        let game = tempfile::tempdir().expect("a folder");
        assert_eq!(find(game.path()), None);
        let listener = Listener::open(game.path(), |ask| match ask {
            Ask::Jump(place) => Ok(json!({ "scene": place.scene, "line": place.line })),
            Ask::Focus => Ok(json!("人物")),
            _ => Err("not now".to_owned()),
        });
        let listener = listener.expect("it listens");
        let studio = find(game.path()).expect("it is found");
        assert_eq!(&studio, listener.endpoint());
        let place = Place {
            scene: "a".to_owned(),
            line: Some(3),
            ..Place::default()
        };
        let jumped = ask(&studio, Ask::Jump(place)).expect("an answer");
        assert_eq!(jumped, json!({ "scene": "a", "line": 3 }));
        assert_eq!(ask(&studio, Ask::Focus).expect("an answer"), "人物");
        let bare = serde_json::from_str::<Ask>(r#"{ "ask": "capture" }"#);
        let capture = bare.expect("a question without what may be left out");
        assert_eq!(
            capture,
            Ask::Capture {
                show: Show::Stage,
                width: None
            }
        );
        let refused = ask(&studio, capture).expect_err("a refusal");
        assert_eq!(refused.to_string(), "not now");
        let stranger = Endpoint {
            token: "guessed".to_owned(),
            ..studio.clone()
        };
        assert!(ask(&stranger, Ask::Focus).is_err());
        drop(listener);
        assert_eq!(find(game.path()), None);
        assert!(!game.path().join(".cache").join(FILE).exists());
        assert!(ask(&studio, Ask::Focus).is_err());
    }

    #[test]
    fn a_game_belongs_to_the_studio_that_opened_it_last() {
        let game = tempfile::tempdir().expect("a folder");
        let listen = |name: &'static str| Listener::open(game.path(), move |_| Ok(json!(name)));
        let first = listen("first").expect("it listens");
        let second = listen("second").expect("it listens");
        drop(first);
        let studio = find(game.path()).expect("the second is still there");
        assert_eq!(ask(&studio, Ask::Focus).expect("an answer"), "second");
        drop(second);
        // What a Studio that crashed leaves behind is nobody.
        let file = game.path().join(".cache").join(FILE);
        fs::write(file, serde_json::to_vec(&studio).expect("JSON")).expect("written");
        assert_eq!(find(game.path()), None);
    }
}
