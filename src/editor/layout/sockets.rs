use super::*;

#[derive(Clone)]
enum Line {
    Control,
    Fraction(f32),
    Offset(f32),
}

#[derive(Clone)]
struct Mount {
    input: Option<usize>,
    output: Option<usize>,
    line: Line,
}

impl Mount {
    fn new(spec: &gemma::Interface, input: Option<&str>, output: Option<&str>, line: Line) -> Self {
        let input = input.and_then(|key| {
            spec.inputs.get_index_of(key).or_else(|| {
                spec.variadic
                    .get_index_of(key)
                    .map(|i| spec.inputs.len() + i)
            })
        });
        let output = output.and_then(|key| spec.outputs.get_index_of(key));
        Self {
            input,
            output,
            line,
        }
    }

    fn y(&self, item: &WidgetLayout) -> Pixels {
        match self.line {
            Line::Control => item.axis(),
            Line::Fraction(f) => item.bounds.size.height * f,
            Line::Offset(y) => px(y),
        }
    }

    fn install(&self, ports: &mut PortLayout, y: f32) {
        if let Some(i) = self.input {
            ports.inputs[i] = Some(y);
        }
        if let Some(i) = self.output {
            ports.outputs[i] = Some(y);
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Sockets {
    mounts: Vec<Mount>,
    sides: [bool; 2],
}

impl Sockets {
    pub fn collect(spec: &gemma::Interface, widget: &Widget, item: &WidgetLayout) -> Self {
        let mut sockets = Self::default();
        for child in &item.children {
            sockets.include(child.sockets.sides);
        }
        let mut add = |input: Option<&str>, output: Option<&str>, line| {
            if input.is_none() && output.is_none() {
                return;
            }
            let mount = Mount::new(spec, input, output, line);
            sockets.include([mount.input.is_some(), mount.output.is_some()]);
            sockets.mounts.push(mount);
        };
        let mut widget = widget;
        while let Widget::Ports {
            ends,
            widget: child,
        } = widget
        {
            for end in ends {
                add(
                    end.input.as_deref(),
                    end.output.as_deref(),
                    end.at.map_or(Line::Control, Line::Fraction),
                );
            }
            widget = child;
        }
        if let Widget::Surface(s) = widget {
            s.root.visit(&mut |element| {
                for anchor in &element.anchors {
                    sockets.include([anchor.input.is_some(), anchor.output.is_some()]);
                }
            });
        }
        sockets
    }

    fn include(&mut self, sides: [bool; 2]) {
        for (side, occupied) in self.sides.iter_mut().zip(sides) {
            *side |= occupied;
        }
    }

    pub fn install(&self, item: &WidgetLayout, ports: &mut PortLayout, top: Pixels) {
        for mount in &self.mounts {
            mount.install(ports, f32::from(top + mount.y(item)));
        }
    }

    pub fn nested(spec: &gemma::Interface, anchor: &Anchor, ports: &mut PortLayout, y: f32) {
        Mount::new(
            spec,
            anchor.input.as_deref(),
            anchor.output.as_deref(),
            Line::Offset(y),
        )
        .install(ports, y);
    }

    pub fn columns(cells: &[WidgetLayout], requested: usize) -> usize {
        let fits = |count| {
            cells.chunks(count).all(|row| {
                let mut used = [false; 2];
                for cell in row {
                    for (used, occupied) in used.iter_mut().zip(cell.sockets.sides) {
                        if *used && occupied {
                            return false;
                        }
                        *used |= occupied;
                    }
                }
                true
            })
        };
        (2..=requested)
            .rev()
            .find(|&n| requested.is_multiple_of(n) && fits(n))
            .unwrap_or(1)
    }
}

#[derive(Clone, Copy)]
struct End {
    first: Pixels,
    last: Pixels,
    foot: Pixels,
}

impl End {
    fn join(&mut self, other: Self) {
        self.first = self.first.min(other.first);
        if other.last + other.foot > self.last + self.foot {
            (self.last, self.foot) = (other.last, other.foot);
        }
    }

    fn moved(self, by: Pixels) -> Self {
        Self {
            first: self.first + by,
            last: self.last + by,
            ..self
        }
    }
}

#[derive(Default)]
pub(super) struct Span {
    ends: [Option<End>; 2],
}

impl Span {
    fn join(&mut self, side: usize, end: End) {
        self.ends[side].get_or_insert(end).join(end);
    }

    pub fn include(&mut self, item: &WidgetLayout, top: Pixels, feet: &[Vec<f32>; 2]) {
        for mount in &item.sockets.mounts {
            let y = top + mount.y(item);
            for (side, index) in [mount.input, mount.output].into_iter().enumerate() {
                if let Some(index) = index {
                    let foot = px(feet[side][index]);
                    self.join(
                        side,
                        End {
                            first: y,
                            last: y,
                            foot,
                        },
                    );
                }
            }
        }
        let mut rows = Self::default();
        for child in &item.children {
            rows.include(child, top + child.bounds.top(), feet);
        }
        for (side, rows) in rows.ends.into_iter().enumerate() {
            if let Some(rows) = rows {
                self.join(side, rows);
            }
        }
    }

    pub fn place_after(&mut self, row: Self, mut top: Pixels) -> Pixels {
        for (above, next) in self.ends.iter().zip(row.ends) {
            if let (Some(above), Some(next)) = (above, next) {
                top = top.max(above.last + above.foot + px(PORT_RADIUS) - next.first);
            }
        }
        for (end, next) in self.ends.iter_mut().zip(row.ends) {
            *end = next.map(|next| next.moved(top)).or(*end);
        }
        top
    }
}
