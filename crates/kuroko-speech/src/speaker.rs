//! The thread that speaks.

use std::{
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use thiserror::Error;

use crate::voice::{Manner, Voice, pick};

/// How often the thread looks whether a text was said to its end.
const LOOK: Duration = Duration::from_millis(40);

/// Why nothing can be read aloud.
#[derive(Debug, Error)]
pub enum SpeechError {
    /// The system has no voice for programs.
    #[error("this system has no voice: {0}")]
    System(String),
    /// There is no thread for it.
    #[error("no thread for the voice: {0}")]
    Thread(#[from] std::io::Error),
}

/// What a system speaks with.
pub(crate) trait Engine {
    fn voices(&self) -> Vec<Voice>;
    /// The [`Voice::id`] of the one it uses by itself.
    fn own(&self) -> Option<String>;
    /// Begins to say a text, once nothing else is being said: `speed` is a
    /// multiple of the usual, and `volume` goes from 0 to 1.
    fn start(
        &mut self,
        text: &str,
        voice: Option<&Voice>,
        speed: f32,
        volume: f32,
    ) -> Result<(), SpeechError>;
    fn speaks(&mut self) -> bool;
    fn stop(&mut self);
}

enum Command {
    Say(String, Manner, mpsc::Sender<()>),
    Stop,
}

/// Reads texts aloud, one at a time, until it is dropped.
#[derive(Debug)]
pub struct Speaker {
    commands: mpsc::Sender<Command>,
    voices: Arc<[Voice]>,
}

/// A text that is being said.
#[derive(Debug)]
pub struct Said(mpsc::Receiver<()>);

impl Said {
    /// Waits until it was said to its end, or was cut.
    pub fn wait(&self) {
        // Nothing is ever sent: who speaks lets go of its end.
        let _ = self.0.recv();
    }
}

impl Speaker {
    /// Opens the voice of the system.
    pub fn open() -> Result<Self, SpeechError> {
        #[cfg(any(windows, target_os = "macos"))]
        return Self::with(crate::system::System::open);
        #[cfg(target_os = "linux")]
        return Self::with(crate::spd::Spd::open);
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        Err(SpeechError::System("not on this device".to_owned()))
    }

    /// Runs what `open` gives on a thread of its own: a voice is tied to one.
    #[cfg_attr(
        not(any(windows, target_os = "macos", target_os = "linux", test)),
        expect(dead_code, reason = "there is no voice to run")
    )]
    fn with<E: Engine>(
        open: impl FnOnce() -> Result<E, SpeechError> + Send + 'static,
    ) -> Result<Self, SpeechError> {
        let (commands, todo) = mpsc::channel();
        let (ready, opened) = mpsc::channel();
        thread::Builder::new()
            .name("kuroko-speech".to_owned())
            .spawn(move || match open() {
                Ok(engine) => {
                    let voices: Arc<[Voice]> = engine.voices().into();
                    let _ = ready.send(Ok(Arc::clone(&voices)));
                    run(engine, &voices, &todo);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            })?;
        let gone = |_| SpeechError::System("the thread ended".to_owned());
        let voices = opened.recv().map_err(gone)??;
        Ok(Self { commands, voices })
    }

    /// The voices there are.
    pub fn voices(&self) -> &[Voice] {
        &self.voices
    }

    /// Says a text at once: what is being said is cut.
    pub fn say(&self, text: &str, manner: Manner) -> Said {
        let (over, said) = mpsc::channel();
        let _ = self
            .commands
            .send(Command::Say(text.to_owned(), manner, over));
        Said(said)
    }

    /// Cuts what is being said.
    pub fn stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }
}

