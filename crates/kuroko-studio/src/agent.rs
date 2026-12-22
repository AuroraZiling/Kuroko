//! What agents ask of the Studio while it has the game open.
//!
//! The questions come in on threads of their own and are answered by the
//! window, which knows what is on it. Each waits here until then.

use std::{
    collections::HashMap,
    io,
    path::Path,
    sync::{Arc, Mutex, PoisonError, mpsc},
    time::Duration,
};

use kuroko_project::Project;
use kuroko_tools::live::{Ask, Listener, Place};
use serde::Serialize;
use serde_json::{Value, json};

use crate::text::Position;

/// How long the window may take to answer.
const PATIENCE: Duration = Duration::from_secs(15);

/// A question for the window.
#[derive(Debug, Clone, Serialize)]
pub struct Question {
    /// What the answer is given with.
    pub id: u32,
    /// What is asked.
    #[serde(flatten)]
    pub ask: Ask,
}

type Waiting = HashMap<u32, mpsc::Sender<Result<Value, String>>>;

/// The questions that wait for an answer.
#[derive(Default)]
struct Desk {
    last: u32,
    waiting: Waiting,
}

/// The line agents ask on, open until it is dropped.
pub struct Line {
    desk: Arc<Mutex<Desk>>,
    _listener: Listener,
}

impl Line {
    /// Opens the line of the game at `root`; `asked` gets each question.
    pub fn open(root: &Path, asked: impl Fn(Question) + Send + Sync + 'static) -> io::Result<Self> {
        let desk: Arc<Mutex<Desk>> = Arc::default();
        let known = Arc::clone(&desk);
        let listener = Listener::open(root, move |ask| {
            let (say, answer) = mpsc::channel();
            let id = {
                let mut desk = known.lock().unwrap_or_else(PoisonError::into_inner);
                desk.last += 1;
                let id = desk.last;
                desk.waiting.insert(id, say);
                id
            };
            asked(Question { id, ask });
            let answer = answer.recv_timeout(PATIENCE);
            let mut desk = known.lock().unwrap_or_else(PoisonError::into_inner);
            desk.waiting.remove(&id);
            answer.unwrap_or_else(|_| Err("Studio is busy".to_owned()))
        })?;
        Ok(Self {
            desk,
            _listener: listener,
        })
    }

    /// Answers the question `id`, if it still waits.
    pub fn answer(&self, id: u32, answer: Result<Value, String>) {
        let mut desk = self.desk.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(asked) = desk.waiting.remove(&id) {
            let _ = asked.send(answer);
        }
    }
}

/// Where in the script an agent means: a file and a place in it.
pub fn find(project: &Project, place: &Place) -> Result<(String, Position), String> {
    let scene = project
        .scene(&place.scene)
        .or_else(|| project.scene_in(&place.scene))
        .ok_or_else(|| format!("there is no scene `{}`", place.scene))?;
    let at = |offset: usize| Ok((scene.file.clone(), Position::of(&scene.source, offset)));
    if let Some(line) = place.line {
        let lines = scene.source.lines().count();
        return match line as usize {
            line if (1..=lines).contains(&line) => {
                let position = Position {
                    line: line - 1,
                    column: 0,
                };
                Ok((scene.file.clone(), position))
            }
            _ => Err(format!("`{}` has {lines} lines", scene.file)),
        };
    }
    let mut beats = scene.beats().iter().flat_map(|label| &label.beats);
    if let Some(id) = &place.beat {
        let beat = beats.find(|beat| beat.id.as_ref() == Some(id));
        let beat = beat.ok_or_else(|| format!("`{}` has no beat `{id}`", scene.id))?;
        return at(beat.span.start);
    }
    if let Some(id) = &place.label {
        let label = scene.label(id);
        let label = label.ok_or_else(|| format!("`{}` has no label `{id}`", scene.id))?;
        let beats = scene.label_beats(id);
        let first = beats.and_then(|beats| beats.beats.first());
        return at(first.map_or(label.span.start, |beat| beat.span.start));
    }
    at(beats.next().map_or(0, |beat| beat.span.start))
}

