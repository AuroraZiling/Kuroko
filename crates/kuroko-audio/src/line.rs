//! What each sound goes through on its way to its bus.

use std::{
    f64::consts::{FRAC_PI_2, PI, SQRT_2},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
};

use kira::{Frame, effect::Effect, info::Info};
use kuroko_vm::Tone;

/// A gain on its way to a target, set from one thread and followed by another.
///
/// Kira ramps volumes in decibels, which leaves a hole in the middle of a
/// crossfade. This ramps the amplitude, as Web Audio does.
pub(crate) struct Ramp {
    /// The target's `f32` bits, then the milliseconds to get there.
    goal: AtomicU64,
}

impl Ramp {
    pub(crate) fn new(gain: f64) -> Self {
        let ramp = Self {
            goal: AtomicU64::new(0),
        };
        ramp.set(gain, 0);
        ramp
    }

    pub(crate) fn set(&self, gain: f64, ramp_ms: u32) {
        let gain = u64::from((gain as f32).to_bits());
        let goal = gain << 32 | u64::from(ramp_ms);
        self.goal.store(goal, Ordering::Release);
    }

    fn goal(&self) -> (u64, f32, u32) {
        let goal = self.goal.load(Ordering::Acquire);
        (goal, f32::from_bits((goal >> 32) as u32), goal as u32)
    }

    /// The follower, at `gain` now.
    pub(crate) fn effect(self: &Arc<Self>, gain: f64) -> Box<dyn Effect> {
        Box::new(Follower {
            ramp: Arc::clone(self),
            followed: None,
            gain: gain as f32,
            target: gain as f32,
            left: 0.0,
        })
    }
}

/// The audio thread's end of a [`Ramp`].
struct Follower {
    ramp: Arc<Ramp>,
    followed: Option<u64>,
    gain: f32,
    target: f32,
    /// Seconds until the target is reached.
    left: f64,
}

impl Effect for Follower {
    fn on_start_processing(&mut self) {
        let (goal, target, ramp_ms) = self.ramp.goal();
        if self.followed != Some(goal) {
            self.followed = Some(goal);
            self.target = target;
            self.left = f64::from(ramp_ms) / 1000.0;
        }
    }

    fn process(&mut self, input: &mut [Frame], dt: f64, _: &Info) {
        for frame in input {
            if self.left > dt {
                self.gain += (self.target - self.gain) * (dt / self.left) as f32;
                self.left -= dt;
            } else {
                self.gain = self.target;
                self.left = 0.0;
            }
            *frame *= self.gain;
        }
    }
}

/// Above this nothing is taken away.
const OPEN: f64 = 20_000.0;

/// Where a sound comes from and how dull it is, set from one thread and
/// followed by another.
///
/// The two sides are mixed as the Web Audio API's `StereoPannerNode` does, and
/// the filter is as steep as its `BiquadFilterNode`: a game sounds the same
/// there.
pub(crate) struct Shape {
    /// The tone, the milliseconds to get there, and how often it was set.
    goal: Mutex<(Tone, u32, u32)>,
}

impl Shape {
    pub(crate) fn new(tone: Tone) -> Self {
        Self {
            goal: Mutex::new((tone, 0, 0)),
        }
    }

    pub(crate) fn set(&self, tone: Tone, ramp_ms: u32) {
        let mut goal = self.goal.lock().unwrap_or_else(PoisonError::into_inner);
        *goal = (tone, ramp_ms, goal.2 + 1);
    }

    /// The follower, with the tone as it is now.
    pub(crate) fn effect(self: &Arc<Self>) -> Box<dyn Effect> {
        let goal = *self.goal.lock().unwrap_or_else(PoisonError::into_inner);
        let (pan, cutoff) = (pan_of(goal.0), cutoff_of(goal.0));
        Box::new(Shaper {
            shape: Arc::clone(self),
            followed: goal.2,
            pan: Glide::at(pan),
            octave: Glide::at(cutoff.log2()),
            low: Frame::ZERO,
            band: Frame::ZERO,
        })
    }
}

fn pan_of(tone: Tone) -> f64 {
    tone.pan.unwrap_or(0.0).clamp(-1.0, 1.0)
}

fn cutoff_of(tone: Tone) -> f64 {
    tone.lowpass.unwrap_or(OPEN).clamp(20.0, OPEN)
}

/// A number on its way to another.
struct Glide {
    now: f64,
    target: f64,
    left: f64,
}

impl Glide {
    fn at(now: f64) -> Self {
        Self {
            now,
            target: now,
            left: 0.0,
        }
    }