fn run(mut engine: impl Engine, voices: &[Voice], todo: &mpsc::Receiver<Command>) {
    let own = engine.own();
    let mut saying: Option<mpsc::Sender<()>> = None;
    loop {
        let next = if saying.is_some() {
            match todo.recv_timeout(LOOK) {
                Ok(next) => Some(next),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            let Ok(next) = todo.recv() else { break };
            Some(next)
        };
        let Some(next) = next else {
            if !engine.speaks() {
                saying = None;
            }
            continue;
        };
        // Of several at once only the last is worth beginning.
        let last = todo.try_iter().last().unwrap_or(next);
        if let Some(over) = saying.take() {
            engine.stop();
            // Whoever waits hears of the end once nothing is said any more.
            drop(over);
        }
        let Command::Say(text, manner, over) = last else {
            continue;
        };
        let voice = pick(voices, own.as_deref(), &manner);
        let (speed, volume) = (manner.speed.clamp(0.5, 3.0), manner.volume.clamp(0.0, 1.0));
        match engine.start(&text, voice, speed, volume) {
            Ok(()) => saying = Some(over),
            // It may have begun before it failed.
            Err(_) => engine.stop(),
        }
    }
    engine.stop();
}

#[cfg(test)]
mod tests {
    use std::{sync::Mutex, time::Instant};

    use super::*;

    /// Takes 5 ms for each letter.
    struct Slow {
        log: Arc<Mutex<Vec<String>>>,
        until: Option<Instant>,
    }

    impl Engine for Slow {
        fn voices(&self) -> Vec<Voice> {
            vec![Voice {
                id: "one".to_owned(),
                name: "One".to_owned(),
                language: "en".to_owned(),
            }]
        }
        fn own(&self) -> Option<String> {
            Some("one".to_owned())
        }
        fn start(
            &mut self,
            text: &str,
            voice: Option<&Voice>,
            speed: f32,
            _: f32,
        ) -> Result<(), SpeechError> {
            assert!(self.until.is_none(), "one at a time");
            if text.is_empty() {
                return Err(SpeechError::System("nothing to say".to_owned()));
            }
            let voice = voice.map_or("nobody", |voice| &voice.id);
            self.log
                .lock()
                .unwrap()
                .push(format!("{voice} {speed}: {text}"));
            self.until = Some(Instant::now() + Duration::from_millis(5) * text.len() as u32);
            Ok(())
        }
        fn speaks(&mut self) -> bool {
            if self.until.is_some_and(|until| Instant::now() >= until) {
                self.until = None;
            }
            self.until.is_some()
        }
        fn stop(&mut self) {
            if self.until.take().is_some() {
                self.log.lock().unwrap().push("cut".to_owned());
            }
        }
    }

    #[test]
    fn one_text_is_said_at_a_time_and_whoever_waits_hears_of_its_end() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&log);
        let speaker = Speaker::with(move || Ok(Slow { log, until: None })).unwrap();
        assert_eq!(speaker.voices().len(), 1);
        let manner = |language: &str, speed| Manner {
            language: language.to_owned(),
            voice: None,
            speed,
            volume: 1.0,
        };
        // Until this much was heard, however busy the computer is.
        let hears = |lines: usize| {
            let start = Instant::now();
            while heard.lock().unwrap().len() < lines {
                assert!(start.elapsed() < Duration::from_secs(20), "it never spoke");
                thread::sleep(Duration::from_millis(1));
            }
        };
        speaker.say("To the end.", manner("en-US", 1.0)).wait();
        let long = speaker.say(&"On and on. ".repeat(500), manner("en", 9.0));
        hears(2);
        // A text that cannot be said ends at once.
        speaker.say("", manner("en", 1.0)).wait();
        long.wait();
        let french = speaker.say(&"Bonjour ".repeat(500), manner("fr", 0.1));
        hears(4);
        speaker.stop();
        french.wait();
        let log = heard.lock().unwrap();
        assert_eq!(log.len(), 5);
        assert_eq!(log[0], "one 1: To the end.");
        assert!(log[1].starts_with("one 3: On and on."));
        assert_eq!([&log[2], &log[4]], ["cut", "cut"]);
        assert!(log[3].starts_with("nobody 0.5: Bonjour"));
    }
}
