use std::{
    collections::HashMap,
    convert::Infallible,
    sync::{Arc, Mutex},
    time::Duration,
};

use kira::backend::{Backend, Renderer};
use kuroko_audio::{
    Audio, AudioBusConfig, AudioCommand, AudioEvent, NativeOutput, Op, Output, OutputError,
    SoundFile, SoundId, SoundSource, Tone,
};
use kuroko_vm::NextBgm;

use crate::{bgm, voice};

pub(crate) const RATE: u32 = 8000;
/// A callback of 10 ms, as sound devices ask for.
pub(crate) const BLOCK: usize = 80;

/// A sound device whose sound can be looked at.
pub(crate) struct Memory(pub(crate) Option<Renderer>);

impl Backend for Memory {
    type Settings = ();
    type Error = Infallible;

    fn setup((): (), _: usize) -> Result<(Self, u32), Infallible> {
        Ok((Self(None), RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), Infallible> {
        self.0 = Some(renderer);
        Ok(())
    }
}

type Native = NativeOutput<Memory>;

/// Time for the threads that decode, which are ahead by two seconds then. On a
/// busy computer they have to wait for their turn, as the threads that begin
/// here do.
pub(crate) fn decode() {
    for _ in 0..16 {
        let turn = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(1)));
        turn.join().unwrap();
    }
}

/// The left channel of the next `ms` milliseconds.
fn render(output: &mut Native, ms: usize) -> Vec<f32> {
    let both = render_both(output, ms);
    both.into_iter().step_by(2).collect()
}

/// Both channels of the next `ms` milliseconds, one after the other.
fn render_both(output: &mut Native, ms: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for block in 1..=ms / 10 {
        if block % 50 == 0 {
            decode();
        }
        // Streams are decoded on threads of their own, which wait 1 ms when
        // they are ahead. A real device takes 10 ms for a block.
        std::thread::sleep(Duration::from_micros(500));
        let renderer = output.backend_mut().0.as_mut().unwrap();
        renderer.on_start_processing();
        let mut block = [0.0; BLOCK * 2];
        renderer.process(&mut block, 2);
        out.extend(block);
    }
    out
}

