//! Numbers that get somewhere in time.

/// How a number gets to where it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Motion {
    /// Within a time in seconds.
    Timing(f64, Ease),
    /// Like a mass of 1 on a spring.
    Spring { stiffness: f64, damping: f64 },
}

/// A curve from 0 to 1. The named ones are those of CSS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Ease {
    Linear,
    /// What CSS calls `ease`.
    Gentle,
    In,
    Out,
    InOut,
    /// Slows down evenly.
    Settle,
}

impl Ease {
    /// The easing a script names. `spring` is a spring of its own.
    pub(crate) fn named(name: &str) -> Self {
        match name {
            "linear" => Ease::Linear,
            "ease" => Ease::Gentle,
            "ease_in" => Ease::In,
            "ease_out" => Ease::Out,
            _ => Ease::InOut,
        }
    }

    pub(crate) fn at(self, x: f64) -> f64 {
        match self {
            Ease::Linear => x,
            Ease::Gentle => bezier(x, (0.25, 0.1), (0.25, 1.0)),
            Ease::In => bezier(x, (0.42, 0.0), (1.0, 1.0)),
            Ease::Out => bezier(x, (0.0, 0.0), (0.58, 1.0)),
            Ease::InOut => bezier(x, (0.42, 0.0), (0.58, 1.0)),
            Ease::Settle => x * (2.0 - x),
        }
    }
}

/// CSS `cubic-bezier` at `x`: its curve does not go back in `x`, so halving
/// finds the place.
fn bezier(x: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let along = |t: f64, a: f64, b: f64| {
        ((1.0 + 3.0 * (a - b)) * t + 3.0 * (b - 2.0 * a)) * t * t + 3.0 * a * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        match along(middle, a.0, b.0) < x {
            true => low = middle,
            false => high = middle,
        }
    }
    along((low + high) / 2.0, a.1, b.1)
}

/// A number on its way. Times are in seconds, on any one clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tween {
    from: f64,
    to: f64,
    start: f64,
    motion: Motion,
}

impl Tween {
    /// One that stays at `value`.
    pub(crate) fn still(value: f64) -> Self {
        Self {
            from: value,
            to: value,
            start: 0.0,
            motion: Motion::Timing(0.0, Ease::Linear),
        }
    }

    /// One that leaves `from` at `now`.
    pub(crate) fn new(from: f64, to: f64, now: f64, motion: Motion) -> Self {
        Self {
            from,
            to,
            start: now,
            motion,
        }
    }

    /// Goes to `to` from wherever it is.
    pub(crate) fn go(&mut self, to: f64, now: f64, motion: Motion) {
        *self = Self::new(self.at(now), to, now, motion);
    }

    /// Where it ends.
    pub(crate) fn target(&self) -> f64 {
        self.to
    }

    pub(crate) fn at(&self, now: f64) -> f64 {
        if !self.moving(now) {
            return self.to;
        }
        let time = (now - self.start).max(0.0);
        let way = match self.motion {
            Motion::Timing(duration, ease) => ease.at(time / duration),
            Motion::Spring { stiffness, damping } => {
                let pull = damping / 2.0;
                let swing = (stiffness - pull * pull).max(1e-6).sqrt();
                let (sin, cos) = (swing * time).sin_cos();
                1.0 - (-pull * time).exp() * (cos + pull / swing * sin)
            }
        };
        self.from + (self.to - self.from) * way
    }

    pub(crate) fn moving(&self, now: f64) -> bool {
        let time = now - self.start;
        self.from != self.to
            && match self.motion {
                Motion::Timing(duration, _) => time < duration,
                // Until less than a thousandth of the way is left.
                Motion::Spring { damping, .. } => time * damping / 2.0 < 7.0,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_and_end_where_they_should() {
        use super::Ease::*;
        for ease in [Linear, Gentle, In, Out, InOut, Settle] {
            assert!(ease.at(0.0).abs() < 1e-3, "{ease:?}");
            assert!((ease.at(1.0) - 1.0).abs() < 1e-3, "{ease:?}");
        }
        // As browsers draw them.
        assert!((Gentle.at(0.5) - 0.802).abs() < 2e-3);
        assert!((InOut.at(0.25) - 0.129).abs() < 2e-3);
    }

    #[test]
    fn a_number_turns_around_where_it_is() {
        let mut tween = Tween::new(0.0, 10.0, 1.0, Motion::Timing(2.0, Ease::Linear));
        assert_eq!(tween.at(2.0), 5.0);
        tween.go(0.0, 2.0, Motion::Timing(1.0, Ease::Linear));
        assert_eq!((tween.at(2.5), tween.at(9.0)), (2.5, 0.0));
        assert!(tween.moving(2.5) && !tween.moving(3.0));
    }

    #[test]
    fn a_spring_overshoots_and_rests() {
        let motion = Motion::Spring {
            stiffness: 320.0,
            damping: 18.0,
        };
        let tween = Tween::new(0.0, 1.0, 0.0, motion);
        let most = (0..100).map(|i| tween.at(f64::from(i) / 100.0));
        let most = most.fold(0.0, f64::max);
        assert!((1.05..1.3).contains(&most), "{most}");
        assert_eq!(tween.at(1.0), 1.0);
    }
}
