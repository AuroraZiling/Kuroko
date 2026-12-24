//! Meshes that bend what lies under them.

/// How many boxes the net over a mesh has in each direction.
const NET: usize = 24;

/// A map of the plane: two rows, each with a way at its end.
type Affine = [[f32; 3]; 2];

/// The triangles of a mesh as it was made, and a net over them that finds the
/// one a point is in.
#[derive(Debug, Clone)]
pub(super) struct Net {
    least: [f32; 2],
    /// How many boxes there are in a pixel.
    boxes: [f32; 2],
    /// The triangles that touch each box.
    touching: Vec<Vec<u32>>,
    corners: Vec<[usize; 3]>,
    /// From a point to where it is in each triangle: along its first side, and
    /// along its second.
    inside: Vec<Option<Affine>>,
}

impl Net {
    pub(super) fn new(rest: &[[f32; 2]], indices: &[u32]) -> Self {
        let mut least = [f32::INFINITY; 2];
        let mut most = [f32::NEG_INFINITY; 2];
        for corner in rest {
            for side in 0..2 {
                least[side] = least[side].min(corner[side]);
                most[side] = most[side].max(corner[side]);
            }
        }
        let boxes = [0, 1].map(|side| NET as f32 / (most[side] - least[side]).max(1e-3));
        let mut net = Self {
            least,
            boxes,
            touching: vec![Vec::new(); NET * NET],
            corners: Vec::new(),
            inside: Vec::new(),
        };
        for three in indices.as_chunks::<3>().0 {
            let corners = [three[0], three[1], three[2]].map(|at| at as usize);
            if corners.iter().any(|&at| at >= rest.len()) {
                continue;
            }
            let [a, b, c] = corners.map(|at| rest[at]);
            let range = |side: usize| {
                let (low, high) = (
                    a[side].min(b[side]).min(c[side]),
                    a[side].max(b[side]).max(c[side]),
                );
                net.which(side, low)..=net.which(side, high)
            };
            let (across, down) = (range(0), range(1));
            for y in down {
                for x in across.clone() {
                    net.touching[y * NET + x].push(net.corners.len() as u32);
                }
            }
            net.corners.push(corners);
            net.inside.push(within(a, b, c));
        }
        net
    }

    fn which(&self, side: usize, at: f32) -> usize {
        let at = (at - self.least[side]) * self.boxes[side];
        (at.max(0.0) as usize).min(NET - 1)
    }

    /// The triangle that a point is in, and where it is in it.
    fn find(&self, point: [f32; 2]) -> Option<(usize, [f32; 2])> {
        let net = &self.touching[self.which(1, point[1]) * NET + self.which(0, point[0])];
        net.iter().find_map(|&at| {
            let [along, other] = apply(self.inside[at as usize].as_ref()?, point);
            // What lies on an edge is in.
            let edge = -1e-4;
            let there = along >= edge && other >= edge && along + other <= 1.0 - edge;
            there.then_some((at as usize, [along, other]))
        })
    }

    /// Where a point goes when the corners of the mesh are at `now`; nowhere if
    /// it is not over the mesh.
    pub(super) fn moved(&self, now: &[[f32; 2]], point: [f32; 2]) -> Option<[f32; 2]> {
        let (at, [along, other]) = self.find(point)?;
        let [a, b, c] = self.corners[at].map(|at| now[at]);
        let side =
            |side: usize| a[side] + (b[side] - a[side]) * along + (c[side] - a[side]) * other;
        Some([side(0), side(1)])
    }
}

fn apply(map: &Affine, [x, y]: [f32; 2]) -> [f32; 2] {
    map.map(|row| row[0] * x + row[1] * y + row[2])
}

/// The map from a point to where it is in the triangle; none if that has no
/// room.
fn within(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<Affine> {
    let (along, other) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let whole = along[0] * other[1] - along[1] * other[0];
    if whole.abs() < 1e-9 || !whole.is_finite() {
        return None;
    }
    let row = |x: f32, y: f32| {
        let (x, y) = (x / whole, y / whole);
        [x, y, -(x * a[0] + y * a[1])]
    };
    Some([row(other[1], -other[0]), row(-along[1], along[0])])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_go_with_the_triangle_they_are_in() {
        let rest = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let net = Net::new(&rest, &[0, 1, 2, 0, 2, 3]);
        let mut now = rest;
        now[1] = [20.0, 0.0];
        assert_eq!(net.moved(&now, [10.0, 0.0]), Some([20.0, 0.0]));
        let [x, y] = net.moved(&now, [7.5, 2.5]).unwrap();
        assert!((x - 12.5).abs() < 1e-4 && (y - 2.5).abs() < 1e-4, "{x} {y}");
        // The other triangle stays.
        assert_eq!(net.moved(&now, [2.0, 8.0]), Some([2.0, 8.0]));
        assert_eq!(net.moved(&now, [11.0, 5.0]), None);
        assert!(Net::new(&[], &[0, 1, 2]).moved(&[], [0.0, 0.0]).is_none());
    }
}
