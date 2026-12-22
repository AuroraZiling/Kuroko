use kuroko_vm::{AudioCommand, Beat, Interrupt, StageCue, TextMark, TextMarkKind};

use crate::started;

const SCENE: &str = "@bg roof transition=fade_black(1s) wait\n@bgm theme\n@se door\n@show rin\n**Rin**: A{w}b{w=0.5}{do: @show rin/shy at=left wait; @se slap}c{do: @camera zoom=2; @se slap}.\n\nNext.\n";

fn sounds(audio: &[AudioCommand]) -> Vec<&str> {
    let name = |command: &AudioCommand| match command {
        AudioCommand::PlayBgm { .. } => "bgm",
        AudioCommand::PlaySe { .. } => "se",
        AudioCommand::PlayVoice { .. } => "voice",
        AudioCommand::Advance => "advance",
        AudioCommand::StopVoice { .. } => "stop voice",
        _ => "other",
    };
    audio.iter().map(name).collect()
}

#[test]
fn a_line_has_marks_and_cues_at_their_characters() {
    let (mut vm, transition) = started(SCENE);
    let Beat::Line(line) = &transition.view.beat else {
        panic!()
    };
    assert_eq!(line.runs.len(), 1);
    assert_eq!(line.runs[0].text, "Abc.");
    let mark = |at, kind| TextMark { at, kind };
    assert_eq!(
        line.marks,
        [
            mark(1, TextMarkKind::Pause { ms: None }),
            mark(2, TextMarkKind::Pause { ms: Some(500) }),
            mark(2, TextMarkKind::Cue),
            mark(3, TextMarkKind::Cue),
        ]
    );
    // The staging before the line, played in order.
    let first = vm.next_frame().unwrap();
    assert_eq!((first.hold_ms, first.snapshot.characters.len()), (1000, 0));
    let second = vm.next_frame().unwrap();
    assert_eq!(second.snapshot.characters[0].expression, "normal");
    assert_eq!(vm.next_frame(), None);
    assert!(!vm.is_settled());
    // Then the cues, as the text gets there.
    let cue = vm.next_cue().unwrap();
    assert_eq!(
        (cue.snapshot.characters[0].expression.as_str(), cue.hold_ms),
        ("shy", 0)
    );
    assert_eq!(sounds(&cue.audio), ["se"]);
    let cue = vm.next_cue().unwrap();
    assert_eq!(cue.cues, [StageCue::Camera { duration_ms: 600 }]);
    assert_eq!(cue.snapshot, vm.snapshot());
    vm.finish_beat();
    assert_eq!(vm.interrupt(), Interrupt::Settled);
}

#[test]
fn an_interrupt_snaps_what_is_left() {
    let (mut vm, _) = started(SCENE);
    vm.next_frame().unwrap();
    let Interrupt::Snapped(frame) = vm.interrupt() else {
        panic!()
    };
    assert_eq!(frame.snapshot, vm.snapshot());
    assert_eq!(frame.snapshot.camera.zoom, 2.0);
    assert!(frame.cues.is_empty());
    // The two slaps are one sound now.
    assert_eq!(sounds(&frame.audio), ["bgm", "se", "se"]);
    assert_eq!(vm.interrupt(), Interrupt::Settled);
    assert_eq!((vm.next_frame(), vm.next_cue()), (None, None));
    // Interrupting did not advance.
    let transition = vm.step_advance().unwrap();
    assert_eq!(sounds(&transition.frames[0].audio), ["advance"]);
}

#[test]
fn interrupting_anywhere_settles_on_the_same_stage() {
    let settled = started(SCENE).0.snapshot();
    for frames in 0..=2 {
        for cues in 0..=2 {
            let (mut vm, _) = started(SCENE);
            (0..frames).for_each(|_| drop(vm.next_frame()));
            (0..cues).for_each(|_| drop(vm.next_cue()));
            let Interrupt::Snapped(frame) = vm.interrupt() else {
                panic!()
            };
            assert_eq!(frame.snapshot, settled);
        }
    }
}

#[test]
fn skipping_leaves_sounds_out_but_not_music() {
    let (mut vm, _) = started(SCENE);
    vm.next_frame().unwrap();
    assert_eq!(sounds(&vm.skip().audio), ["bgm"]);
    assert!(vm.is_settled());
}

#[test]
fn advancing_early_does_not_lose_the_music() {
    let (mut vm, _) = started(SCENE);
    vm.next_frame().unwrap();
    let transition = vm.step_advance().unwrap();
    assert_eq!(sounds(&transition.frames[0].audio), ["bgm", "advance"]);
}

#[test]
fn locked_pauses_only_end_by_themselves() {
    let (mut vm, transition) = started("@wait 1.5s lock\nOne.\n\n@wait 1s\nTwo.\n");
    let Beat::Wait(wait) = &transition.view.beat else {
        panic!()
    };
    assert_eq!((wait.duration_ms, wait.locked), (1500, true));
    vm.next_frame().unwrap();
    assert_eq!(vm.interrupt(), Interrupt::Locked);
    vm.finish_beat();
    assert_eq!(vm.interrupt(), Interrupt::Settled);
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    vm.next_frame().unwrap();
    assert!(matches!(vm.interrupt(), Interrupt::Snapped(_)));
    assert!(vm.is_settled());
}

#[test]
fn staging_before_a_locked_pause_can_be_cut_short() {
    let (mut vm, _) = started("@bg roof wait\n@wait 1s lock\nOne.\n");
    vm.next_frame().unwrap();
    assert!(matches!(vm.interrupt(), Interrupt::Snapped(_)));
    assert!(!vm.is_settled());
    assert_eq!(vm.interrupt(), Interrupt::Locked);
    // Holding the skip key gets past it.
    vm.skip();
    assert!(vm.is_settled());
}

#[test]
fn styled_text() {
    let (_, transition) = started(
        "Plain {speed=0.5}slow {color=#ff0000}red{/color}{/speed}{size=2}{shake}{wave}x{/wave}{/shake}{/size}{ruby:漢字|かんじ}{nw}\n",
    );
    let Beat::Line(line) = &transition.view.beat else {
        panic!()
    };
    assert!(line.auto_advance);
    let texts: Vec<_> = line.runs.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(texts, ["Plain ", "slow ", "red", "x", "漢字"]);
    assert_eq!(
        (line.runs[2].speed, line.runs[2].color.as_deref()),
        (0.5, Some("#ff0000"))
    );
    assert!(line.runs[3].shake && line.runs[3].wave && line.runs[3].size == 2.0);
    assert_eq!(line.runs[4].ruby.as_deref(), Some("かんじ"));
    // Defaults stay out of the JSON the UI reads.
    assert_eq!(
        serde_json::to_string(&line.runs[0]).unwrap(),
        r#"{"text":"Plain "}"#
    );
}

#[test]
fn videos_that_play_once_are_beats() {
    let (mut vm, transition) = started("@video op skippable=false\n@video snow loop=true\nOne.\n");
    let Beat::Video(video) = &transition.view.beat else {
        panic!()
    };
    assert_eq!(
        (video.key.as_str(), &video.path, video.skippable),
        ("op", &None, false)
    );
    vm.next_frame().unwrap();
    assert_eq!(vm.interrupt(), Interrupt::Locked);
    let transition = vm.step_advance().unwrap();
    assert_eq!(
        transition.frames[0].snapshot.video.as_ref().unwrap().key,
        "snow"
    );
}
