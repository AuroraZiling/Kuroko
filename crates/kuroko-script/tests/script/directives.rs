use kuroko_script::{
    ast::{
        Animation, AssignOp, BlockKind, Directive, Look, ModeChange, Placement, Slot, StopTarget,
        Subject, Tone,
    },
    format_directive, format_expr,
};

use crate::{blocks, directive, problem};

fn animation(name: &str, duration_ms: impl Into<Option<u32>>) -> Option<Animation> {
    Some(Animation {
        name: name.to_owned(),
        mask: None,
        duration_ms: duration_ms.into(),
    })
}

#[test]
fn a_rule_follows_a_picture() {
    let transition = |source| match directive(source) {
        Directive::Bg { transition, .. } | Directive::Cg { transition, .. } => transition,
        other => panic!("{other:?}"),
    };
    let rule = |mask: &str, duration_ms| {
        Some(Animation {
            name: "rule".into(),
            mask: Some(mask.into()),
            duration_ms,
        })
    };
    assert_eq!(
        transition(r#"@bg roof "Dusk" transition=rule("masks/clock.png", 0.8s) wait"#),
        rule("masks/clock.png", Some(800))
    );
    assert_eq!(
        transition(r#"@cg kiss transition=rule("clock")"#),
        rule("clock", None)
    );

    for (source, message) in [
        ("@bg roof transition=rule", "needs a picture"),
        ("@bg roof transition=rule(0.8s)", "needs a picture"),
        (r#"@bg roof transition=rule("clock" 1s)"#, "needs a picture"),
        (
            r#"@bg roof transition=rule("../clock")"#,
            "not a valid asset key",
        ),
        (r#"@bg roof transition=rule("clock", soon)"#, "soon"),
        (r#"@show rin enter=rule("clock")"#, "unknown enter"),
    ] {
        let found = problem(source);
        assert!(found.contains(message), "{source}: {found}");
    }
}

#[test]
fn bg_takes_a_description_a_transition_and_wait() {
    assert_eq!(
        directive(r#"@bg misty_shrine "Twilight torii gate" transition=dissolve(0.8s) wait"#),
        Directive::Bg {
            key: "misty_shrine".into(),
            description: Some("Twilight torii gate".into()),
            transition: animation("dissolve", 800),
            wait: true,
        }
    );
    assert_eq!(
        directive("@bg school/gate.day"),
        Directive::Bg {
            key: "school/gate.day".into(),
            description: None,
            transition: None,
            wait: false
        }
    );
}

#[test]
fn cg_can_stay_locked() {
    assert_eq!(
        directive("@cg rooftop_kiss transition=fade_white(1200ms) unlock=false"),
        Directive::Cg {
            key: "rooftop_kiss".into(),
            description: None,
            transition: animation("fade_white", 1200),
            unlock: Some(false),
            wait: false,
        }
    );
}

#[test]
fn show_reads_every_option() {
    assert_eq!(
        directive(
            "@show rin/school_shy at=(0.3, 1) scale=1.1 flip=true z=-2 enter=fade(0.3s) wait"
        ),
        Directive::Show {
            character: "rin".into(),
            expression: Some("school_shy".into()),
            outfit: None,
            pose: None,
            at: Some(Placement::Point(0.3, 1.0)),
            scale: Some(1.1),
            flip: Some(true),
            z: Some(-2),
            look: Look::default(),
            enter: animation("fade", 300),
            wait: true,
        }
    );
    let Directive::Show { at, enter, .. } = directive("@show 凛 at=far_left enter=pop") else {
        panic!()
    };
    assert_eq!(at, Some(Placement::Slot(Slot::FarLeft)));
    assert_eq!(enter, animation("pop", None));
}

#[test]
fn show_dresses_a_character() {
    let source = "@show rin/shy outfit=summer_uniform pose=lean at=left";
    let shown = directive(source);
    assert_eq!(format_directive(&shown), source);
    let Directive::Show { outfit, pose, .. } = shown else {
        panic!()
    };
    assert_eq!(outfit.as_deref(), Some("summer_uniform"));
    assert_eq!(pose.as_deref(), Some("lean"));
    assert!(problem("@show rin outfit=a/b").contains("not a valid outfit id"));
    assert!(problem("@show rin outift=casual").contains("did you mean `outfit`?"));
}

#[test]
fn names_can_have_variables_in_them() {
    for line in [
        "@show rin/{{mood}} outfit={{outfit}}_{{season}} pose={{pose.rin}}",
        "@bg street_{{weather}}/{{time}} \"A street\"",
        "@cg {{cg}} transition=rule(\"{{mask}}\", 1s)",
        "@prop {{item}} clear",
        "@bgm {{song}} fade=1s",
        "@bgs air {{wind}}",
        "@se {{sound}}",
        "@voice {{line}}",
        "@video {{opening}}",
    ] {
        assert_eq!(format_directive(&directive(line)), line);
    }
    for (line, message) in [
        ("@show rin/{{ mood }}", "without spaces"),
        ("@bg street_{{weather", "without spaces"),
        ("@bg {{a/b}}", "without spaces"),
        ("@bg {{place}}/../secret", "between folders"),
        ("@show {{who}}", "not a valid character id"),
        ("@bgs {{id}} wind", "expected an ambience id"),
        ("@fx {{effect}}", "not a valid effect id"),
    ] {
        let found = problem(line);
        assert!(found.contains(message), "{line}: {found}");
    }
}

#[test]
fn prop_comes_on_moves_and_leaves() {
    let placed = r#"@prop lantern "A paper lantern" at=(0.4, 0.7) size=0.25 flip=true z=-1 enter=pop(0.2s) duration=0.5s ease=spring wait"#;
    let read = directive(placed);
    assert_eq!(
        read,
        Directive::Prop {
            key: Some("lantern".into()),
            description: Some("A paper lantern".into()),
            at: Some(Placement::Point(0.4, 0.7)),
            size: Some(0.25),
            flip: Some(true),
            z: Some(-1),
            look: Look::default(),
            enter: animation("pop", 200),
            duration_ms: Some(500),
            ease: Some("spring".into()),
            clear: false,
            exit: None,
            wait: true,
        }
    );
    assert_eq!(format_directive(&read), placed);

    let cleared = |source: &str| match directive(source) {
        Directive::Prop {
            key,
            clear: true,
            exit,
            ..
        } => (key, exit),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        cleared("@prop lantern clear exit=slide_down"),
        (Some("lantern".into()), animation("slide_down", None))
    );
    assert_eq!(cleared("@prop all clear"), (None, None));

    for (source, message) in [
        ("@prop", "expected a prop's key"),
        ("@prop all", "@prop all clear"),
        ("@prop lantern clear at=left", "unexpected `at`"),
        ("@prop lantern exit=fade", "unexpected `exit`"),
        ("@prop lantern size=30", "between 0.01 and 3"),
    ] {
        let found = problem(source);
        assert!(found.contains(message), "{source}: {found}");
    }
}

#[test]
fn move_reads_duration_and_ease() {
    assert_eq!(
        directive("@move rin at=right scale=0.9 duration=0.5s ease=ease_in_out wait"),
        Directive::Move {
            character: "rin".into(),
            at: Some(Placement::Slot(Slot::Right)),
            scale: Some(0.9),
            look: Look::default(),
            duration_ms: Some(500),
            ease: Some("ease_in_out".into()),
            wait: true,
        }
    );
}

#[test]
fn a_look_turns_fades_and_colors() {
    for line in [
        "@show rin/shy at=left rotate=-5 opacity=0.5 tint=#ffcc88 blend=screen enter=fade",
        "@move rin rotate=370 opacity=0 tint=none duration=0.5s",
        "@prop lantern size=0.2 opacity=0.8 blend=add",
    ] {
        assert_eq!(format_directive(&directive(line)), line);
    }
    for (line, message) in [
        ("@show rin tint=red", "`#ffcc88`, or `none`"),
        ("@show rin opacity=2", "between 0 and 1"),
        ("@show rin blend=ad", "did you mean `add`?"),
        ("@move rin blend=add", "unexpected `blend`"),
    ] {
        let found = problem(line);
        assert!(found.contains(message), "{line}: {found}");
    }
}

#[test]
fn animations_and_effects_are_on_something() {
    for line in [
        "@animate rin nod wait",
        "@animate prop:lantern swing",
        "@animate camera stop",
        "@fx blur on=rin intensity=0.4",
        "@fx ripple on=prop:lantern clear",
    ] {
        assert_eq!(format_directive(&directive(line)), line);
    }
    let Directive::Animate { on, animation, .. } = directive("@animate prop:lantern stop") else {
        panic!()
    };
    assert_eq!((on, animation), (Subject::Prop("lantern".into()), None));
    for (line, message) in [
        ("@animate rin", "expected an animation, or `stop`"),
        ("@animate lamp:rin nod", "not a valid character id"),
        ("@fx rain on=rin", "for the whole stage"),
        ("@fx blur on=camera", "leave `on=` out"),
    ] {
        let found = problem(line);
        assert!(found.contains(message), "{line}: {found}");
    }
}

#[test]
fn a_sound_has_a_side_and_can_go_on() {
    for line in [
        "@bgm intro next=theme fade=1s pan=-0.3 lowpass=800 loop_start=2",
        "@bgs rain rain_heavy volume=0.5 lowpass=1200",
        "@se door/creak rate=0.8 pan=1 loop fade=0.5s",
    ] {
        assert_eq!(format_directive(&directive(line)), line);
    }
    for (line, message) in [
        ("@se door pan=2", "between -1 and 1"),
        ("@se door fade=1s", "unexpected `fade`"),
        ("@bgm a next=b/../c", "between folders"),
    ] {
        let found = problem(line);
        assert!(found.contains(message), "{line}: {found}");
    }
}

#[test]
fn hide_one_or_all() {
    assert_eq!(
        directive("@hide rin exit=slide_left(0.4s)"),
        Directive::Hide {
            character: Some("rin".into()),
            exit: animation("slide_left", 400),
            wait: false
        }
    );
    assert_eq!(
        directive("@hide all wait"),
        Directive::Hide {
            character: None,
            exit: None,
            wait: true
        }
    );
}

#[test]
fn camera_reads_zoom_pan_roll_shake_and_reset() {
    assert_eq!(
        directive("@camera zoom=1.2 pan=(0.1,-0.05) roll=-4 shake=0.6(0.4s) duration=1s wait"),
        Directive::Camera {
            zoom: Some(1.2),
            pan: Some((0.1, -0.05)),
            roll: Some(-4.0),
            shake: Some((0.6, Some(400))),
            duration_ms: Some(1000),
            reset: false,
            wait: true,
        }
    );
    let Directive::Camera { reset, .. } = directive("@camera reset duration=0.5s") else {
        panic!()
    };
    assert!(reset);
    assert!(problem("@camera wait").contains("changes nothing"));
    assert!(problem("@camera roll=400").contains("roll"));
}

#[test]
fn fx_names_are_checked() {
    assert_eq!(
        directive("@fx sepia intensity=0.6 duration=1s"),
        Directive::Fx {
            effect: "sepia".into(),
            intensity: Some(0.6),
            duration_ms: Some(1000),
            clear: false,
            on: None,
        }
    );
    let Directive::Fx { clear, .. } = directive("@fx rain clear") else {
        panic!()
    };
    assert!(clear);
    // A game may have it: only the check of the project knows.
    let Directive::Fx { effect, .. } = directive("@fx ripple") else {
        panic!()
    };
    assert_eq!(effect, "ripple");
    assert!(problem("@fx rip/ple").contains("not a valid effect id"));
}

#[test]
fn video_reads_skippable_and_loop() {
    assert_eq!(
        directive("@video op skippable=true loop=false"),
        Directive::Video {
            key: "op".into(),
            skippable: Some(true),
            looped: Some(false)
        }
    );
}

#[test]
fn bgm_reads_loop_points() {
    assert_eq!(
        directive("@bgm sunset fade=1.5s volume=0.8 loop_start=12.5 loop_end=96.25"),
        Directive::Bgm {
            key: "sunset".into(),
            next: None,
            fade_ms: Some(1500),
            volume: Some(0.8),
            tone: Tone::default(),
            loop_start: Some(12.5),
            loop_end: Some(96.25),
        }
    );
    assert!(problem("@bgm sunset loop_start=5 loop_end=4").contains("must come after"));
}

#[test]
fn bgs_se_and_voice() {
    assert_eq!(
        directive("@bgs rain rain_heavy fade=2s volume=0.5"),
        Directive::Bgs {
            id: "rain".into(),
            key: "rain_heavy".into(),
            fade_ms: Some(2000),
            volume: Some(0.5),
            tone: Tone::default(),
        }
    );
    assert_eq!(
        directive("@se door/slam volume=1 rate=1.25"),
        Directive::Se {
            key: "door/slam".into(),
            volume: Some(1.0),
            rate: Some(1.25),
            tone: Tone::default(),
            looped: false,
            fade_ms: None,
        }
    );
    assert_eq!(
        directive("@voice rin/001 char=rin"),
        Directive::Voice {
            key: "rin/001".into(),
            character: Some("rin".into())
        }
    );
}

#[test]
fn stop_targets_one_bus_one_loop_or_everything() {
    let target = |source: &str| match directive(source) {
        Directive::Stop { target, .. } => target,
        other => panic!("{other:?}"),
    };
    assert_eq!(target("@stop bgm fade=1s"), StopTarget::Bgm);
    assert_eq!(target("@stop bgs"), StopTarget::Bgs(None));
    assert_eq!(
        target("@stop bgs:rain"),
        StopTarget::Bgs(Some("rain".into()))
    );
    assert_eq!(target("@stop se"), StopTarget::Se(None));
    assert_eq!(
        target("@stop se:door/creak"),
        StopTarget::Se(Some("door/creak".into()))
    );
    assert_eq!(target("@stop voice"), StopTarget::Voice);
    assert_eq!(target("@stop all"), StopTarget::All);
    assert!(problem("@stop music").contains("does not know `music`"));
}

#[test]
fn mode_hud_and_wait() {
    assert_eq!(
        directive("@mode nvl_clear"),
        Directive::Mode {
            mode: ModeChange::NvlClear,
            own: None,
        }
    );
    assert_eq!(
        directive("@mode chat as=mio"),
        Directive::Mode {
            mode: ModeChange::Chat,
            own: Some("mio".into()),
        }
    );
    assert!(problem("@mode bubble as=mio").contains("only `@mode chat`"));
    assert!(problem("@mode buble").contains("unknown mode `buble`"));
    assert_eq!(directive("@hud hide"), Directive::Hud { visible: false });
    assert_eq!(
        directive("@wait 1.5s lock"),
        Directive::Wait {
            duration_ms: 1500,
            lock: true
        }
    );
    assert_eq!(
        directive("@wait 250ms"),
        Directive::Wait {
            duration_ms: 250,
            lock: false
        }
    );
    assert!(problem("@wait 500").contains("durations have a unit"));
}

#[test]
fn set_reads_every_operator() {
    for (source, expected) in [
        ("@set has_letter = true", (AssignOp::Set, "true")),
        ("@set affection.rin += 2 * 3", (AssignOp::Add, "2 * 3")),
        ("@set hp -= 1", (AssignOp::Sub, "1")),
        ("@set persistent.runs *= 2", (AssignOp::Mul, "2")),
    ] {
        let Directive::Set { op, value, .. } = directive(source) else {
            panic!("{source}")
        };
        assert_eq!((op, format_expr(&value).as_str()), expected);
    }
    assert!(problem("@set a == 1").contains("single `=`"));
    assert!(problem("@set 1a = 1").contains("expected a variable"));
}

#[test]
fn jump_within_and_across_scenes() {
    let target = |source: &str| match directive(source) {
        Directive::Jump(target) => (target.scene, target.label),
        other => panic!("{other:?}"),
    };
    assert_eq!(target("@jump #confess"), (None, "confess".into()));
    assert_eq!(
        target("@jump ch02_rain#start"),
        (Some("ch02_rain".into()), "start".into())
    );
    assert!(problem("@jump confess").contains("write `@jump #confess`"));
}

#[test]
fn call_reads_named_arguments_and_the_binding() {
    let Directive::Call(call) = directive(
        r#"@call ui:NameInput(default=player.name, maxLength=max(8, 12)) -> player.name"#,
    ) else {
        panic!()
    };
    assert_eq!(call.target, "ui:NameInput");
    let args: Vec<_> = call
        .args
        .iter()
        .map(|(k, v)| (k.as_str(), format_expr(v)))
        .collect();
    assert_eq!(
        args,
        [
            ("default", "player.name".to_owned()),
            ("maxLength", "max(8, 12)".to_owned())
        ]
    );
    assert_eq!(call.bind.as_deref(), Some("player.name"));

    let Directive::Call(call) = directive("@call logic:shake()") else {
        panic!()
    };
    assert!(call.args.is_empty() && call.bind.is_none());
    assert!(problem("@call NameInput()").contains("`ui:Name` or `logic:Name`"));
    assert!(problem("@call ui:NameInput(12)").contains("arguments are named"));
}

#[test]
fn ending_and_return() {
    assert_eq!(
        directive(r#"@ending true_end "The Promise Kept""#),
        Directive::Ending {
            id: "true_end".into(),
            title: Some("The Promise Kept".into())
        }
    );
    assert_eq!(directive("@return"), Directive::Return { value: None });
}

#[test]
fn directives_that_stop_the_player_are_beats() {
    for (source, beat) in [
        ("@wait 1s", true),
        ("@call logic:roll(dc=3)", true),
        ("@video op", true),
        ("@video loop_bg loop=true", false),
        ("@se slap", false),
        ("@ending bad", false),
    ] {
        let block = blocks(source).remove(0);
        assert_eq!(block.is_beat(), beat, "{source}");
        assert!(matches!(block.kind, BlockKind::Directive(_)));
    }
}

#[test]
fn unknown_directives_and_options_suggest_the_closest() {
    assert!(problem("@shwo rin").contains("did you mean `@show`?"));
    assert!(problem("@bg roof transitoin=dissolve(1s)").contains("did you mean `transition`?"));
    // A game may have it: only the check of the project knows.
    directive("@bg roof transition=ink(1s)");
    assert!(problem("@show rin at=centre").contains("did you mean `center`?"));
    assert!(problem("@show rin at=(960, 1080)").contains("from 0 to 1"));
    assert!(problem("@bgm sunset volume=80").contains("between 0 and 1"));
    assert!(problem("@bg roof wait wait").contains("unexpected `wait`"));
    assert!(problem("@bg ../secret").contains("not a valid asset key"));
}
