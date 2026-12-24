//! What the VM asks of the audio layer.

use kuroko_script::ast::Tone;
use serde::{Deserialize, Serialize};

use crate::stage::{Bgm, Bgs, NextBgm, SeLoop, StageState};

/// A command of the 4-bus audio layer. Every backend runs the same stream.
///
/// `path` is the project-relative file, or `None` for sound still to be
/// recorded, which plays as silence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AudioCommand {
    /// Plays music, crossfading from what plays now.
    PlayBgm {
        /// The key scripts use.
        key: String,
        /// The file.
        path: Option<String>,
        /// The crossfade, in milliseconds.
        fade_ms: u32,
        /// From 0 to 1.
        volume: f64,
        /// Where the loop starts, in seconds; what precedes it plays once.
        loop_start: Option<f64>,
        /// Where the loop ends, in seconds.
        loop_end: Option<f64>,
        /// Where it comes from, and how dull it is.
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
        /// What follows without a break once it came to its end, repeating
        /// between the loop's ends. Then it plays once itself.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<NextBgm>,
    },
    /// Fades the music out.
    StopBgm {
        /// The fade, in milliseconds.
        fade_ms: u32,
    },
    /// Plays a named ambient loop, replacing the one with the same name.
    PlayBgs {
        /// The loop's name.
        id: String,
        /// The key scripts use.
        key: String,
        /// The file.
        path: Option<String>,
        /// The fade, in milliseconds.
        fade_ms: u32,
        /// From 0 to 1.
        volume: f64,
        /// Where it comes from, and how dull it is.
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
    },
    /// Fades one ambient loop out, or all of them.
    StopBgs {
        /// The loop's name; `None` means all.
        id: Option<String>,
        /// The fade, in milliseconds.
        fade_ms: u32,
    },
    /// Plays a sound effect once, over the others.
    PlaySe {
        /// The key scripts use.
        key: String,
        /// The file.
        path: Option<String>,
        /// From 0 to 1.
        volume: f64,
        /// The playback rate.
        rate: f64,
        /// Where it comes from, and how dull it is.
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
        /// The fade of one that repeats until it is stopped, in milliseconds.
        /// It takes the place of the one with the same key.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repeat: Option<u32>,
    },
    /// Fades one sound effect that repeats out, or all of them.
    StopSe {
        /// The key scripts use; `None` means all.
        key: Option<String>,
        /// The fade, in milliseconds.
        fade_ms: u32,
    },
    /// Plays a sound of the interface once. It is no part of the story: it goes
    /// on over everything, and nothing makes way for it.
    PlayInterface {
        /// The file.
        path: String,
    },
    /// Plays a voice line. It takes the place of those from before the last
    /// [`Advance`](Self::Advance), and of the same character's: two who speak at
    /// the same beat are heard together.
    PlayVoice {
        /// The key scripts use.
        key: String,
        /// The file.
        path: Option<String>,
        /// The id of the speaking character.
        character: Option<String>,
        /// The character's `voice_gain`.
        gain: f64,
    },
    /// Fades the voice lines out.
    StopVoice {
        /// The fade, in milliseconds.
        fade_ms: u32,
    },
    /// Fades every bus out.
    StopAll {
        /// The fade, in milliseconds.
        fade_ms: u32,
    },
    /// The player moved on to another beat: the voice line ends if the
    /// settings say so.
    Advance,
}

/// The fade used where the state changes at once: rollback, loading, jumping.
const RESTORE_FADE_MS: u32 = 300;

/// The commands that lead from the music and ambience of `from` to those of
/// `to`. What plays in both goes on without a break.
pub(crate) fn restore(from: &StageState, to: &StageState) -> Vec<AudioCommand> {
    let fade_ms = RESTORE_FADE_MS;
    let mut commands = vec![AudioCommand::StopVoice { fade_ms: 80 }];
    match (&from.bgm, &to.bgm) {
        (from, to) if from == to => {}
        (_, Some(bgm)) => commands.push(play_bgm(bgm, fade_ms)),
        (_, None) => commands.push(AudioCommand::StopBgm { fade_ms }),
    }
    for id in from.bgs.keys().filter(|id| !to.bgs.contains_key(*id)) {
        commands.push(AudioCommand::StopBgs {
            id: Some(id.clone()),
            fade_ms,
        });
    }
    for (id, bgs) in &to.bgs {
        if from.bgs.get(id) != Some(bgs) {
            commands.push(play_bgs(id, bgs, fade_ms));
        }
    }
    for key in from.se.keys().filter(|key| !to.se.contains_key(*key)) {
        commands.push(AudioCommand::StopSe {
            key: Some(key.clone()),
            fade_ms,
        });
    }
    for (key, se) in &to.se {
        if from.se.get(key) != Some(se) {
            commands.push(play_se(key, se, fade_ms));
        }
    }
    commands
}

pub(crate) fn play_bgm(bgm: &Bgm, fade_ms: u32) -> AudioCommand {
    AudioCommand::PlayBgm {
        key: bgm.key.clone(),
        path: bgm.path.clone(),
        fade_ms,
        volume: bgm.volume,
        loop_start: bgm.loop_start,
        loop_end: bgm.loop_end,
        tone: bgm.tone,
        next: bgm.next.clone(),
    }
}

/// A sound effect that repeats.
pub(crate) fn play_se(key: &str, se: &SeLoop, fade_ms: u32) -> AudioCommand {
    AudioCommand::PlaySe {
        key: key.to_owned(),
        path: se.path.clone(),
        volume: se.volume,
        rate: se.rate,
        tone: se.tone,
        repeat: Some(fade_ms),
    }
}

pub(crate) fn play_bgs(id: &str, bgs: &Bgs, fade_ms: u32) -> AudioCommand {
    AudioCommand::PlayBgs {
        id: id.to_owned(),
        key: bgs.key.clone(),
        path: bgs.path.clone(),
        fade_ms,
        volume: bgs.volume,
        tone: bgs.tone,
    }
}
