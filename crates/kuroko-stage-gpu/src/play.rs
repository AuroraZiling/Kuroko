//! What moves by itself: animations of the game, frames, eyes and mouths.
//!
//! `packages/kuroko-player-ui/src/stage/play.ts` is the same for views.

use kuroko_project::{Key, Keyframes, Tint};
use kuroko_vm::{AnimationSnapshot, CharacterSnapshot};

use crate::tween::{Ease, Motion, Tween};

/// How long a loop takes to come to rest once it is stopped.
const REST: f64 = 0.4;

/// What an animation does to a thing at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) scale: f64,
    pub(crate) rotate: f64,
    pub(crate) opacity: Option<f64>,
    pub(crate) tint: Option<[f64; 3]>,
}

impl Pose {
    pub(crate) const REST: Self = Self {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
        rotate: 0.0,
        opacity: None,
        tint: None,
    };

    fn at(keyframes: &Keyframes, ms: f64) -> Self {
        let number = |track: &[Key<f64>]| between(track, ms, |a, b, way| a + (b - a) * way);
        let color = |a: Tint, b: Tint, way: f64| {
            let (a, b) = (color(a), color(b));
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * way)
        };
        Self {
            x: number(&keyframes.x).unwrap_or(0.0),
            y: number(&keyframes.y).unwrap_or(0.0),
            scale: number(&keyframes.scale).unwrap_or(1.0),
            rotate: number(&keyframes.rotate).unwrap_or(0.0),
            opacity: number(&keyframes.opacity),
            tint: between(&keyframes.tint, ms, color),
        }
    }

    /// As much of it as `share` says, from 0 to 1.
    fn faded(self, share: f64) -> Self {
        Self {
            x: self.x * share,
            y: self.y * share,
            scale: 1.0 + (self.scale - 1.0) * share,
            rotate: self.rotate * share,
            opacity: self.opacity.map(|opacity| 1.0 + (opacity - 1.0) * share),
            tint: self.tint.map(|tint| tint.map(|c| 1.0 + (c - 1.0) * share)),
        }
    }

    /// Both, of which each is a loop: factors multiply.
    fn and(self, other: Self) -> Self {
        let both = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => Some(a * b),
            (a, b) => a.or(b),
        };
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            scale: self.scale * other.scale,
            rotate: self.rotate + other.rotate,
            opacity: both(self.opacity, other.opacity),
            tint: match (self.tint, other.tint) {
                (Some(a), Some(b)) => Some(std::array::from_fn(|i| a[i] * b[i])),
                (a, b) => a.or(b),
            },
        }
    }
}

/// The parts of a color, from 0 to 1.
pub(crate) fn color(tint: Tint) -> [f64; 3] {
    tint.0.map(|part| f64::from(part) / 255.0)
}

/// The value of a track at `ms`.
fn between<T: Copy, U>(track: &[Key<T>], ms: f64, mix: impl Fn(T, T, f64) -> U) -> Option<U> {
    let next = track.partition_point(|key| f64::from(key.at) <= ms);
    let Some(from) = next.checked_sub(1).and_then(|i| track.get(i)) else {
        return track.first().map(|key| mix(key.value, key.value, 0.0));
    };
    let Some(to) = track.get(next) else {
        return Some(mix(from.value, from.value, 0.0));
    };
    let way = (ms - f64::from(from.at)) / f64::from(to.at - from.at);
    Some(mix(from.value, to.value, Ease::named(&to.ease).at(way)))
}

/// An animation that plays once. Its last keys change nothing.
#[derive(Debug, Clone)]
pub(crate) struct Played {
    keyframes: Keyframes,
    start: f64,
}

impl Played {
    pub(crate) fn new(keyframes: Keyframes, now: f64) -> Self {
        Self {
            keyframes,
            start: now,
        }
    }

    pub(crate) fn at(&self, now: f64) -> Pose {
        Pose::at(&self.keyframes, (now - self.start).max(0.0) * 1000.0)
    }

    pub(crate) fn moving(&self, now: f64) -> bool {
        (now - self.start) * 1000.0 < f64::from(self.keyframes.duration_ms)
    }
}

/// The animation that repeats on something, and the last one on its way out.
/// Times are of the clock that stands still under a menu.
#[derive(Debug, Clone, Default)]
pub(crate) struct Repeated {
    now: Option<(AnimationSnapshot, f64)>,
    last: Option<(AnimationSnapshot, f64, Tween)>,
}

