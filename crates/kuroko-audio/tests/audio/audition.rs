use std::sync::Arc;

use kuroko_audio::{Audition, Repeat, SoundFile};

use crate::native::{BLOCK, Memory, RATE, decode, wav};

type Heard = Audition<Memory>;

fn audition() -> Heard {
    Audition::with_backend(()).unwrap()
}

/// A second of each of these levels, one after the other.
fn steps(levels: &[f32]) -> SoundFile {
    let samples = levels
        .iter()
        .flat_map(|level| std::iter::repeat_n(*level, RATE as usize));
    SoundFile::Bytes(wav(samples))
}

/// The left channel of the next `ms` milliseconds.
fn render(audition: &mut Heard, ms: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for block in 0..ms / 10 {
        if block % 50 == 0 {
            decode();
        }
        std::thread::sleep(std::time::Duration::from_micros(300));
        let renderer = audition.backend_mut().0.as_mut().unwrap();
        renderer.on_start_processing();
        let mut block = [0.0; BLOCK * 2];
        renderer.process(&mut block, 2);
        out.extend(block.into_iter().step_by(2));
    }
    out
}

fn near(heard: &[f32], level: f32) -> bool {
    heard.iter().all(|sample| (sample - level).abs() < 0.02)
}

#[test]
fn a_sound_waits_goes_on_and_ends_where_it_is_told() {
    let mut audition = audition();
    let length = audition.play("a.wav", steps(&[0.2, 0.4, 0.6]), Repeat::Once);
    assert!((length.unwrap() - 3.0).abs() < 0.01);
    assert!(near(&render(&mut audition, 500)[800..], 0.2));

    audition.pause();
    render(&mut audition, 100);
    assert!(near(&render(&mut audition, 300), 0.0));
    let place = audition.place().unwrap();
    assert!(place.paused && place.position < 0.7, "{place:?}");

    // Another place, while it waits: it is heard from there.
    audition.seek(2.2);
    audition.resume();
    render(&mut audition, 200);
    assert!(near(&render(&mut audition, 100), 0.6));
    let place = audition.place().unwrap();
    assert!(
        !place.paused && (2.3..2.8).contains(&place.position),
        "{place:?}"
    );

    render(&mut audition, 900);
    assert_eq!(audition.place(), None);
}

#[test]
fn a_part_repeats_and_the_seam_can_be_heard() {
    let mut audition = audition();
    let part = Repeat::Loop {
        start: 1.0,
        end: Some(2.0),
    };
    audition
        .play("a.wav", steps(&[0.2, 0.4, 0.6]), part)
        .unwrap();
    // The intro, then the part again and again: never what is behind its end.
    render(&mut audition, 1100);
    assert!(near(&render(&mut audition, 2500), 0.4));
    audition.seek(1.9);
    render(&mut audition, 300);
    assert!((1.0..1.6).contains(&audition.place().unwrap().position));

    // It goes to its end once it is not to repeat any more.
    audition.set_repeat(Repeat::Once);
    audition.seek(2.5);
    render(&mut audition, 900);
    assert_eq!(audition.place(), None);
}

#[test]
fn another_takes_its_place_and_what_was_stopped_is_silent() {
    let mut audition = audition();
    audition
        .play("a.wav", steps(&[0.2; 3]), Repeat::Once)
        .unwrap();
    render(&mut audition, 200);
    audition.play("b.wav", steps(&[0.5]), Repeat::Once).unwrap();
    render(&mut audition, 200);
    assert!(near(&render(&mut audition, 200), 0.5));
    audition.set_volume(0.5);
    render(&mut audition, 100);
    assert!(near(&render(&mut audition, 100), 0.25));
    audition.stop();
    render(&mut audition, 100);
    assert!(near(&render(&mut audition, 100), 0.0));
    assert_eq!(audition.place(), None);

    let gone = SoundFile::Path("no such file".into());
    assert!(audition.play("c.wav", gone, Repeat::Once).is_err());
    let none = SoundFile::Bytes(Arc::from(*b"no sound"));
    assert!(audition.play("d.wav", none, Repeat::Once).is_err());
    assert_eq!(audition.place(), None);
}

/// Music of the starter game, whose loop ends where the file does.
#[test]
fn a_piece_goes_from_its_very_end_to_where_its_loop_begins() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../templates/starter-game");
    let file = SoundFile::Path(format!("{root}/assets/audio/bgm/evening.ogg").into());
    let mut audition = audition();
    let part = Repeat::Loop {
        start: 28.5714,
        end: Some(51.4286),
    };
    let length = audition.play("evening.ogg", file, part).unwrap();
    assert!((length - 51.43).abs() < 0.05, "{length}");
    audition.seek(50.4);
    render(&mut audition, 300);
    let place = audition.place().unwrap();
    assert!((50.4..51.0).contains(&place.position), "{place:?}");
    let heard = render(&mut audition, 1700);
    let place = audition.place().unwrap();
    assert!((28.5..30.0).contains(&place.position), "{place:?}");
    // Nothing is missing between the end and the start.
    let silent = heard.windows(400).any(|part| near(part, 0.0));
    assert!(!silent, "it was silent at the seam");
}