    fn to(&mut self, target: f64, seconds: f64) {
        self.target = target;
        self.left = seconds;
    }

    fn step(&mut self, dt: f64) -> f64 {
        if self.left > dt {
            self.now += (self.target - self.now) * (dt / self.left);
            self.left -= dt;
        } else {
            self.now = self.target;
            self.left = 0.0;
        }
        self.now
    }
}

/// The audio thread's end of a [`Shape`].
struct Shaper {
    shape: Arc<Shape>,
    followed: u32,
    pan: Glide,
    /// The logarithm of the cutoff: pitch is heard that way.
    octave: Glide,
    /// What the filter remembers.
    low: Frame,
    band: Frame,
}

impl Effect for Shaper {
    fn on_start_processing(&mut self) {
        // Next time will do if it is being set right now.
        let Ok(goal) = self.shape.goal.try_lock().map(|goal| *goal) else {
            return;
        };
        let (tone, ramp_ms, times) = goal;
        if self.followed != times {
            self.followed = times;
            let seconds = f64::from(ramp_ms) / 1000.0;
            self.pan.to(pan_of(tone), seconds);
            self.octave.to(cutoff_of(tone).log2(), seconds);
        }
    }

    fn process(&mut self, input: &mut [Frame], dt: f64, _: &Info) {
        let open = OPEN.log2();
        let dull = |octave: &Glide| octave.now < open || octave.target < open;
        for frame in input {
            if dull(&self.octave) {
                // A state variable filter, by Andrew Simper.
                let cutoff = self.octave.step(dt).exp2();
                let g = (PI * (cutoff * dt).min(0.49)).tan();
                let a1 = 1.0 / (1.0 + g * (g + SQRT_2));
                let a2 = g * a1;
                let above = *frame - self.low;
                let band = self.band * a1 as f32 + above * a2 as f32;
                let low = self.low + self.band * a2 as f32 + above * (g * a2) as f32;
                self.band = band * 2.0 - self.band;
                self.low = low * 2.0 - self.low;
                *frame = low;
            }
            let pan = self.pan.step(dt);
            if pan != 0.0 {
                *frame = panned(*frame, pan);
            }
        }
    }
}

fn panned(frame: Frame, pan: f64) -> Frame {
    let toward = if pan < 0.0 { pan + 1.0 } else { pan };
    let (right, left) = (toward * FRAC_PI_2).sin_cos();
    let (right, left) = (right as f32, left as f32);
    if pan < 0.0 {
        Frame::new(frame.left + frame.right * left, frame.right * right)
    } else {
        Frame::new(frame.left * left, frame.right + frame.left * right)
    }
}

/// How loud a voice is, as the audio thread hears it before the volumes.
#[derive(Default)]
pub(crate) struct Meter {
    /// The `f32` bits of the root of the mean square.
    loudness: AtomicU32,
    /// The highest so far.
    peak: AtomicU32,
}

/// What a quiet recording is measured against at least.
const QUIET: f32 = 0.02;

impl Meter {
    /// The audio thread's end.
    pub(crate) fn effect(self: &Arc<Self>) -> Box<dyn Effect> {
        Box::new(Listener {
            meter: Arc::clone(self),
            square: 0.0,
        })
    }

    /// From 0 for silence to 1 for as loud as it has been.
    ///
    /// `level` in `kuroko-web-audio` is the same.
    pub(crate) fn level(&self) -> f64 {
        let read = |bits: &AtomicU32| f32::from_bits(bits.load(Ordering::Relaxed));
        let share = f64::from(read(&self.loudness) / read(&self.peak).max(QUIET));
        ((share - 0.1) / 0.6).clamp(0.0, 1.0)
    }
}

/// The audio thread's end of a [`Meter`].
struct Listener {
    meter: Arc<Meter>,
    square: f64,
}

/// How long the ear of a [`Listener`] is, in seconds.
const EAR: f64 = 0.02;

impl Effect for Listener {
    fn process(&mut self, input: &mut [Frame], dt: f64, _: &Info) {
        let keep = (-dt / EAR).exp();
        for frame in &*input {
            let mono = f64::from(frame.left + frame.right) / 2.0;
            self.square = self.square * keep + mono * mono * (1.0 - keep);
        }
        let loudness = self.square.sqrt() as f32;
        let peak = f32::from_bits(self.meter.peak.load(Ordering::Relaxed)).max(loudness);
        self.meter.peak.store(peak.to_bits(), Ordering::Relaxed);
        let loudness = loudness.to_bits();
        self.meter.loudness.store(loudness, Ordering::Relaxed);
    }
}