impl Repeated {
    /// Goes on with `next`, at once or not.
    pub(crate) fn change(&mut self, next: Option<&AnimationSnapshot>, alive: f64, at_once: bool) {
        let known = self.now.as_ref().map(|(animation, _)| animation);
        if known != next {
            // One that was edited goes on where it is.
            let start = match (&self.now, next) {
                (Some((known, start)), Some(next)) if known.name == next.name => *start,
                _ => alive,
            };
            let next = next.map(|next| (next.clone(), start));
            let edited = start != alive;
            let last = std::mem::replace(&mut self.now, next).filter(|_| !edited);
            let out = Tween::new(1.0, 0.0, alive, Motion::Timing(REST, Ease::InOut));
            self.last = last.map(|(animation, start)| (animation, start, out));
        }
        if at_once {
            self.last = None;
        }
    }

    pub(crate) fn at(&self, alive: f64) -> Pose {
        let pose = |animation: &AnimationSnapshot, start: f64| {
            let round = f64::from(animation.keyframes.duration_ms.max(1));
            let ms = ((alive - start).max(0.0) * 1000.0) % round;
            Pose::at(&animation.keyframes, ms)
        };
        let now = self.now.as_ref();
        let now = now.map_or(Pose::REST, |(animation, start)| pose(animation, *start));
        match &self.last {
            Some((last, start, share)) if share.moving(alive) => {
                now.and(pose(last, *start).faded(share.at(alive)))
            }
            _ => now,
        }
    }

    pub(crate) fn moving(&self, alive: f64) -> bool {
        let leaving = self.last.as_ref();
        self.now.is_some() || leaving.is_some_and(|(.., share)| share.moving(alive))
    }
}

/// Which of a character's pictures are to be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Look {
    /// The one of its frames.
    pub(crate) frame: usize,
    /// How far the mouth is open: the place in the list of its pictures.
    pub(crate) mouth: Option<usize>,
    /// How far the eyes are closed.
    pub(crate) blink: Option<usize>,
}

/// Something at a moment, and when it will be another.
type Until<T> = (T, Option<f64>);

/// The frame at `alive`, for pictures that began at `start`.
pub(crate) fn frame(character: &CharacterSnapshot, start: f64, alive: f64) -> Until<usize> {
    let Some(frames) = &character.frames else {
        return (0, None);
    };
    let (count, rate) = (frames.files.len().max(1), frames.rate.max(0.1));
    let passed = ((alive - start).max(0.0) * rate + 1e-6).floor();
    let next = Some(start + (passed + 1.0) / rate);
    let passed = passed as usize;
    match frames.once {
        true if passed + 1 >= count => (count - 1, None),
        true => (passed, next),
        false if count == 1 => (0, None),
        false => (passed % count, next),
    }
}

/// The frame of a picture in which nothing moves.
pub(crate) fn still_frame(character: &CharacterSnapshot) -> usize {
    let frames = character.frames.as_ref().filter(|frames| frames.once);
    frames.map_or(0, |frames| frames.files.len().saturating_sub(1))
}

/// A number from 0 to 1 that follows from two others.
fn chance(seed: u32, salt: u32) -> f64 {
    let n = seed.wrapping_mul(747_796_405);
    let n = n
        .wrapping_add(salt.wrapping_mul(2_891_336_453))
        .wrapping_add(1);
    let n = ((n >> ((n >> 28) + 4)) ^ n).wrapping_mul(277_803_737);
    f64::from(((n >> 22) ^ n) & 0xff_ffff) / 16_777_215.0
}