/// What is at a place of a scene's file: the scene, the label, and the beat
/// that the stage shows for it. Lines count from 1.
pub fn describe(project: &Project, file: &str, at: Position) -> Value {
    let Some(scene) = project.scene_in(file) else {
        return Value::Null;
    };
    let anchor = scene.anchor_at(at.offset(&scene.source));
    let beat = anchor.as_ref().and_then(|anchor| {
        let beats = scene.label_beats(&anchor.label)?;
        let beat = beats.beats.get(anchor.ordinal)?;
        Some(json!({
            "line": scene.line_col(beat.span.start).0,
            "kind": beat.kind,
            "id": beat.id,
            "speaker": beat.speaker,
            "text": beat.text,
        }))
    });
    json!({
        "scene": scene.id,
        "title": scene.title(),
        "file": scene.file,
        "line": at.line + 1,
        "label": anchor.map(|anchor| anchor.label),
        "beat": beat,
    })
}

#[cfg(test)]
mod tests {
    use kuroko_project::MemorySource;
    use kuroko_tools::live;

    use super::*;

    fn game() -> Project {
        let source = MemorySource::new()
            .with("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#)
            .with(
                "scenes/a.scene.md",
                "## start\n\nOne.\n\n<!-- @id a_002 -->\n**Rin**: Two.\n\n## end | The end\n\n@bg hill\n\nThree.\n\n@ending x\n",
            );
        Project::load(&source).expect("a game").project
    }

    #[test]
    fn a_place_is_found_by_what_an_agent_knows() {
        let project = game();
        let line = |place: Place| {
            let (file, at) = find(&project, &place)?;
            assert_eq!(file, "scenes/a.scene.md");
            let beat = &describe(&project, &file, at)["beat"];
            Ok::<_, String>(beat["text"].as_str().unwrap_or_default().to_owned())
        };
        let place = |change: fn(&mut Place)| {
            let mut place = Place {
                scene: "a".to_owned(),
                ..Place::default()
            };
            change(&mut place);
            place
        };
        assert_eq!(line(place(|_| {})).as_deref(), Ok("One."));
        assert_eq!(line(place(|p| p.line = Some(6))).as_deref(), Ok("Two."));
        let beat = place(|p| p.beat = Some("a_002".to_owned()));
        assert_eq!(line(beat).as_deref(), Ok("Two."));
        let label = place(|p| p.label = Some("end".to_owned()));
        assert_eq!(line(label).as_deref(), Ok("Three."));
        for wrong in [
            place(|p| p.scene = "b".to_owned()),
            place(|p| p.line = Some(0)),
            place(|p| p.line = Some(99)),
            place(|p| p.beat = Some("a_009".to_owned())),
            place(|p| p.label = Some("middle".to_owned())),
        ] {
            assert!(line(wrong).is_err());
        }
    }

    #[test]
    fn a_question_waits_for_the_window() {
        let folder = crate::workspace::tests::Folder::new("agent");
        let (say, asked) = mpsc::channel();
        let line = Line::open(&folder.0, move |question| {
            say.send(question).expect("the test listens");
        });
        let line = line.expect("it opens");
        let studio = live::find(&folder.0).expect("it is found");
        let agent = std::thread::spawn(move || live::ask(&studio, Ask::Focus));
        let question = asked.recv().expect("a question");
        assert_eq!(
            serde_json::to_value(&question).expect("JSON"),
            json!({ "id": 1, "ask": "focus" })
        );
        line.answer(question.id, Ok(json!({ "scene": "a" })));
        line.answer(question.id, Ok(json!("too late")));
        let answer = agent.join().expect("it ends").expect("an answer");
        assert_eq!(answer, json!({ "scene": "a" }));
    }
}
