//! The voice of the system the tests run on, without a sound.

use std::time::{Duration, Instant};

use kuroko_speech::{Manner, Speaker};

#[test]
#[ignore = "needs a system with a voice"]
fn the_system_speaks_to_the_end_and_can_be_cut() {
    let speaker = Speaker::open().unwrap();
    for voice in speaker.voices() {
        println!("{} ({})", voice.name, voice.language);
    }
    let manner = |speed| Manner {
        language: "en".to_owned(),
        voice: None,
        speed,
        volume: 0.0,
    };
    let took = |text: &str, speed| {
        let start = Instant::now();
        speaker.say(text, manner(speed)).wait();
        start.elapsed()
    };
    const TEXT: &str = "One sentence that takes a while to say.";
    let (usual, fast) = (took(TEXT, 1.0), took(TEXT, 2.0));
    println!("usual {usual:?}, fast {fast:?}");
    assert!(usual > Duration::from_secs(1));
    assert!(fast < usual);
    let start = Instant::now();
    let long = speaker.say(&TEXT.repeat(10), manner(1.0));
    std::thread::sleep(Duration::from_millis(700));
    speaker.stop();
    long.wait();
    assert!(start.elapsed() < Duration::from_secs(4));
}
