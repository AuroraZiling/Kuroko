//! Where nodes are: turning, stretching and moving in space, of which only two
//! directions are seen.

use super::file::Transform;

/// Three rows: a turn with a stretch, and a way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place([[f32; 4]; 3]);

impl Place {
    pub(super) const HERE: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]);

    pub(super) fn new(transform: &Transform) -> Self {
        let [x, y, z] = transform.rot.map(f32::sin_cos);
        // Around x, then y, then z, each in the frame that the one before left.
        let (sx, cx) = x;
        let (sy, cy) = y;
        let (sz, cz) = z;
        let turn = [
            [cy * cz, -cy * sz, sy],
            [cx * sz + sx * sy * cz, cx * cz - sx * sy * sz, -sx * cy],
            [sx * sz - cx * sy * cz, sx * cz + cx * sy * sz, cx * cy],
        ];
        let [wide, high] = transform.scale;
        let row = |at: usize| {
            [
                turn[at][0] * wide,
                turn[at][1] * high,
                turn[at][2],
                transform.trans[at],
            ]
        };
        Self([row(0), row(1), row(2)])
    }

    /// `inner` in here.
    pub(super) fn then(&self, inner: &Self) -> Self {
        let mut out = [[0.0; 4]; 3];
        for (row, out) in self.0.iter().zip(&mut out) {
            for (column, out) in out.iter_mut().enumerate() {
                *out = (0..3).map(|at| row[at] * inner.0[at][column]).sum();
            }
            out[3] += row[3];
        }
        Self(out)
    }

    pub(super) fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let row = |row: &[f32; 4]| row[0] * x + row[1] * y + row[3];
        [row(&self.0[0]), row(&self.0[1])]
    }

    /// A way rather than a point: it only turns and stretches.
    pub(super) fn way(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let row = |row: &[f32; 4]| row[0] * x + row[1] * y;
        [row(&self.0[0]), row(&self.0[1])]
    }

    /// Where its own middle is.
    pub(super) fn middle(&self) -> [f32; 2] {
        [self.0[0][3], self.0[1][3]]
    }

    /// The way back; none where everything lies on a line.
    pub(super) fn back(&self) -> Option<Self> {
        let m = &self.0;
        let minor = |a: usize, b: usize, c: usize, d: usize| m[a][c] * m[b][d] - m[a][d] * m[b][c];
        let whole =
            m[0][0] * minor(1, 2, 1, 2) - m[0][1] * minor(1, 2, 0, 2) + m[0][2] * minor(1, 2, 0, 1);
        if whole.abs() < 1e-12 || !whole.is_finite() {
            return None;
        }
        let turn = [
            [minor(1, 2, 1, 2), -minor(0, 2, 1, 2), minor(0, 1, 1, 2)],
            [-minor(1, 2, 0, 2), minor(0, 2, 0, 2), -minor(0, 1, 0, 2)],
            [minor(1, 2, 0, 1), -minor(0, 2, 0, 1), minor(0, 1, 0, 1)],
        ]
        .map(|row| row.map(|value| value / whole));
        let row = |row: [f32; 3]| {
            let way: f32 = (0..3).map(|at| row[at] * m[at][3]).sum();
            [row[0], row[1], row[2], -way]
        };
        Some(Self(turn.map(row)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_leads_there_and_back() {
        let place = Place::new(&Transform {
            trans: [30.0, -4.0, 2.0],
            rot: [0.3, -0.2, 1.1],
            scale: [2.0, 0.5],
        });
        let inner = Place::new(&Transform {
            trans: [1.0, 2.0, 0.0],
            ..Default::default()
        });
        let both = place.then(&inner);
        let point = both.point([3.0, 4.0]);
        let one_by_one = place.point(inner.point([3.0, 4.0]));
        assert!((point[0] - one_by_one[0]).abs() < 1e-4 && (point[1] - one_by_one[1]).abs() < 1e-4);
        let round = place.back().unwrap().then(&place);
        for (row, here) in round.0.iter().zip(&Place::HERE.0) {
            for (value, here) in row.iter().zip(here) {
                assert!((value - here).abs() < 1e-4, "{round:?}");
            }
        }
        // A quarter turn takes what is to the right down, as `y` goes down.
        let quarter = Place::new(&Transform {
            rot: [0.0, 0.0, std::f32::consts::FRAC_PI_2],
            ..Default::default()
        });
        let [x, y] = quarter.point([1.0, 0.0]);
        assert!(x.abs() < 1e-6 && (y - 1.0).abs() < 1e-6);
    }
}
