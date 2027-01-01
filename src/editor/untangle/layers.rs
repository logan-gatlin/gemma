use std::cmp::Ordering;

const ACROSS: f32 = 110.;
const DOWN: f32 = 44.;
const APART: f32 = 154.;
pub const DETAIL: usize = 2048;
const PAIRS: usize = 250_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Card {
    fn around(cards: impl Iterator<Item = Self>) -> Self {
        cards
            .reduce(|a, b| {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                Self {
                    x,
                    y,
                    w: (a.x + a.w).max(b.x + b.w) - x,
                    h: (a.y + a.h).max(b.y + b.h) - y,
                }
            })
            .unwrap()
    }

    fn across(self) -> f32 {
        self.x + self.w * 0.5
    }

    fn down(self) -> f32 {
        self.y + self.h * 0.5
    }

    fn order(self, other: Self) -> Ordering {
        self.y
            .total_cmp(&other.y)
            .then_with(|| self.x.total_cmp(&other.x))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wire {
    pub from: usize,
    pub to: usize,
    pub out: f32,
    pub input: f32,
    pub late: bool,
    pub wireless: bool,
}

impl Wire {
    fn weight(self) -> usize {
        if self.wireless { 1 } else { 8 }
    }
}

#[derive(Default)]
pub struct Diagram {
    pub cards: Vec<Card>,
    pub wires: Vec<Wire>,
    pub moving: usize,
}

struct Part {
    ids: Vec<usize>,
    room: Card,
    before: Card,
}

impl Diagram {
    pub fn arrange(&mut self) {
        let n = self.moving;
        if n == 0 {
            return;
        }
        let before = self.cards.clone();
        if n > DETAIL || self.wires.len() > DETAIL || n.saturating_mul(self.wires.len()) > PAIRS {
            simple(&mut self.cards[..n], &self.wires);
        } else {
            self.pack(&before);
        }
        let old = Card::around(before[..n].iter().copied());
        let new = Card::around(self.cards[..n].iter().copied());
        let mut dx = old.across() - new.across();
        let mut dy = old.down() - new.down();
        if n < self.cards.len() {
            (dx, dy) = self.anchor(dx, dy);
        }
        for card in &mut self.cards[..n] {
            card.x += dx;
            card.y += dy;
        }
    }

    fn pack(&mut self, before: &[Card]) {
        let n = self.moving;
        let mut near = vec![vec![]; n];
        for wire in &self.wires {
            let (a, b) = (wire.from, wire.to);
            if a < n && b < n && a != b {
                near[a].push(b);
                near[b].push(a);
            }
        }
        let mut parts = vec![];
        let mut local = vec![usize::MAX; n];
        let mut seen = vec![false; n];
        for first in 0..n {
            if seen[first] {
                continue;
            }
            let mut ids = vec![first];
            seen[first] = true;
            let mut i = 0;
            while i < ids.len() {
                for &j in &near[ids[i]] {
                    if !seen[j] {
                        ids.push(j);
                        seen[j] = true;
                    }
                }
                i += 1;
            }
            ids.sort_unstable();
            for (i, &id) in ids.iter().enumerate() {
                local[id] = i;
            }
            let mut cards: Vec<_> = ids.iter().map(|&id| before[id]).collect();
            let old = Card::around(cards.iter().copied());
            if ids.len() > 1 {
                let wires = self
                    .wires
                    .iter()
                    .filter_map(|&wire| {
                        let from = *local.get(wire.from)?;
                        let to = *local.get(wire.to)?;
                        (from != usize::MAX && to != usize::MAX && from != to).then_some(Wire {
                            from,
                            to,
                            ..wire
                        })
                    })
                    .collect::<Vec<_>>();
                layout(&mut cards, &wires);
            }
            let room = Card::around(cards.iter().copied());
            for (&id, card) in ids.iter().zip(cards) {
                self.cards[id] = card;
                local[id] = usize::MAX;
            }
            parts.push(Part {
                ids,
                room,
                before: old,
            });
        }
        parts.sort_by(|a, b| a.before.order(b.before));
        let mut rows = parts.as_mut_slice();
        while let Some(first) = rows.first() {
            let end = rows.partition_point(|p| p.before.y <= first.before.y + 1.);
            let (row, rest) = rows.split_at_mut(end);
            row.sort_by(|a, b| a.before.x.total_cmp(&b.before.x));
            rows = rest;
        }
        let area: f32 = parts
            .iter()
            .map(|p| (p.room.w + APART) * (p.room.h + APART))
            .sum();
        let width = (area * 1.6).sqrt();
        let (mut x, mut y, mut bottom) = (0., 0., 0_f32);
        for part in parts {
            if x > 0. && x + part.room.w > width {
                x = 0.;
                y = bottom + APART;
            }
            for id in part.ids {
                let card = &mut self.cards[id];
                card.x = x + (card.x - part.room.x);
                card.y = y + (card.y - part.room.y);
            }
            x += part.room.w + APART;
            bottom = bottom.max(y + part.room.h);
        }
    }

    fn anchor(&self, mut x: f32, mut y: f32) -> (f32, f32) {
        let n = self.moving;
        let mut left = f32::NEG_INFINITY;
        let mut right = f32::INFINITY;
        let mut pins = vec![];
        for wire in &self.wires {
            if wire.wireless || (wire.from < n) == (wire.to < n) {
                continue;
            }
            let (a, b) = (self.cards[wire.from], self.cards[wire.to]);
            let across = a.x + a.w + ACROSS - b.x;
            let down = a.y + wire.out - b.y - wire.input;
            if wire.from < n {
                right = right.min(-across);
                pins.push(-down);
            } else {
                left = left.max(across);
                pins.push(down);
            }
        }
        if !pins.is_empty() {
            x = if left.is_finite() && right.is_finite() {
                (left + right) * 0.5
            } else if left.is_finite() {
                left
            } else {
                right
            };
            y = median(&mut pins);
        }
        let work = self.wires.len().saturating_mul(self.cards.len());
        if work > PAIRS || n.saturating_mul(self.cards.len() - n) > PAIRS {
            let fixed = Card::around(self.cards[n..].iter().copied());
            let block = Card::around(self.cards[..n].iter().copied());
            if x + block.x < fixed.x + fixed.w + DOWN && x + block.x + block.w + DOWN > fixed.x {
                let above = fixed.y - APART - block.h - block.y;
                let below = fixed.y + fixed.h + APART - block.y;
                if above < y && y < below {
                    y = if y - above < below - y { above } else { below };
                }
            }
            return (x, y);
        }
        let mut blocked = vec![];
        for a in &self.cards[..n] {
            for b in &self.cards[n..] {
                let l = b.x - a.x - a.w - DOWN;
                let r = b.x + b.w - a.x + DOWN;
                if l < x && x < r {
                    blocked.push((b.y - a.y - a.h - DOWN, b.y + b.h - a.y + DOWN));
                }
            }
        }
        for wire in &self.wires {
            if wire.wireless {
                continue;
            }
            let (a, b) = (self.cards[wire.from], self.cards[wire.to]);
            let moving = |id| f32::from(id < n);
            let (ma, mb) = (moving(wire.from), moving(wire.to));
            let (l, r) = (a.x + a.w + ma * x, b.x + mb * x);
            if l >= r {
                if ma == mb {
                    let top = a.y.min(b.y) - APART;
                    let bottom = (a.y + wire.out).max(b.y + wire.input) + DOWN;
                    for (id, card) in self.cards.iter().enumerate() {
                        let mc = moving(id);
                        let left = card.x + mc * x;
                        if ma == mc || left > l + ACROSS || left + card.w < r - ACROSS {
                            continue;
                        }
                        let low = top - card.y - card.h;
                        let high = bottom - card.y;
                        blocked.push(if ma == 0. { (low, high) } else { (-high, -low) });
                    }
                }
                continue;
            }
            for (id, card) in self.cards.iter().enumerate() {
                let mc = moving(id);
                if id == wire.from || id == wire.to || ma == mc && mb == mc {
                    continue;
                }
                let start = (card.x + mc * x).max(l);
                let end = (card.x + card.w + mc * x).min(r);
                if start >= end {
                    continue;
                }
                let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
                for at in [start, end] {
                    let t = ((at - l) / (r - l)).clamp(0.001, 0.999);
                    let line = (a.y + wire.out) * (1. - t) + (b.y + wire.input) * t;
                    let slope = (ma - mc) * (1. - t) + (mb - mc) * t;
                    for edge in [card.y - DOWN * 0.5, card.y + card.h + DOWN * 0.5] {
                        let limit = (edge - line) / slope;
                        lo = lo.min(limit);
                        hi = hi.max(limit);
                    }
                }
                blocked.push((lo, hi));
            }
        }
        blocked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let (mut low, mut high) = (y, y);
        for &(a, b) in &blocked {
            if a < high && high < b {
                high = b;
            }
        }
        for &(a, b) in blocked.iter().rev() {
            if a < low && low < b {
                low = a;
            }
        }
        (x, if y - low <= high - y { low } else { high })
    }
}

fn simple(cards: &mut [Card], wires: &[Wire]) {
    let n = cards.len();
    let mut next = vec![vec![]; n];
    let mut waits = vec![0usize; n];
    for wire in wires {
        if wire.from < n && wire.to < n && !wire.late && !wire.wireless {
            next[wire.from].push(wire.to);
            waits[wire.to] += 1;
        }
    }
    let mut ready: std::collections::VecDeque<_> = (0..n).filter(|&i| waits[i] == 0).collect();
    let mut rank = vec![0usize; n];
    let mut first = 0;
    for _ in 0..n {
        let i = ready.pop_front().unwrap_or_else(|| {
            while waits[first] == usize::MAX {
                first += 1;
            }
            first
        });
        waits[i] = usize::MAX;
        for &j in &next[i] {
            if waits[j] != usize::MAX {
                rank[j] = rank[j].max(rank[i] + 1);
                waits[j] -= 1;
                if waits[j] == 0 {
                    ready.push_back(j);
                }
            }
        }
    }
    let mut columns = vec![vec![]; rank.iter().max().unwrap() + 1];
    for (id, r) in rank.into_iter().enumerate() {
        columns[r].push(id);
    }
    stack(cards, &mut columns);
}

fn stack(cards: &mut [Card], columns: &mut [Vec<usize>]) {
    let mut x = 0.;
    for column in columns {
        column.sort_by(|&a, &b| cards[a].order(cards[b]));
        let width = column.iter().map(|&i| cards[i].w).fold(0., f32::max);
        let height = column.iter().map(|&i| cards[i].h + DOWN).sum::<f32>() - DOWN;
        let mut y = -height * 0.5;
        for &i in column.iter() {
            cards[i].x = x + (width - cards[i].w) * 0.5;
            cards[i].y = y;
            y += cards[i].h + DOWN;
        }
        x += width + ACROSS;
    }
}

fn ranks(n: usize, wires: &[Wire]) -> Vec<usize> {
    let mut incoming = vec![vec![]; n];
    let mut outgoing = vec![vec![]; n];
    let mut waits = vec![[0usize; 3]; n];
    for wire in wires {
        let kind = if wire.wireless {
            2
        } else {
            usize::from(wire.late)
        };
        waits[wire.to][kind] += 1;
        incoming[wire.to].push(wire);
        outgoing[wire.from].push((wire, kind));
    }
    let mut order = Vec::with_capacity(n);
    let mut pending = vec![true; n];
    while order.len() < n {
        let next = (0..n)
            .filter(|&i| pending[i])
            .min_by_key(|&i| waits[i])
            .unwrap();
        pending[next] = false;
        order.push(next);
        for &(wire, kind) in &outgoing[next] {
            waits[wire.to][kind] -= 1;
        }
    }
    let mut rank = vec![0; n];
    for &i in order.iter().rev() {
        for wire in &incoming[i] {
            if !pending[wire.from] {
                rank[wire.from] = rank[wire.from].max(rank[i] + 1);
            }
        }
        pending[i] = true;
    }
    let last = *rank.iter().max().unwrap();
    for r in &mut rank {
        *r = last - *r;
    }
    for &i in &order {
        let mut earliest = 0;
        let mut before = 0;
        for wire in &incoming[i] {
            if rank[wire.from] < rank[i] {
                earliest = earliest.max(rank[wire.from] + 1);
                before += wire.weight();
            }
        }
        let after: usize = outgoing[i]
            .iter()
            .filter(|(wire, _)| rank[wire.to] > rank[i])
            .map(|(wire, _)| wire.weight())
            .sum();
        if before > after {
            rank[i] = earliest;
        }
    }
    rank
}

#[derive(Clone, Copy)]
struct Link {
    other: usize,
    here: f32,
    there: f32,
    weight: usize,
}

#[derive(Default)]
struct Vertex {
    links: [Vec<Link>; 2],
    height: f32,
    y: f32,
    order: usize,
}

impl Vertex {
    fn join(all: &mut [Self], a: usize, b: usize, out: f32, input: f32, weight: usize) {
        all[a].links[1].push(Link {
            other: b,
            here: out,
            there: input,
            weight,
        });
        all[b].links[0].push(Link {
            other: a,
            here: input,
            there: out,
            weight,
        });
    }
}

fn median(values: &mut [f32]) -> f32 {
    values.sort_unstable_by(f32::total_cmp);
    (values[(values.len() - 1) / 2] + values[values.len() / 2]) * 0.5
}

fn place_order(column: &[usize], nodes: &mut [Vertex]) {
    for (i, &id) in column.iter().enumerate() {
        nodes[id].order = i;
    }
}

fn port(nodes: &[Vertex], link: &Link) -> f32 {
    let other = &nodes[link.other];
    other.order as f32 + link.there / other.height.max(1.)
}

fn switch(a: &Vertex, b: &Vertex, nodes: &[Vertex]) -> bool {
    let mut gain = 0isize;
    for side in 0..2 {
        for x in &a.links[side] {
            for y in &b.links[side] {
                let weight = (x.weight * y.weight) as isize;
                gain += match port(nodes, x).total_cmp(&port(nodes, y)) {
                    Ordering::Greater => weight,
                    Ordering::Less => -weight,
                    Ordering::Equal => 0,
                };
            }
        }
    }
    gain > 0
}

fn transpose(column: &mut [usize], nodes: &[Vertex], fixed: usize) {
    for i in 1..column.len() {
        for j in (1..=i).rev() {
            let (a, b) = (column[j - 1], column[j]);
            if a.max(b) < fixed || !switch(&nodes[a], &nodes[b], nodes) {
                break;
            }
            column.swap(j - 1, j);
        }
    }
}

fn sweep(columns: &mut [Vec<usize>], nodes: &mut [Vertex], side: usize) {
    for k in 0..columns.len() {
        let rank = if side == 0 { k } else { columns.len() - 1 - k };
        let column = &mut columns[rank];
        if column.len() < 2 {
            continue;
        }
        for &id in column.iter() {
            let links = &nodes[id].links[side];
            let mut values = links
                .iter()
                .filter(|l| l.weight > 1 || links.len() == 1)
                .map(|l| port(nodes, l))
                .collect::<Vec<_>>();
            nodes[id].y = if values.is_empty() {
                nodes[id].order as f32 + 0.5
            } else {
                median(&mut values)
            };
        }
        column.sort_by(|&a, &b| nodes[a].y.total_cmp(&nodes[b].y));
        transpose(column, nodes, 0);
        place_order(column, nodes);
    }
}

fn crossings(columns: &[Vec<usize>], nodes: &[Vertex]) -> usize {
    let mut cost = 0;
    for column in columns {
        let mut ends = vec![];
        for &id in column {
            let start = ends.len();
            for link in &nodes[id].links[1] {
                let y = port(nodes, link);
                for &(other, weight) in &ends[..start] {
                    if other > y {
                        cost += link.weight * weight;
                    }
                }
                for other in &nodes[id].links[1] {
                    if other.here < link.here && port(nodes, other) > y {
                        cost += link.weight * other.weight;
                    }
                }
                ends.push((y, link.weight));
            }
        }
    }
    cost
}

fn improve(columns: &mut [Vec<usize>], nodes: &mut [Vertex], mut least: usize) {
    let mut best = columns.to_vec();
    for k in 0..8 {
        if least == 0 {
            break;
        }
        sweep(columns, nodes, k % 2);
        let count = crossings(columns, nodes);
        if count < least {
            best.clone_from_slice(columns);
            least = count;
        }
    }
    columns.clone_from_slice(&best);
}

struct Block {
    first: usize,
    y: f32,
    weight: f32,
}

fn compact(column: &[usize], nodes: &mut [Vertex], round: usize) {
    let mut blocks: Vec<Block> = vec![];
    let mut offset = 0.;
    for (i, &id) in column.iter().enumerate() {
        let node = &nodes[id];
        let mut goals = vec![];
        let (mut sum, mut weight) = (0., 0.);
        for link in node.links[..if round == 0 { 1 } else { 2 }]
            .iter()
            .flatten()
        {
            let target = nodes[link.other].y + link.there - link.here;
            goals.push(target);
            sum += target * link.weight as f32;
            weight += link.weight as f32;
        }
        let aim = if goals.is_empty() {
            node.y
        } else if round >= 6 {
            median(&mut goals)
        } else {
            sum / weight
        };
        let mut block = Block {
            first: i,
            y: aim - offset,
            weight: weight.max(1.),
        };
        while blocks.last().is_some_and(|above| above.y > block.y) {
            let above = blocks.pop().unwrap();
            let both = block.weight + above.weight;
            block.y = (above.y * above.weight + block.y * block.weight) / both;
            block.first = above.first;
            block.weight = both;
        }
        blocks.push(block);
        offset += node.height + DOWN;
    }
    let mut end = column.len();
    for block in blocks.into_iter().rev() {
        for &id in column[block.first..end].iter().rev() {
            offset -= nodes[id].height + DOWN;
            nodes[id].y = block.y + offset;
        }
        end = block.first;
    }
}

fn layout(cards: &mut [Card], wires: &[Wire]) {
    let rank = ranks(cards.len(), wires);
    let mut columns = vec![vec![]; rank.iter().max().unwrap() + 1];
    let mut nodes: Vec<_> = cards
        .iter()
        .enumerate()
        .map(|(i, card)| {
            columns[rank[i]].push(i);
            Vertex {
                height: card.h,
                y: card.down(),
                ..Vertex::default()
            }
        })
        .collect();
    let spans = wires
        .iter()
        .map(|w| rank[w.to].saturating_sub(rank[w.from]))
        .sum::<usize>();
    if spans > DETAIL {
        stack(cards, &mut columns);
        return;
    }
    let mut bridges = vec![];
    for &wire in wires {
        let (a, b) = (wire.from, wire.to);
        if rank[a] >= rank[b] {
            continue;
        }
        let (mut prev, mut out) = (a, wire.out);
        for (r, column) in columns
            .iter_mut()
            .enumerate()
            .take(rank[b])
            .skip(rank[a] + 1)
        {
            let id = nodes.len();
            let t = (r - rank[a]) as f32 / (rank[b] - rank[a]) as f32;
            bridges.push((wire, t));
            nodes.push(Vertex::default());
            column.push(id);
            Vertex::join(&mut nodes, prev, id, out, 0., wire.weight());
            (prev, out) = (id, 0.);
        }
        Vertex::join(&mut nodes, prev, b, out, wire.input, wire.weight());
    }
    let mut loop_end = vec![false; nodes.len()];
    for wire in wires {
        if !wire.wireless && rank[wire.from] >= rank[wire.to] {
            loop_end[wire.from] = true;
            loop_end[wire.to] = true;
        }
    }
    order(&mut columns, &mut nodes, &bridges, cards.len(), &loop_end);
    position(cards, &columns, &mut nodes);
    clearance(cards, &columns, wires, &[]);
    straighten(cards, &columns, &nodes);
    if loop_end.iter().any(|&end| end) {
        let top = cards
            .iter()
            .map(|card| card.y)
            .fold(f32::INFINITY, f32::min);
        for column in &columns {
            let mut y = top;
            for &id in column.iter().take_while(|&&i| loop_end[i]) {
                cards[id].y = y;
                y += cards[id].h + DOWN;
            }
        }
        clearance(cards, &columns, wires, &loop_end);
    }
}

fn order(
    columns: &mut [Vec<usize>],
    nodes: &mut [Vertex],
    bridges: &[(Wire, f32)],
    real_count: usize,
    loop_end: &[bool],
) {
    for column in columns.iter_mut() {
        column.sort_by(|&a, &b| nodes[a].y.total_cmp(&nodes[b].y));
    }
    let mut best = columns.to_vec();
    let mut least = usize::MAX;
    loop {
        for column in columns.iter_mut() {
            column.sort_by_key(|&id| !loop_end[id]);
            let real = column.iter().filter(|&&i| i < real_count).count().max(1) as f32;
            for (j, &i) in column.iter().filter(|&&i| i < real_count).enumerate() {
                nodes[i].y = (j as f32 + 0.5) / real;
            }
            column.sort_by_key(|&i| if i < real_count { 0 } else { i });
        }
        for (j, &(wire, t)) in bridges.iter().enumerate() {
            let (a, b) = (wire.from, wire.to);
            nodes[real_count + j].y = nodes[a].y * (1. - t) + nodes[b].y * t;
        }
        for column in columns.iter_mut() {
            column.sort_by(|&a, &b| nodes[a].y.total_cmp(&nodes[b].y));
            place_order(column, nodes);
        }
        for column in columns.iter_mut().rev() {
            transpose(column, nodes, real_count);
            column.sort_by_key(|&id| !loop_end[id]);
            place_order(column, nodes);
        }
        let count = crossings(columns, nodes);
        if count >= least {
            columns.clone_from_slice(&best);
            break;
        }
        if count == 0 {
            break;
        }
        best.clone_from_slice(columns);
        least = count;
        improve(columns, nodes, count);
    }
}

fn position(cards: &mut [Card], columns: &[Vec<usize>], nodes: &mut [Vertex]) {
    for column in columns {
        let height = column.iter().map(|&i| nodes[i].height + DOWN).sum::<f32>() - DOWN;
        let mut y = -height * 0.5;
        for &i in column {
            nodes[i].y = y;
            y += nodes[i].height + DOWN;
        }
    }
    for round in 0..16 {
        for column in columns.iter().chain(columns.iter().rev()) {
            compact(column, nodes, round);
        }
    }
    let mut x = 0.;
    for column in columns {
        let width = column
            .iter()
            .filter_map(|&i| cards.get(i).map(|c| c.w))
            .fold(0., f32::max);
        let mut gap = ACROSS;
        for &i in column {
            let inputs = &nodes[i].links[0];
            if inputs.len() < 4 {
                continue;
            }
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            for link in inputs.iter().filter(|link| link.weight > 1) {
                let y = nodes[link.other].y + link.there - link.here;
                low = low.min(y);
                high = high.max(y);
            }
            gap = gap.max((high - low) * 0.15);
        }
        x += gap;
        for &i in column {
            if let Some(card) = cards.get_mut(i) {
                card.x = x + (width - card.w) * 0.5;
                card.y = nodes[i].y;
            }
        }
        x += width;
    }
}

fn straighten(cards: &mut [Card], columns: &[Vec<usize>], nodes: &[Vertex]) {
    for column in columns.iter().rev().chain(columns) {
        let mut above = f32::NEG_INFINITY;
        for (i, &id) in column.iter().enumerate() {
            if id >= cards.len() {
                continue;
            }
            let below = column[i + 1..]
                .iter()
                .find_map(|&j| cards.get(j))
                .map_or(f32::INFINITY, |next| next.y - DOWN - cards[id].h);
            let node = &nodes[id];
            let mut goals = node
                .links
                .iter()
                .flatten()
                .filter_map(|l| {
                    let other = cards.get(l.other)?;
                    (l.weight > 1).then_some(other.y + l.there - l.here)
                })
                .collect::<Vec<_>>();
            if !goals.is_empty() {
                goals.sort_unstable_by(f32::total_cmp);
                let y = cards[id].y;
                let [a, b] = [goals[(goals.len() - 1) / 2], goals[goals.len() / 2]];
                let goal = if (a - y).abs() <= (b - y).abs() { a } else { b };
                if goal >= above && goal <= below && (goal - y).abs() <= 10. {
                    cards[id].y = goal;
                }
            }
            above = cards[id].y + cards[id].h + DOWN;
        }
    }
}

fn clearance(cards: &mut [Card], columns: &[Vec<usize>], wires: &[Wire], pinned: &[bool]) {
    let mut gaps = vec![];
    for column in columns {
        let mut real = column.iter().copied().filter(|&i| i < cards.len());
        if let Some(mut a) = real.next() {
            for b in real {
                gaps.push((a, b));
                a = b;
            }
        }
    }
    let mut passes = vec![];
    for &wire in wires.iter().filter(|w| !w.wireless) {
        let (a, b) = (cards[wire.from], cards[wire.to]);
        let (l, r) = (a.x + a.w, b.x);
        if l >= r {
            continue;
        }
        for (id, card) in cards.iter().enumerate() {
            let start = card.x.max(l);
            let end = (card.x + card.w).min(r);
            if start >= end {
                continue;
            }
            let above = if start == l {
                card.y < a.y
            } else if end == r {
                card.y < b.y
            } else {
                let t = (card.across() - l) / (r - l);
                card.down() < (a.y + wire.out) * (1. - t) + (b.y + wire.input) * t
            };
            for x in [start, end] {
                if x > l && x < r {
                    passes.push((id, wire, (x - l) / (r - l), above));
                }
            }
        }
    }
    if passes.is_empty() {
        return;
    }
    let mut best = cards.to_vec();
    let mut least = f32::INFINITY;
    for _ in 0..96 {
        let mut cost = 0.;
        for &(id, wire, t, above) in &passes {
            let (a, b) = (wire.from, wire.to);
            let line = (cards[a].y + wire.out) * (1. - t) + (cards[b].y + wire.input) * t;
            let shift = if above {
                (line - cards[id].y - cards[id].h - 22.).min(0.)
            } else {
                (line - cards[id].y + 22.).max(0.)
            };
            if shift == 0. {
                continue;
            }
            cost += shift.abs();
            if !pinned.is_empty() {
                match (pinned[a], pinned[id], pinned[b]) {
                    (true, true, false) if t > 0.1 => cards[b].y -= shift / t,
                    (false, true, true) if t < 0.9 => cards[a].y -= shift / (1. - t),
                    (false, true, false) => {
                        cards[a].y -= shift;
                        cards[b].y -= shift;
                    }
                    _ => cards[id].y += shift,
                }
                continue;
            }
            let move_by = 1.5 * shift / (1. + t * t + (1. - t) * (1. - t));
            cards[id].y += move_by;
            cards[a].y -= move_by * (1. - t);
            cards[b].y -= move_by * t;
        }
        for &(a, b) in gaps.iter().rev().chain(&gaps) {
            let close = (cards[a].y + cards[a].h + DOWN - cards[b].y).max(0.) * 0.75;
            cards[a].y -= close;
            cards[b].y += close;
        }
        if cost < least {
            least = cost;
            best.copy_from_slice(cards);
        }
        if cost < 0.1 {
            break;
        }
    }
    cards.copy_from_slice(&best);
    for (a, b) in gaps {
        cards[b].y = cards[b].y.max(cards[a].y + cards[a].h + DOWN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(x: f32, y: f32, h: f32) -> Card {
        Card { x, y, w: 320., h }
    }

    fn cable(from: usize, to: usize, out: f32, input: f32) -> Wire {
        Wire {
            from,
            to,
            out,
            input,
            late: false,
            wireless: false,
        }
    }

    #[test]
    fn a_dense_graph_still_reads_from_left_to_right() {
        let n = 200;
        let mut graph = Diagram {
            cards: vec![card(50., 100., 140.); n],
            wires: (1..n)
                .flat_map(|b| (0..b).map(move |a| cable(a, b, 60., 70.)))
                .collect(),
            moving: n,
        };
        graph.arrange();
        assert!(
            graph
                .cards
                .windows(2)
                .all(|pair| pair[0].x + pair[0].w < pair[1].x)
        );
        let first = graph.cards.clone();
        graph.arrange();
        assert_eq!(first, graph.cards);
    }

    #[test]
    fn aligns_sockets_along_a_chain_and_preserves_the_middle() {
        let mut graph = Diagram {
            cards: vec![
                card(500., 20., 120.),
                card(150., -25., 400.),
                card(0., -100., 300.),
            ],
            wires: vec![cable(0, 1, 80., 350.), cable(1, 2, 60., 120.)],
            moving: 3,
        };
        let before = Card::around(graph.cards.iter().copied());
        graph.arrange();
        for wire in &graph.wires {
            let (a, b) = (graph.cards[wire.from], graph.cards[wire.to]);
            assert!(a.x + a.w < b.x);
            assert!((a.y + wire.out - b.y - wire.input).abs() < 0.01);
        }
        let after = Card::around(graph.cards.iter().copied());
        assert_eq!(before.across(), after.across());
        assert_eq!(before.down(), after.down());
    }

    #[test]
    fn a_long_bank_of_inputs_reads_in_port_order() {
        let mut cards = vec![card(0., 0., 1250.)];
        let mut wires = vec![];
        for i in 1..=14 {
            cards.push(card(10., -300. * i as f32, 75. + i as f32 * 8.));
            wires.push(cable(i, 0, 40., 80. * i as f32));
        }
        let mut graph = Diagram {
            cards,
            wires,
            moving: 15,
        };
        graph.arrange();
        assert!(
            graph.cards[1..]
                .windows(2)
                .all(|pair| pair[0].y + pair[0].h < pair[1].y)
        );
        let first = graph.cards.clone();
        graph.arrange();
        assert_eq!(first, graph.cards);
    }

    #[test]
    fn a_return_cable_keeps_its_clear_way_over_the_branch() {
        let mut back = cable(1, 0, 60., 50.);
        back.late = true;
        let mut graph = Diagram {
            cards: (1..=4)
                .rev()
                .map(|i| card(100., 100. * i as f32, 230.))
                .collect(),
            wires: vec![
                cable(0, 1, 60., 50.),
                cable(0, 2, 60., 50.),
                cable(0, 3, 60., 50.),
                cable(1, 2, 60., 80.),
                back,
            ],
            moving: 4,
        };
        graph.arrange();
        let first = graph.cards.clone();
        assert!(first[0].x < first[1].x && first[1].x < first[2].x);
        assert_eq!(first[0].y, first[1].y);
        assert!(first[1].y + first[1].h < first[3].y);
        graph.arrange();
        for (a, b) in first.iter().zip(&graph.cards) {
            assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01);
        }
    }

    #[test]
    fn a_selection_clears_stationary_cards_and_their_cable() {
        let mut graph = Diagram {
            cards: vec![
                card(50., 0., 170.),
                card(-100., 0., 170.),
                card(-650., 0., 230.),
                card(800., 0., 230.),
            ],
            wires: vec![cable(0, 1, 90., 90.), cable(2, 3, 110., 110.)],
            moving: 2,
        };
        let fixed = graph.cards[2..].to_vec();
        graph.arrange();
        assert_eq!(graph.cards[2..], fixed);
        for card in &graph.cards[..2] {
            assert!(card.y > 110. || card.y + card.h < 110.);
        }
        let first = graph.cards.clone();
        graph.arrange();
        assert_eq!(first, graph.cards);
    }
}
