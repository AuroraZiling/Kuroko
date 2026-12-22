use std::path::Path;

use kuroko_audio::{AudioBusConfig, AudioCommand, AudioEvent, Bus, Mixer, Op, SoundId};
use serde::{Deserialize, Serialize};

use crate::{bgm, voice};

/// One case of the file both state machines are tested with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Case {
    name: String,
    config: AudioBusConfig,
    /// The gains of the buses at first.
    #[serde(default)]
    buses: Vec<Op>,
    steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Step {
    #[serde(flatten)]
    input: Input,
    /// What the output does next.
    #[serde(default)]
    ops: Vec<Op>,
    #[serde(default)]
    events: Vec<AudioEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Input {
    Run(AudioCommand),
    Configure(AudioBusConfig),
    Finished(SoundId),
}

/// The commands of `packages/kuroko-web-audio/conformance.json` give the
/// operations written there, which the web's state machine is held to as well.
/// `KUROKO_BLESS=1` writes them anew.
#[test]
fn conforms_to_the_shared_cases() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/kuroko-web-audio/conformance.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let cases: Vec<Case> = serde_json::from_str(&text).unwrap();
    let played: Vec<Case> = cases.iter().map(play).collect();
    if std::env::var_os("KUROKO_BLESS").is_some() {
        let text = serde_json::to_string_pretty(&played).unwrap();
        std::fs::write(&file, text + "\n").unwrap();
        return;
    }
    for (case, played) in cases.iter().zip(&played) {
        assert_eq!(case, played, "{}", case.name);
    }
}

fn play(case: &Case) -> Case {
    let mut mixer = Mixer::new(case.config.clone());
    let buses = mixer.buses();
    let step = |step: &Step| {
        let ops = match &step.input {
            Input::Run(command) => mixer.run(command),
            Input::Configure(config) => mixer.configure(config.clone()),
            Input::Finished(id) => mixer.finished(*id),
        };
        Step {
            input: step.input.clone(),
            ops,
            events: mixer.take_events(),
        }
    };
    Case {
        name: case.name.clone(),
        config: case.config.clone(),
        steps: case.steps.iter().map(step).collect(),
        buses,
    }
}

#[test]
fn a_crossfade_starts_and_stops_over_the_same_time() {
    let mut mixer = Mixer::new(AudioBusConfig::default());
    mixer.run(&bgm("a", 0));
    let ops = mixer.run(&bgm("b", 500));
    assert_eq!(
        ops[0],
        Op::Stop {
            id: SoundId(1),
            fade_ms: 500
        }
    );
    assert!(matches!(&ops[1], Op::Start { id: SoundId(2), fade_ms: 500, path, .. } if path == "b"));
}

#[test]
fn ducking_lasts_from_the_first_voice_to_the_last() {
    let config = AudioBusConfig {
        ducking_db: -20.0,
        ..AudioBusConfig::default()
    };
    let mut mixer = Mixer::new(config);
    let gains = |ops: &[Op]| -> Vec<(Bus, f64)> {
        let gain = |op: &Op| match op {
            Op::Bus { bus, gain, .. } => Some((*bus, *gain)),
            _ => None,
        };
        ops.iter().filter_map(gain).collect()
    };
    let down = [(Bus::Bgm, 0.1), (Bus::Bgs, 0.1)];
    assert_eq!(gains(&mixer.run(&voice("v1"))), down);
    assert_eq!(gains(&mixer.run(&voice("v2"))), []);
    assert!(mixer.voice_playing());
    let up = [(Bus::Bgm, 1.0), (Bus::Bgs, 1.0)];
    assert_eq!(gains(&mixer.finished(SoundId(2))), up);
    let ended = AudioEvent::VoiceEnded {
        key: "v2".to_owned(),
    };
    assert_eq!(mixer.take_events(), [ended]);
    assert_eq!(mixer.take_events(), []);
}