/// A 16-bit WAV file at the rate of the device, so nothing is resampled.
pub(crate) fn wav(samples: impl IntoIterator<Item = f32>) -> Arc<[u8]> {
    let data: Vec<u8> = samples
        .into_iter()
        .flat_map(|sample| ((sample * 32767.0).round() as i16).to_le_bytes())
        .collect();
    let mut file = b"RIFF".to_vec();
    file.extend((36 + data.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    file.into()
}

/// A steady level, whose rendered samples are the gain.
fn level(value: f32, ms: usize) -> Arc<[u8]> {
    wav(std::iter::repeat_n(value, ms * RATE as usize / 1000))
}

fn output(files: impl IntoIterator<Item = (&'static str, Arc<[u8]>)>) -> Native {
    let files: HashMap<_, _> = files.into_iter().collect();
    let source: SoundSource = Box::new(move |path| match files.get(path) {
        Some(bytes) => Ok(SoundFile::Bytes(Arc::clone(bytes))),
        None => Err(std::io::ErrorKind::NotFound.into()),
    });
    NativeOutput::with_backend(source, ()).unwrap()
}

/// Runs commands on the output through a mixer.
struct Player {
    mixer: kuroko_audio::Mixer,
    output: Native,
}

impl Player {
    fn new(output: Native, config: AudioBusConfig) -> Self {
        let mixer = kuroko_audio::Mixer::new(config);
        let mut player = Self { mixer, output };
        let buses = player.mixer.buses();
        player.apply(&buses);
        player
    }

    fn apply(&mut self, ops: &[Op]) {
        for op in ops {
            self.output.run(op).unwrap();
        }
    }

    fn run(&mut self, command: &AudioCommand) {
        let ops = self.mixer.run(command);
        self.apply(&ops);
        if matches!(ops.first(), Some(Op::Start { .. }) | Some(Op::Stop { .. })) {
            decode();
        }
    }
}

#[track_caller]
fn near(value: f32, expected: f32) {
    assert!((value - expected).abs() < 0.01, "{value} is not {expected}");
}

#[test]
fn an_intro_plays_once_and_its_loop_repeats_to_the_sample() {
    // Every sample tells its position.
    let length = 1000;
    let samples = move |i: usize| (i + 1) as f32 / 2000.0;
    let mut output = output([("a", wav((0..length).map(samples)))]);
    let (start, end) = (250, 750);
    let command = AudioCommand::PlayBgm {
        key: "a".to_owned(),
        path: Some("a".to_owned()),
        fade_ms: 0,
        volume: 1.0,
        loop_start: Some(start as f64 / f64::from(RATE)),
        loop_end: Some(end as f64 / f64::from(RATE)),
        tone: Tone::default(),
        next: None,
    };
    let ops = kuroko_audio::Mixer::new(AudioBusConfig::default()).run(&command);
    output.run(&ops[0]).unwrap();
    decode();
    let rendered = render(&mut output, 500);
    let first = rendered.iter().position(|sample| *sample != 0.0).unwrap();
    let position = |i: usize| {
        if i < end {
            i
        } else {
            start + (i - end) % (end - start)
        }
    };
    for (i, sample) in rendered[first..].iter().enumerate() {
        let expected = samples(position(i));
        assert!(
            (sample - expected).abs() < 1e-4,
            "sample {i}: {sample} is not {expected}"
        );
    }
    assert!(rendered.len() - first > 3 * (end - start));
    assert_eq!(output.finished(), []);
}

/// Music that goes on to other music.
fn queued(key: &str, next: Option<&str>, loop_start: f64) -> AudioCommand {
    let mut command = bgm(key, 0);
    if let AudioCommand::PlayBgm {
        next: following,
        loop_start: start,
        ..
    } = &mut command
    {
        *start = Some(loop_start);
        *following = next.map(|next| NextBgm {
            key: next.to_owned(),
            path: Some(next.to_owned()),
        });
    }
    command
}

#[test]
fn what_follows_begins_at_the_very_next_sample() {
    // The first goes from 0 to 0.4, the second from 0.5 to 0.9.
    let length = 1003;
    let ramp = |from: f32| wav((0..length).map(move |i| from + 0.4 * (i + 1) as f32 / 1003.0));
    let files = output([("a", ramp(0.0)), ("b", ramp(0.5))]);
    let mut player = Player::new(files, AudioBusConfig::default());
    player.run(&queued("a", Some("b"), 0.05));
    let rendered = render(&mut player.output, 400);
    let first = rendered.iter().position(|sample| *sample != 0.0).unwrap();
    let at = |i: usize| rendered[first + i];
    near(at(length - 1), 0.4);
    near(at(length), 0.5);
    // The loop is of the one that follows.
    near(at(2 * length - 1), 0.9);
    near(at(2 * length), 0.5 + 0.4 * 400.0 / 1003.0);
    let finished = player.output.finished();
    assert_eq!(finished, [SoundId(1)]);
    player.mixer.finished(SoundId(1));
    player.run(&AudioCommand::StopBgm { fade_ms: 0 });
    near(*render(&mut player.output, 50).last().unwrap(), 0.0);
}

#[test]
fn music_that_repeats_can_be_followed_after_all() {
    let files = output([("a", level(0.2, 200)), ("b", level(0.6, 200))]);
    let mut player = Player::new(files, AudioBusConfig::default());
    player.run(&bgm("a", 0));
    near(*render(&mut player.output, 500).last().unwrap(), 0.2);
    player.run(&queued("a", Some("b"), 0.0));
    // Up to two seconds of it are decoded by now.
    let rendered = render(&mut player.output, 2600);
    near(rendered[20], 0.2);
    near(*rendered.last().unwrap(), 0.6);
    // It was not to follow, so the first one ends alone.
    let files = output([("a", level(0.2, 200)), ("b", level(0.6, 200))]);
    let mut player = Player::new(files, AudioBusConfig::default());
    player.run(&queued("a", Some("b"), 0.0));
    player.run(&bgm("a", 0));
    let rendered = render(&mut player.output, 700);
    let other = rendered[100..].iter().enumerate();
    let other: Vec<_> = other
        .filter(|(_, sample)| (*sample - 0.2).abs() > 0.01)
        .collect();
    assert!(
        other.is_empty(),
        "{} {:?}",
        other.len(),
        &other[..8.min(other.len())]
    );
}

#[test]
fn a_sound_has_a_side_and_can_be_dull() {
    let toned = |pan: Option<f64>, lowpass: Option<f64>| {
        let mut command = bgm("a", 0);
        if let AudioCommand::PlayBgm { tone, .. } = &mut command {
            *tone = Tone { pan, lowpass };
        }
        command
    };
    let mut player = Player::new(output([("a", level(0.2, 1000))]), AudioBusConfig::default());
    player.run(&toned(Some(-1.0), None));
    let both = render_both(&mut player.output, 100);
    // Nothing gets lost: the left side has what the right one had.
    let [left, right] = both[both.len() - 2..] else {
        panic!("two channels");
    };
    near(left, 0.4);
    near(right, 0.0);

    // As high as it gets at this rate, and next to nothing of it is left.
    let buzz = wav((0..8000).map(|i| if i % 2 == 0 { 0.5 } else { -0.5 }));
    let mut player = Player::new(output([("a", buzz)]), AudioBusConfig::default());
    player.run(&bgm("a", 0));
    let loudest = |rendered: &[f32]| {
        let last = &rendered[rendered.len() - 100..];
        last.iter()
            .fold(0.0f32, |loudest, sample| loudest.max(sample.abs()))
    };
    near(loudest(&render(&mut player.output, 100)), 0.5);
    player.run(&toned(None, Some(300.0)));
    assert!(loudest(&render(&mut player.output, 100)) < 0.05);
    player.run(&bgm("a", 0));
    near(loudest(&render(&mut player.output, 100)), 0.5);
}

#[test]
fn a_voice_says_how_loud_it_is() {
    let samples = (0..4000).map(|i| if i < 2000 { 0.0 } else { 0.05 });
    let mut player = Player::new(output([("v", wav(samples))]), AudioBusConfig::default());
    player.run(&voice("v"));
    render(&mut player.output, 150);
    assert_eq!(player.output.level(SoundId(1)), 0.0);
    render(&mut player.output, 200);
    // A quiet recording opens a mouth as wide as a loud one.
    assert!(player.output.level(SoundId(1)) > 0.9);
    assert_eq!(player.output.level(SoundId(7)), 0.0);
}

#[test]
fn a_loop_that_does_not_fit_the_file_is_all_of_it() {
    for (loop_start, loop_end) in [(None, None), (None, Some(9.0)), (Some(5.0), None)] {
        let mut player = Player::new(output([("a", level(0.5, 100))]), AudioBusConfig::default());
        player.run(&AudioCommand::PlayBgm {
            key: "a".to_owned(),
            path: Some("a".to_owned()),
            fade_ms: 0,
            volume: 1.0,
            loop_start,
            loop_end,
            tone: Tone::default(),
            next: None,
        });
        let rendered = render(&mut player.output, 500);
        assert!(
            rendered[100..]
                .iter()
                .all(|sample| (sample - 0.5).abs() < 0.01)
        );
    }
}

#[test]
fn a_crossfade_keeps_the_level() {
    let files = [("a", level(0.5, 2000)), ("b", level(0.5, 2000))];
    let mut player = Player::new(output(files), AudioBusConfig::default());
    player.run(&bgm("a", 0));
    render(&mut player.output, 50);
    player.run(&bgm("b", 400));
    let rendered = render(&mut player.output, 600);
    // Linear ramps of equal signals add up to the same level all the way.
    assert!(
        rendered.iter().all(|sample| (sample - 0.5).abs() < 0.02),
        "{rendered:?}"
    );
    assert_eq!(
        player.output.finished(),
        [],
        "a stopped sound reports nothing"
    );
    player.run(&AudioCommand::StopBgm { fade_ms: 200 });
    let rendered = render(&mut player.output, 300);
    near(rendered[RATE as usize / 10], 0.25);
    near(rendered[2000], 0.0);
}

#[test]
fn a_fade_in_rises_evenly() {
    let mut player = Player::new(output([("a", level(0.8, 1000))]), AudioBusConfig::default());
    player.run(&bgm("a", 400));
    let rendered = render(&mut player.output, 500);
    for (ms, expected) in [(100, 0.2), (200, 0.4), (300, 0.6), (450, 0.8)] {
        near(rendered[ms * RATE as usize / 1000], expected);
    }
}

#[test]
fn music_ducks_under_a_voice_and_comes_back() {
    let files = [("a", level(0.5, 3000)), ("v", level(0.0, 400))];
    let config = AudioBusConfig {
        ducking_db: -20.0,
        ..AudioBusConfig::default()
    };
    let output = output(files);
    let mut player = Player::new(output, config);
    player.run(&bgm("a", 0));
    near(*render(&mut player.output, 100).last().unwrap(), 0.5);
    player.run(&voice("v"));
    let during = render(&mut player.output, 300);
    let at = |rendered: &[f32], ms: usize| rendered[ms * RATE as usize / 1000];
    near(at(&during, 75), 0.275);
    near(at(&during, 200), 0.05);
    render(&mut player.output, 200);
    let finished = player.output.finished();
    assert_eq!(finished, [SoundId(2)]);
    let ops = player.mixer.finished(finished[0]);
    player.apply(&ops);
    let ended = AudioEvent::VoiceEnded {
        key: "v".to_owned(),
    };
    assert_eq!(player.mixer.take_events(), [ended]);
    let after = render(&mut player.output, 700);
    near(at(&after, 250), 0.275);
    near(at(&after, 600), 0.5);
}

#[test]
fn volumes_multiply_and_change_smoothly() {
    let config = AudioBusConfig {
        master: 0.5,
        ..AudioBusConfig::default()
    };
    let mut player = Player::new(output([("a", level(0.8, 1000))]), config.clone());
    player.run(&bgm("a", 0));
    // A slider at one half is a quarter of the amplitude.
    near(*render(&mut player.output, 50).last().unwrap(), 0.2);
    let ops = player.mixer.configure(AudioBusConfig {
        master: 1.0,
        ..config
    });
    player.apply(&ops);
    let rendered = render(&mut player.output, 100);
    let step = rendered.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    assert!(step.fold(0.0, f32::max) < 0.01);
    near(*rendered.last().unwrap(), 0.8);
}

#[test]
fn effects_overlap_and_end_by_themselves() {
    let mut player = Player::new(output([("s", level(0.2, 100))]), AudioBusConfig::default());
    let bell = AudioCommand::PlaySe {
        key: "s".to_owned(),
        path: Some("s".to_owned()),
        volume: 1.0,
        rate: 1.0,
        tone: Tone::default(),
        repeat: None,
    };
    for _ in 0..3 {
        player.run(&bell);
    }
    near(render(&mut player.output, 50)[300], 0.6);
    render(&mut player.output, 100);
    assert_eq!(player.output.finished(), [1, 2, 3].map(SoundId));
}

#[test]
fn faulty_files_are_errors_of_the_sound_alone() {
    let mut output = output([("text", b"no sound at all".as_slice().into())]);
    let mut start = |path: &str| {
        let ops = kuroko_audio::Mixer::new(AudioBusConfig::default()).run(&bgm(path, 0));
        output.run(&ops[0])
    };
    assert!(matches!(start("missing"), Err(OutputError::Read { .. })));
    assert!(matches!(start("text"), Err(OutputError::Decode { .. })));
}

/// Sounds read ahead play from memory; the others are let go.
#[test]
fn the_next_sounds_are_read_ahead() {
    let disk = Arc::new(Mutex::new(HashMap::from([
        ("a".to_owned(), level(0.5, 100)),
        ("b".to_owned(), level(0.5, 100)),
        ("last".to_owned(), level(0.5, 100)),
    ])));
    // Each file can be read once.
    let source: SoundSource = {
        let disk = Arc::clone(&disk);
        Box::new(move |path| match disk.lock().unwrap().remove(path) {
            Some(bytes) => Ok(SoundFile::Bytes(bytes)),
            None => Err(std::io::ErrorKind::NotFound.into()),
        })
    };
    let mut output = NativeOutput::<Memory>::with_backend(source, ()).unwrap();
    let paths = |paths: &[&str]| {
        paths
            .iter()
            .map(|path| (*path).to_owned())
            .collect::<Vec<_>>()
    };
    output.preload(&paths(&["a", "b", "missing", "last"]));
    // They are read in order.
    for _ in 0..500 {
        if disk.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(disk.lock().unwrap().is_empty());
    let start = |output: &mut Native, path: &str| {
        let ops = kuroko_audio::Mixer::new(AudioBusConfig::default()).run(&bgm(path, 0));
        output.run(&ops[0])
    };
    assert!(start(&mut output, "a").is_ok());
    assert!(start(&mut output, "missing").is_err());
    output.preload(&paths(&["a"]));
    assert!(start(&mut output, "a").is_ok());
    assert!(start(&mut output, "b").is_err());
}

/// The way games use it. Whether this machine has a sound device or not, the
/// voice reports its end.
#[test]
fn the_real_device_or_none() {
    let files: SoundSource = Box::new(|_| Ok(SoundFile::Bytes(level(0.0, 100))));
    let config = AudioBusConfig::default();
    let mut audio = match NativeOutput::new(files) {
        Ok(output) => Audio::new(output, config),
        Err(_) => Audio::new(kuroko_audio::SilentOutput, config),
    };
    audio.run(&[bgm("a", 100), voice("v")]);
    let ended = AudioEvent::VoiceEnded {
        key: "v".to_owned(),
    };
    let mut events = Vec::new();
    for _ in 0..200 {
        events.extend(audio.poll());
        if !events.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(events, [ended]);
}

/// Windows moves no folder with an open file in it, and an update moves the
/// folders of the game while its music plays.
#[test]
fn the_folder_of_playing_music_can_be_moved() {
    let place = tempfile::tempdir().unwrap();
    let (old, new) = (place.path().join("game"), place.path().join("moved"));
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("theme.wav"), level(0.5, 3000)).unwrap();
    let source = kuroko_audio::folder(&old);
    let output = NativeOutput::<Memory>::with_backend(source, ()).unwrap();
    let mut player = Player::new(output, AudioBusConfig::default());
    player.run(&bgm("theme.wav", 0));
    let before = render(&mut player.output, 100);
    std::fs::rename(&old, &new).unwrap();
    decode();
    let after = render(&mut player.output, 2000);
    assert!(before.last().unwrap().abs() > 0.1);
    near(*after.last().unwrap(), *before.last().unwrap());
}

#[test]
fn a_file_says_how_long_it_is() {
    let sounds = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/starter-game/assets"
    );
    let file = |name: &str| std::path::Path::new(sounds).join(name);
    let door = kuroko_audio::length(&file("audio/se/door.ogg")).expect("a sound");
    assert!(door > Duration::from_millis(50) && door < Duration::from_secs(10));
    assert_eq!(kuroko_audio::length(&file("bg/hill.png")), None);
    assert_eq!(kuroko_audio::length(&file("audio/se/gone.ogg")), None);
}