/// A number of its own for everyone.
pub(crate) fn seed(id: &str) -> u32 {
    let hash = |hash: u32, byte: u8| (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
    id.bytes().fold(2_166_136_261, hash)
}

/// Everyone blinks once in this many seconds.
const ROUND: f64 = 4.0;
/// How long the eyes take to close or to open, and how long they are closed.
const LIDS: f64 = 0.05;
const CLOSED: f64 = 0.09;

/// When the eyes begin to close in the round that `alive` is in, once or
/// twice, where it takes them `length` to be open again.
fn blinks(seed: u32, length: f64, alive: f64) -> (f64, [Option<f64>; 2]) {
    let round = (alive / ROUND).floor().max(0.0);
    let salt = round as u32;
    // Never two in a row, and never as a clock ticks.
    let start = round * ROUND + 0.4 + chance(seed, salt * 2) * (ROUND - 1.2);
    // Now and then twice.
    let twice = chance(seed, salt * 2 + 1) < 0.18;
    let again = twice.then_some(start + length + 0.12);
    (round, [Some(start), again])
}

/// How far the eyes are closed at `alive`, among `steps` pictures: half closed
/// first, closed last.
pub(crate) fn blink(seed: u32, steps: usize, alive: f64) -> Until<Option<usize>> {
    if steps == 0 {
        return (None, None);
    }
    let halves = (steps - 1) as f64;
    let half = halves * LIDS;
    let length = half * 2.0 + CLOSED;
    let (round, starts) = blinks(seed, length, alive);
    for start in starts.into_iter().flatten() {
        if alive < start {
            return (None, Some(start));
        }
        let time = alive - start;
        if time < half {
            let step = (time / LIDS).floor();
            return (Some(step as usize), Some(start + (step + 1.0) * LIDS));
        }
        if time < half + CLOSED {
            return (Some(steps - 1), Some(start + half + CLOSED));
        }
        if time < length {
            let step = ((time - half - CLOSED) / LIDS).floor();
            let next = start + half + CLOSED + (step + 1.0) * LIDS;
            return (Some((halves - 1.0 - step).max(0.0) as usize), Some(next));
        }
    }
    (None, Some((round + 1.0) * ROUND))
}

/// How far the eyes of a model are closed at `alive`, from 0 to 1.
pub(crate) fn lids(seed: u32, alive: f64) -> f64 {
    let half = LIDS * 1.6;
    let length = half * 2.0 + CLOSED;
    let (_, starts) = blinks(seed, length, alive);
    let closed = |start: f64| {
        let time = alive - start;
        let way = (time / half).min((length - time) / half).clamp(0.0, 1.0);
        way * way * (3.0 - 2.0 * way)
    };
    starts.into_iter().flatten().map(closed).fold(0.0, f64::max)
}

/// How far a mouth is open where a voice is as loud as `level`, from 0 to 1.
pub(crate) fn mouth(steps: usize, level: f64) -> Option<usize> {
    (steps > 0 && level > 0.08).then(|| ((level * steps as f64) as usize).min(steps - 1))
}

/// How long a mouth stays as it is while someone talks without a voice.
const SYLLABLE: f64 = 0.11;

/// How far a mouth is open at `alive` while its line is being written.
pub(crate) fn talking(seed: u32, steps: usize, alive: f64) -> Until<Option<usize>> {
    if steps == 0 {
        return (None, None);
    }
    let syllable = (alive / SYLLABLE).floor().max(0.0);
    let level = chance(seed, syllable as u32);
    let next = Some((syllable + 1.0) * SYLLABLE);
    // Every fourth one closes it.
    (mouth(steps, (level - 0.25) / 0.75), next)
}

/// How far the mouth of a model is open at `alive` while its line is being
/// written, from 0 to 1.
pub(crate) fn chatter(seed: u32, alive: f64) -> f64 {
    let syllable = (alive / SYLLABLE).floor().max(0.0);
    let level = |syllable: f64| {
        let level = chance(seed, syllable as u32);
        ((level - 0.25) / 0.75).max(0.0)
    };
    let way = (alive / SYLLABLE - syllable).clamp(0.0, 1.0);
    let (last, now) = (level(syllable), level(syllable + 1.0));
    last + (now - last) * way * way * (3.0 - 2.0 * way)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eyes_of_a_model_close_and_open_again() {
        let seed = seed("rin");
        let steps = (0..4000).map(|step| f64::from(step) / 200.0);
        let closed: Vec<_> = steps.map(|alive| lids(seed, alive)).collect();
        let open = closed.iter().filter(|closed| **closed == 0.0).count();
        assert!(open > 3600, "they are open most of the time: {open}");
        assert!(closed.contains(&1.0));
        let jump = closed.windows(2).map(|two| (two[1] - two[0]).abs());
        assert!(jump.fold(0.0, f64::max) < 0.12, "they take their time");
        let chatter = (0..400).map(|step| chatter(seed, f64::from(step) / 60.0));
        let (least, most) = chatter.fold((1.0_f64, 0.0_f64), |(a, b), c| (a.min(c), b.max(c)));
        assert!(least < 0.05 && most > 0.8, "{least} {most}");
    }

    fn animation(name: &str, tracks: &str) -> AnimationSnapshot {
        let text = format!("loop: true\nease: linear\ntracks: {{ {tracks} }}");
        AnimationSnapshot {
            name: name.to_owned(),
            keyframes: Keyframes::parse("a.yaml", &text).expect("an animation"),
        }
    }

    #[test]
    fn keys_are_met_and_the_last_one_stays() {
        let sway = animation(
            "sway",
            "x: [{ at: 1s, value: 0.1 }, { at: 2s, value: 0 }], tint: [{ at: 2s, value: \"#000000\" }]",
        );
        let at = |ms: f64| Pose::at(&sway.keyframes, ms);
        assert_eq!((at(0.0).x, at(500.0).x, at(1000.0).x), (0.0, 0.05, 0.1));
        assert_eq!((at(9000.0).x, at(1000.0).tint), (0.0, Some([0.5; 3])));
        assert_eq!((at(500.0).opacity, at(500.0).scale), (None, 1.0));
    }

    #[test]
    fn a_loop_repeats_and_comes_to_rest() {
        let sway = animation("sway", "x: [{ at: 1s, value: 0.1 }, { at: 2s, value: 0 }]");
        let mut repeated = Repeated::default();
        repeated.change(Some(&sway), 10.0, false);
        assert_eq!(repeated.at(11.0), repeated.at(13.0));
        assert!((repeated.at(13.0).x - 0.1).abs() < 1e-9);
        // The same one goes on.
        repeated.change(Some(&sway), 13.0, true);
        assert!((repeated.at(13.0).x - 0.1).abs() < 1e-9);
        repeated.change(None, 13.0, false);
        let leaving = repeated.at(13.2).x;
        assert!((0.02..0.08).contains(&leaving), "{leaving}");
        assert_eq!(repeated.at(14.0), Pose::REST);
        assert!(!repeated.moving(14.0));
    }

    #[test]
    fn eyes_close_for_a_moment_now_and_then() {
        let mut closed = 0;
        let mut alive = 0.0;
        while alive < 60.0 {
            let (step, next) = blink(seed("rin"), 2, alive);
            let next = next.expect("the next one");
            assert!(next > alive && next - alive <= ROUND, "{alive} {next}");
            // Nothing changes before it says so.
            let before = blink(seed("rin"), 2, next - 1e-6).0;
            assert_eq!(before, step, "{alive} {next}");
            closed += usize::from(step == Some(1));
            alive = next + 1e-9;
        }
        assert!((15..=22).contains(&closed), "{closed}");
        assert_eq!(blink(1, 0, 3.0), (None, None));
    }

    /// `packages/kuroko-player-ui/tests/play.test.ts` has the same numbers.
    #[test]
    fn the_numbers_are_those_of_views() {
        let rin = seed("rin");
        assert_eq!(rin, 1_259_513_262);
        let chances = [0, 1, 2].map(|salt| (chance(rin, salt) * 1e6).round());
        assert_eq!(chances, [58_885.0, 483_074.0, 438_963.0]);
        let blinks = [0.0, 4.0, 8.0].map(|alive| blink(rin, 2, alive).1.map(|at| at * 1e4));
        let blinks = blinks.map(|at| at.map(f64::round));
        assert_eq!(blinks, [Some(5649.0), Some(56_291.0), Some(95_210.0)]);
        let said: [_; 10] = std::array::from_fn(|i| talking(rin, 3, i as f64 * 0.11 + 0.01).0);
        let (shut, a, b, c) = (None, Some(0), Some(1), Some(2));
        assert_eq!(said, [shut, a, a, shut, a, shut, shut, b, c, c]);
    }

    #[test]
    fn a_mouth_follows_the_voice() {
        assert_eq!(
            [0.0, 0.2, 0.6, 1.0].map(|level| mouth(2, level)),
            [None, Some(0), Some(1), Some(1)]
        );
        let open = (0..100).filter(|i| talking(7, 2, f64::from(*i) * SYLLABLE + 0.01).0.is_some());
        assert!((55..90).contains(&open.count()));
    }
}
