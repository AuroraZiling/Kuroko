//! Where the parts of a story are drawn: in columns from its start to its
//! endings, in an order in which few connections cross.

use std::collections::HashMap;

/// How many connections cross the gap above the other parts side by side.
const LANES: usize = 5;

/// How big a card is, and how much is free around it, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// How wide and how high a card is.
    pub card: (f64, f64),
    /// What is free between two columns.
    pub beside: f64,
    /// What is free between two cards of a column.
    pub below: f64,
    /// The room of a connection that passes a column.
    pub passing: f64,
    /// What is free above the parts nothing leads to.
    pub apart: f64,
    /// How far apart the connections are that cross that gap side by side.
    pub lane: f64,
}

/// Where everything is, in points from the first part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// The left and top edge of each card.
    pub at: Vec<(f64, f64)>,
    /// Where a connection passes the columns between its two ends.
    pub over: HashMap<(usize, usize), Vec<(f64, f64)>>,
}
impl Layout {
    /// Lays out as many cards as `reachable` has: those that are reached stand
    /// first, from `entry` on, and the others below them. `links` lead from
    /// one card to another, by their places.
    pub fn new(
        spacing: Spacing,
        reachable: &[bool],
        entry: Option<usize>,
        links: &[(usize, usize)],
    ) -> Self {
        let Spacing {
            card,
            beside,
            apart,
            lane,
            ..
        } = spacing;
        let mut laid = Self {
            at: vec![(0.0, 0.0); reachable.len()],
            over: HashMap::new(),
        };
        let mut top = 0.0;
        // What crosses from the parts of the story to the others, or back,
        // does so between the two, and not behind the cards.
        let mut between = 0.0;
        for told in [true, false] {
            let parts = (0..reachable.len()).filter(|part| reachable[*part] == told);
            let parts: Vec<usize> = entry
                .filter(|entry| reachable[*entry] == told)
                .into_iter()
                .chain(parts.filter(|part| Some(*part) != entry))
                .collect();
            if !parts.is_empty() {
                top = laid.lay(spacing, &parts, links, top) + apart;
            }
            if told {
                between = top - apart / 2.0;
            }
        }
        let crossing = links
            .iter()
            .filter(|(from, to)| reachable[*from] != reachable[*to]);
        for (nth, &(from, to)) in crossing.enumerate() {
            let y = between + (nth % LANES) as f64 * lane - (LANES - 1) as f64 * lane / 2.0;
            let column = |part: usize| (laid.at[part].0 / (card.0 + beside)).round() as usize;
            let passed = column(from) + 1..column(to);
            let middle = |column| column as f64 * (card.0 + beside) + card.0 / 2.0;
            let over: Vec<_> = passed.map(|column| (middle(column), y)).collect();
            laid.over.insert((from, to), over);
        }
        laid
    }

    /// Lays out `parts`, the first of them first, below `top`. Returns where
    /// they end.
    fn lay(
        &mut self,
        spacing: Spacing,
        parts: &[usize],
        links: &[(usize, usize)],
        top: f64,
    ) -> f64 {
        let Spacing {
            card,
            beside,
            passing,
            ..
        } = spacing;
        let place: HashMap<usize, usize> = parts.iter().copied().zip(0..).collect();
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
        for (from, to) in links {
            if let (Some(&from), Some(&to)) = (place.get(from), place.get(to))
                && from != to
                && !next[from].contains(&to)
            {
                next[from].push(to);
            }
        }
        let order = straighten(&mut next);
        let mut columns = Columns::new(spacing, &order, &next);
        columns.untangle();
        let y = columns.stack();
        let least = y.iter().copied().fold(f64::INFINITY, f64::min);
        let mut end = top;
        for (cell, y) in columns.cells.iter().zip(&y) {
            let x = cell.column as f64 * (card.0 + beside);
            let y = (y - least + top).round();
            match cell.kind {
                Kind::Card(part) => {
                    self.at[parts[part]] = (x, y);
                    end = f64::max(end, y + card.1);
                }
                Kind::Passing { from, to } => {
                    let way = self.over.entry((parts[from], parts[to])).or_default();
                    way.push((x + card.0 / 2.0, y + passing / 2.0));
                    end = f64::max(end, y + passing);
                }
            }
        }
        for way in self.over.values_mut() {
            way.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        end
    }
}

/// Takes out what leads back, so that everything leads on. Returns the parts
/// in an order in which each comes before those it leads to.
fn straighten(next: &mut [Vec<usize>]) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        Now,
        Done,
    }
    let mut seen = vec![Seen::No; next.len()];
    let mut order = Vec::with_capacity(next.len());
    for first in 0..next.len() {
        if seen[first] != Seen::No {
            continue;
        }
        seen[first] = Seen::Now;
        let mut path = vec![(first, 0)];
        while let Some((part, step)) = path.last_mut() {
            let part = *part;
            let Some(&to) = next[part].get(*step) else {
                seen[part] = Seen::Done;
                order.push(part);
                path.pop();
                continue;
            };
            match seen[to] {
                Seen::Now => {
                    next[part].remove(*step);
                }
                Seen::Done => *step += 1,
                Seen::No => {
                    *step += 1;
                    seen[to] = Seen::Now;
                    path.push((to, 0));
                }
            }
        }
    }
    order.reverse();
    order
}

