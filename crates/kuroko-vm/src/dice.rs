//! Chance that comes out the same again.

use serde::{Deserialize, Serialize};

/// Where a playthrough is in its row of random numbers. It goes back with the
/// player and is saved, so that the same way always gives the same results, on
/// every system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Dice {
    /// What tells one row from another.
    pub seed: u32,
    /// How many were drawn.
    pub rolled: u32,
}

impl Dice {
    /// The first of a row.
    pub(crate) fn new(seed: u32) -> Self {
        Self { seed, rolled: 0 }
    }

    /// The next number from `low` to `high`, both included.
    pub(crate) fn roll(&mut self, low: i64, high: i64) -> i64 {
        let place = u64::from(self.seed) << 32 | u64::from(self.rolled);
        self.pass();
        // SplitMix64: neighbours come out as different as any two numbers.
        let mut z = place.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let span = u128::from(high.wrapping_sub(low) as u64) + 1;
        let above = (u128::from(z) * span) >> 64;
        low.wrapping_add(above as i64)
    }

    /// Goes on by one that was decided otherwise.
    pub(crate) fn pass(&mut self) {
        self.rolled = self.rolled.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_are_fair_and_never_change() {
        let mut dice = Dice::new(7);
        let first: Vec<_> = (0..8).map(|_| dice.roll(1, 6)).collect();
        // Saves hold no results but these numbers: they stay as they are.
        assert_eq!(first, ROLLS);
        let mut counts = [0; 6];
        for _ in 0..60_000 {
            counts[(dice.roll(1, 6) - 1) as usize] += 1;
        }
        assert!(
            counts.iter().all(|count| (9_600..10_400).contains(count)),
            "{counts:?}"
        );
        assert_eq!(dice.roll(3, 3), 3);
        let far = dice.roll(i64::MIN, i64::MAX);
        assert_ne!(far, dice.roll(i64::MIN, i64::MAX));
    }

    const ROLLS: [i64; 8] = [5, 1, 3, 3, 5, 6, 4, 1];
}
