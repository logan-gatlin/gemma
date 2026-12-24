use super::*;

enum Line {
    Control,
    Fraction(f32),
    Offset(f32),
    Parked(f32),
}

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
            Line::Parked(y) => item.tray.unwrap_or_default().lip() + px(y),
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

#[derive(Default)]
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
        if !item.folded.is_empty() {
            for (i, pair) in item.folded.iter().enumerate() {
                add(
                    pair.input.as_deref(),
                    pair.output.as_deref(),
                    Line::Parked((i as f32 + 0.5) * CONTROL_HEIGHT),
                );
            }
            return sockets;
        }
        let mut widget = widget;
        while let Widget::Ports {
            input,
            output,
            at,
            widget: child,
            ..
        } = widget
        {
            add(
                input.as_deref(),
                output.as_deref(),
                at.map_or(Line::Control, Line::Fraction),
            );
            widget = child;
        }
        match widget {
            Widget::VectorEditor { channels, control } => {
                for (i, pair) in channels.iter().enumerate() {
                    let row = i + usize::from(control.resizable);
                    let y = CONTROL_HEIGHT * 0.5 + row as f32 * (CONTROL_HEIGHT + GAP);
                    add(
                        pair.input.as_deref(),
                        pair.output.as_deref(),
                        Line::Offset(y),
                    );
                }
            }
            Widget::Weights { inputs, .. } => {
                for (row, key) in inputs.iter().enumerate() {
                    add(Some(key), None, Line::Offset((row as f32 + 0.5) * ROW));
                }
            }
            Widget::Surface(s) => s.root.visit(&mut |element| {
                for anchor in &element.anchors {
                    sockets.include([anchor.input.is_some(), anchor.output.is_some()]);
                }
            }),
            _ => {}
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

#[derive(Default)]
pub(super) struct Span {
    ends: [Option<(Pixels, Pixels)>; 2],
}

impl Span {
    pub fn include(&mut self, item: &WidgetLayout, top: Pixels) {
        for mount in &item.sockets.mounts {
            let mut y = mount.y(item);
            if matches!(mount.line, Line::Parked(_)) {
                y = y.min(item.bounds.size.height - px(CONTROL_HEIGHT * 0.5));
            }
            let y = top + y;
            for (end, index) in self.ends.iter_mut().zip([mount.input, mount.output]) {
                if index.is_some() {
                    let (first, last) = end.get_or_insert((y, y));
                    *first = (*first).min(y);
                    *last = (*last).max(y);
                }
            }
        }
        let end = top + item.tray.map_or(px(f32::MAX), |_| item.axis());
        let mut rows = Self::default();
        for child in &item.children {
            rows.include(child, top + child.bounds.top());
        }
        for (side, rows) in self.ends.iter_mut().zip(rows.ends) {
            if let Some((first, last)) = rows {
                let (above, below) = side.get_or_insert((first.min(end), last.min(end)));
                *above = (*above).min(first);
                *below = (*below).max(last.min(end));
            }
        }
    }

    pub fn place_after(&mut self, row: Self, mut top: Pixels) -> Pixels {
        for (above, next) in self.ends.iter().zip(row.ends) {
            if let (Some((_, previous)), Some((first, _))) = (above, next) {
                top = top.max(*previous + px(2. * PORT_RADIUS) - first);
            }
        }
        for (end, next) in self.ends.iter_mut().zip(row.ends) {
            if let Some((first, last)) = next {
                *end = Some((top + first, top + last));
            }
        }
        top
    }
}