#[derive(Clone, Copy)]
enum Kind {
    Card(usize),
    /// A way passes here.
    Passing {
        from: usize,
        to: usize,
    },
}

struct Cell {
    kind: Kind,
    column: usize,
    /// What leads here, in the column before.
    before: Vec<usize>,
    /// Where it leads, in the column after.
    after: Vec<usize>,
}

struct Columns {
    spacing: Spacing,
    cells: Vec<Cell>,
    /// The cells of each column, from the top.
    columns: Vec<Vec<usize>>,
}

impl Columns {
    fn new(spacing: Spacing, order: &[usize], next: &[Vec<usize>]) -> Self {
        let mut column = vec![0; next.len()];
        for &part in order {
            for &to in &next[part] {
                column[to] = column[to].max(column[part] + 1);
            }
        }
        let mut cells: Vec<Cell> = (0..next.len())
            .map(|part| Cell {
                kind: Kind::Card(part),
                column: column[part],
                before: Vec::new(),
                after: Vec::new(),
            })
            .collect();
        let count = column.iter().max().map_or(0, |last| last + 1);
        let mut columns = vec![Vec::new(); count];
        for &part in order {
            columns[column[part]].push(part);
        }
        for &from in order {
            for &to in &next[from] {
                let mut last = from;
                let between = columns.iter_mut().enumerate();
                for (at, cards) in between.take(column[to]).skip(column[from] + 1) {
                    cells.push(Cell {
                        kind: Kind::Passing { from, to },
                        column: at,
                        before: vec![last],
                        after: Vec::new(),
                    });
                    let cell = cells.len() - 1;
                    cells[last].after.push(cell);
                    cards.push(cell);
                    last = cell;
                }
                cells[last].after.push(to);
                cells[to].before.push(last);
            }
        }
        Self {
            spacing,
            cells,
            columns,
        }
    }

    fn height(&self, cell: usize) -> f64 {
        match self.cells[cell].kind {
            Kind::Card(_) => self.spacing.card.1,
            Kind::Passing { .. } => self.spacing.passing,
        }
    }

    /// Sorts each column by what its cells are connected to, back and forth,
    /// and keeps the order with the fewest crossings.
    fn untangle(&mut self) {
        const ROUNDS: usize = 12;
        let mut best = self.columns.clone();
        let mut fewest = self.crossings();
        for round in 0..ROUNDS {
            if fewest == 0 {
                break;
            }
            let forth = round % 2 == 0;
            let count = self.columns.len();
            for step in 1..count {
                let column = if forth { step } else { count - 1 - step };
                let beside = if forth { column - 1 } else { column + 1 };
                let rank = ranks(&self.columns[beside], self.cells.len());
                let cells = &self.cells;
                let mean = |cell: usize, own: usize| {
                    let cell = &cells[cell];
                    let links = if forth { &cell.before } else { &cell.after };
                    match links.len() {
                        0 => own as f64,
                        many => links.iter().map(|l| rank[*l]).sum::<usize>() as f64 / many as f64,
                    }
                };
                let mut sorted: Vec<(f64, usize)> = self.columns[column]
                    .iter()
                    .enumerate()
                    .map(|(own, cell)| (mean(*cell, own), *cell))
                    .collect();
                sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.columns[column] = sorted.into_iter().map(|(_, cell)| cell).collect();
            }
            let crossings = self.crossings();
            if crossings < fewest {
                fewest = crossings;
                best.clone_from(&self.columns);
            }
        }
        self.columns = best;
    }

    /// How many pairs of connections cross.
    fn crossings(&self) -> usize {
        let mut crossings = 0;
        for pair in self.columns.windows(2) {
            let rank = ranks(&pair[1], self.cells.len());
            // Counted from the top: what came before and ends further down.
            let mut ends: Vec<usize> = Vec::new();
            for cell in &pair[0] {
                let mut own: Vec<usize> =
                    self.cells[*cell].after.iter().map(|l| rank[*l]).collect();
                own.sort_unstable();
                for end in &own {
                    crossings += ends.len() - ends.partition_point(|other| other <= end);
                }
                for end in own {
                    let at = ends.partition_point(|other| *other <= end);
                    ends.insert(at, end);
                }
            }
        }
        crossings
    }

    /// The top edge of every cell: as near to what it is connected to as the
    /// others of its column let it.
    fn stack(&self) -> Vec<f64> {
        const ROUNDS: usize = 16;
        let mut middle = vec![0.0; self.cells.len()];
        for column in &self.columns {
            let mut y = 0.0;
            for cell in column {
                let height = self.height(*cell);
                middle[*cell] = y + height / 2.0;
                y += height + self.spacing.below;
            }
        }
        for round in 0..ROUNDS {
            let forth = round % 2 == 0;
            let count = self.columns.len();
            for step in 0..count {
                let column = &self.columns[if forth { step } else { count - 1 - step }];
                let wanted: Vec<f64> = column
                    .iter()
                    .map(|cell| {
                        let Cell { before, after, .. } = &self.cells[*cell];
                        // To and fro everything lines up along the whole
                        // story; at last each stands between its two sides.
                        let (before, after): (&[usize], &[usize]) = match round {
                            _ if round + 2 >= ROUNDS => (before, after),
                            _ if forth => (before, &[]),
                            _ => (&[], after),
                        };
                        let links = || before.iter().chain(after);
                        match links().count() {
                            0 => middle[*cell],
                            many => links().map(|l| middle[*l]).sum::<f64>() / many as f64,
                        }
                    })
                    .collect();
                for (cell, y) in column.iter().zip(self.fit(column, &wanted)) {
                    middle[*cell] = y;
                }
            }
        }
        let cells = middle.into_iter().enumerate();
        cells.map(|(cell, y)| y - self.height(cell) / 2.0).collect()
    }

    /// The places nearest to `wanted` at which the cells of a column do not
    /// touch: cells that would are moved together, each by its share.
    fn fit(&self, column: &[usize], wanted: &[f64]) -> Vec<f64> {
        /// Cells that stand close, by the place of the first.
        struct Group {
            sum: f64,
            count: usize,
        }
        let mut offsets = Vec::with_capacity(column.len());
        let mut offset = 0.0;
        for (i, cell) in column.iter().enumerate() {
            if let Some(above) = i.checked_sub(1).map(|above| column[above]) {
                let heights = self.height(above) + self.height(*cell);
                offset += heights / 2.0 + self.spacing.below;
            }
            offsets.push(offset);
        }
        let mut groups: Vec<Group> = Vec::new();
        for (wanted, offset) in wanted.iter().zip(&offsets) {
            let mut group = Group {
                sum: wanted - offset,
                count: 1,
            };
            while let Some(above) = groups.last() {
                if above.sum / above.count as f64 <= group.sum / group.count as f64 {
                    break;
                }
                group.sum += above.sum;
                group.count += above.count;
                groups.pop();
            }
            groups.push(group);
        }
        let starts = groups
            .iter()
            .flat_map(|group| std::iter::repeat_n(group.sum / group.count as f64, group.count));
        starts
            .zip(&offsets)
            .map(|(start, offset)| start + offset)
            .collect()
    }
}

/// The place of each cell in a column, by cell.
fn ranks(column: &[usize], cells: usize) -> Vec<usize> {
    let mut ranks = vec![0; cells];
    for (rank, cell) in column.iter().enumerate() {
        ranks[*cell] = rank;
    }
    ranks
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: Spacing = Spacing {
        card: (100.0, 60.0),
        beside: 40.0,
        below: 20.0,
        passing: 10.0,
        apart: 50.0,
        lane: 4.0,
    };

    #[test]
    fn parts_stand_in_columns_and_ways_pass_between() {
        // 0 leads to 1 and 2, 1 past the column of 2 to 3; 4 is lost.
        let links = [(0, 1), (0, 2), (2, 3), (1, 3), (0, 3), (3, 0), (4, 3)];
        let laid = Layout::new(SPACING, &[true, true, true, true, false], Some(0), &links);
        let column = |part: usize| laid.at[part].0 / 140.0;
        assert_eq!(
            (column(0), column(1), column(2), column(3)),
            (0.0, 1.0, 1.0, 2.0)
        );
        assert_eq!(laid.over[&(0, 3)].len(), 1);
        // Below everything, and what it leads to is reached over the gap.
        assert!(laid.at[4].1 >= laid.at[3].1 + 60.0 + 50.0);
        assert_eq!(laid.over[&(4, 3)].len(), 1);
        assert_eq!(Layout::new(SPACING, &[], None, &[]), Layout::default());
    }

    #[test]
    fn crossings_are_counted() {
        let columns = |next: &[Vec<usize>]| Columns::new(SPACING, &[0, 1, 2, 3], next);
        // 0 and 1 lead to 2 and 3, once straight and once across.
        let straight = columns(&[vec![2], vec![3], vec![], vec![]]);
        assert_eq!(straight.crossings(), 0);
        let mut across = columns(&[vec![3], vec![2], vec![], vec![]]);
        assert_eq!(across.crossings(), 1);
        across.untangle();
        assert_eq!(across.crossings(), 0);
        let all = columns(&[vec![2, 3], vec![2, 3], vec![], vec![]]);
        assert_eq!(all.crossings(), 1);
    }
}
