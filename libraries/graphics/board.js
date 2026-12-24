import { gp, instruments, ui } from "@gemma/core";
import { data, markup, transform } from "./drawing.js";
import { flatten } from "./knots.js";

export const pitch = 22, scaleHeight = 25;
const sizes = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000];

export const squareRule = value => Number.isFinite(value) && value > 0;
squareRule.message = "expected a number above zero";

export function view({ width, height, square, scale = pitch / square, center = [0, 0] }) {
  const x0 = width / 2 - center[0] * scale, y0 = height / 2 + center[1] * scale;
  return {
    scale, center, matrix: [scale, 0, 0, -scale, x0, y0],
    at: ([x, y]) => [x0 + x * scale, y0 - y * scale],
    from: ([x, y]) => [(x - x0) / scale, (y0 - y) / scale],
  };
}

export function around(box, size, rim) {
  if (!box) return view({ ...size, square: 100 });
  const [left, bottom, right, top] = box, scale = Math.min((size.width - 2 * rim) / (right - left), (size.height - 2 * rim) / (top - bottom));
  return view({ ...size, center: [(left + right) / 2, (bottom + top) / 2], scale: Number.isFinite(scale) ? scale : 1 });
}

export function settle(value, square, fine) {
  const step = square / (fine ? 200 : 20);
  return Number((Math.round(value / step) * step).toFixed(6)) || 0;
}

export const blank = ({ draw }, { width, height }) => draw.rect(0, 0, width, height, { fill: gp.linear("#f7f3e4", "#ebe6d2") });
export function paper(p, { width, height }) {
  const { path } = p;
  blank(p, { width, height });
  let grid = "";
  for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 1V${height}`;
  for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M1 ${y}H${width - 1}`;
  path(grid, "#5f97a83d", 0.8);
  path(`M${width / 2} 1V${height}M1 ${height / 2}H${width - 1}`, "#5c6f7680", 1);
}

export function checks({ draw }, x, y, width, height, size) {
  draw.rect(x, y, width, height, { fill: "#d9dedf" });
  const right = x + width, bottom = y + height;
  let dark = "";
  for (let y0 = y + height / 2 % size - size, row = 0; y0 < bottom; y0 += size, row++)
    for (let x0 = x + width / 2 % size - size + (row % 2) * size; x0 < right; x0 += 2 * size) {
      const [l, t, r, b] = [Math.max(x, x0), Math.max(y, y0), Math.min(right, x0 + size), Math.min(bottom, y0 + size)];
      if (r > l && b > t) dark += `M${l} ${t}H${r}V${b}H${l}Z`;
    }
  if (dark) draw.path(dark, { fill: "#b9c2c4" });
}

export function glass(p, { width, height }) {
  checks(p, 0, 0, width, height, pitch);
}

export function picture(drawings, { width, height }, options) {
  const images = drawings.map(drawing => gp.svg(`<svg viewBox="0 0 ${width} ${height}">` +
    `${markup(drawing, { width, height, ...options })}</svg>`, { width, height }));
  return gp.div().absolute().left(1).top(1).size(width - 2, height - 1).overflowHidden()
    .children(images.map(image => image.absolute().left(-1).top(-1).size(width, height)));
}

const rim = 30;
export function clip(points, { width, height }, closed = false) {
  let lines = [points];
  for (const [axis, sign, limit] of [[0, -1, rim], [0, 1, width + rim], [1, -1, rim], [1, 1, height + rim]]) {
    lines = lines.flatMap(line => {
      const pieces = closed ? [[]] : [], inside = p => limit - sign * p[axis];
      let open = closed;
      line.forEach((p, i) => {
        const q = i ? line[i - 1] : closed ? line.at(-1) : null, d = inside(p), e = q && inside(q);
        if (q && d * e < 0) {
          const t = e / (e - d), cross = [q[0] + (p[0] - q[0]) * t, q[1] + (p[1] - q[1]) * t];
          if (open) pieces.at(-1).push(cross);
          else pieces.push([cross]), open = true;
        }
        if (d < 0) open = closed;
        else if (open) pieces.at(-1).push(p);
        else pieces.push([p]), open = true;
      });
      return pieces;
    });
  }
  return lines.filter(line => line.length > 1);
}

export function outline({ draw }, path, { matrix }, size, color, { trace = false } = {}) {
  if (!path?.contours.length) return;
  const shown = transform(path, matrix), knots = shown.contours.flatMap(contour => contour.knots);
  const fill = { fill: instruments.tint(color, -0.2) + "2e", nonzero: true };
  const stroke = trace ? { stroke: "#8a979b", strokeWidth: 1.3, round: true }
    : { stroke: instruments.tint(color, -0.5), strokeWidth: 2.2, round: true };
  if (knots.length < 2000 && knots.every(knot => knot.every(n => Math.abs(n) < 1e5))) {
    const closed = { contours: trace ? [] : shown.contours.filter(contour => contour.closed) };
    if (closed.contours.length) draw.path(data(closed), fill);
    return draw.path(data(shown), stroke);
  }
  const lines = flatten(shown, 0.2).flatMap(({ closed, points }) => {
    const kept = [];
    let last, left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
    for (const p of points) {
      const [x, y] = p;
      if (last && !(Math.hypot(x - last[0], y - last[1]) > 0.5)) continue;
      kept.push(last = p);
      left = Math.min(left, x), right = Math.max(right, x), top = Math.min(top, y), bottom = Math.max(bottom, y);
    }
    if (right < -rim || left > size.width + rim || bottom < -rim || top > size.height + rim) return [];
    const whole = left >= -rim && right <= size.width + rim && top >= -rim && bottom <= size.height + rim;
    return { closed, whole, points: closed && kept.length > 1 ? [...kept, kept[0]] : kept };
  });
  const cut = ({ whole, points }, closed) => !whole ? clip(points, size, closed) : points.length > 1 ? [points] : [];
  const areas = trace ? [] : lines.filter(line => line.closed).flatMap(({ whole, points }) => cut({ whole, points: points.slice(1) }, true));
  if (areas.length && areas.reduce((sum, line) => sum + line.length + 1, 0) < 8000) draw.path(areas.map(line => gp.trail(line, true)).join(""), fill);
  for (const shape of lines) for (const line of cut(shape, false))
    for (let i = 0; i < line.length - 1; i += 4000) draw.path(gp.trail(line.slice(i, i + 4001)), stroke);
}

export function pin({ draw, line, cast }, [x, y], { r = 6.5, locked = false, cross = false, dot = instruments.ivory } = {}) {
  const { linear } = gp;
  draw.circle(x, y, r, { fill: locked ? "#6f7c80" : "#0f1416", shadow: cast(1.3) });
  draw.circle(x, y, r - 0.9, { fill: locked ? linear("#e4e9e9", "#98a4a8") : linear("#626d72", "#1a2023") });
  const color = locked ? "#59666b" : dot;
  if (cross) {
    line(x - r * 0.5, y, x + r * 0.5, y, color, 1.5);
    line(x, y - r * 0.5, x, y + r * 0.5, color, 1.5);
  } else draw.circle(x, y, r * 0.33, { fill: color });
}

function stepped(squares, square, by) {
  const i = squares.findIndex(n => n >= square);
  return squares[Math.max(0, Math.min(squares.length - 1, i + by))];
}

export const rescale = ({ config, data }) => ({ square: stepped(sizes, config.square, data.by) });

function key(label, press) {
  const face = gp.canvas(({ draw }) => {
    draw.rect(0, 0, 26, 19, { radius: 4, fill: "#20272a" });
    draw.rect(1, 1, 24, 16.6, { radius: 3, fill: gp.linear("#fffef8", "#cfcfc7"), stroke: "#fbfaf4", strokeWidth: 0.7 });
    instruments.magnifier(draw, 12, 8.4, label === "+", instruments.ink);
  }, { width: 26, height: 19 });
  return gp.div().absolute().size(26, 19).child(face)
    .child(gp.div().absolute().inset(0).rounded(4).hover({ bg: "#ffffff30" }).active({ bg: "#0b101330" }))
    .cursor("pointer").onPress(press);
}

export function grip([x, y], action, r = 11, data) {
  return gp.div().absolute().left(x - r).top(y - r).size(2 * r).cursor("grab").onDrag(ui.action(action, data));
}

export function slats() {
  const steel = gp.canvas(({ draw, width, height }) => {
    for (let i = 0; i < 3; i++) draw.rect(0, i * height / 3, width, height / 3 - 0.8, { fill: gp.linear("#f2f5f3", "#97a3a7") });
  }, { width: 100, height: 22 }).size("auto").absolute().inset(3);
  return gp.div().sizeFull().relative().rounded(4).bg("#202628").child(steel);
}

export function pan(color) {
  return gp.canvas(({ draw, width, height }) => {
    const x = 3.5, w = width - 2 * x, h = height - 2 * x;
    draw.rect(0, 0, width, height, { radius: 5, fill: gp.linear("#8f999c", "#f7f9f8") });
    draw.rect(1, 1, width - 2, height - 2, { radius: 4, fill: gp.linear("#fdfefd", "#d3d9da") });
    draw.rect(x, x, w, h, { radius: 3, fill: color ? "#e0e4e5" : gp.linear("#bcc4c6", "#eef1f0") });
    if (!color) return;
    if (color[3] < 1) {
      const step = h / 3;
      let dark = "";
      for (let row = 0; row < 3; row++)
        for (let at = row % 2 * step; at < w; at += 2 * step) dark += `M${x + at} ${x + row * step}h${Math.min(step, w - at)}v${step}H${x + at}Z`;
      draw.path(dark, { fill: "#a4adb0" });
    }
    draw.rect(x, x, w, h, { radius: 3, fill: gp.hex(color), stroke: "#1a202340", strokeWidth: 0.8 });
    draw.rect(x + 4, x + 3, w - 8, 2.2, { radius: 1.1, fill: "#ffffff52" });
  });
}

export function board({ width, height, square, squares = sizes, keys, sheet = paper, picture, note }, paint, parts = []) {
  const { linear } = gp, ruled = square !== undefined, tall = height + (ruled ? scaleHeight : 0);
  const step = by => keys ? ui.action(keys, { by }) : ui.set("square", stepped(squares, square, by));
  const layer = paint => instruments.face(width, tall, paint).absolute().inset(0);
  const front = layer(p => {
    const { draw, text } = p;
    if (note) {
      const wide = 13 * instruments.measure(note) + 16;
      draw.rect((width - wide) / 2, height / 2 - 10, wide, 20, { radius: 2, fill: "#f1ecdb" });
      p.note(note, { y: height / 2, color: instruments.legend });
    } else paint(p);
    if (!ruled) return p.lip(0, 0, width, height, { ends: 5 });
    p.lip(0, 0, width, height + 1, { ends: 5 });
    draw.rect(0, height, width, scaleHeight, { fill: "#39454a", shadow: { y: -1, blur: 2, color: "#0b101360" } });
    draw.rect(0, height + 1, width, scaleHeight - 1, { fill: linear("#fbfcfb", "#a9b4b7") });
    const y = height + scaleHeight / 2, name = "= " + square, wide = 7.4 * name.length;
    draw.rect(width / 2 - wide / 2 - 9, y - 5.5, 11, 11, { stroke: instruments.ink, strokeWidth: 1.2 });
    text(width / 2 - wide / 2 + 8, y + 4.6, name, instruments.ink, 13, "start");
  });
  const interior = gp.div().absolute().inset(1).overflowHidden().child(gp.div().absolute().inset(-1)
    .child(layer(p => sheet(p, { width, height }))).children(picture ? [picture] : []).child(front));
  return ui.fixed(width, tall, gp.div().sizeFull().relative()
    .child(interior)
    .child(layer(({ draw }) => draw.rect(0, 0, width, tall, { radius: 3, stroke: "#39454a", strokeWidth: 1.4 })))
    .children(parts)
    .children(ruled ? [key("−", step(-1)).left(5).top(height + 3), key("+", step(1)).right(5).top(height + 3)] : []));
}

export const strip = (label, key, prints) => ui.select(key, {
  options: Array.isArray(prints) ? prints : Object.keys(prints), labels: Object.values(prints), label, color: instruments.amber, wrap: false,
});

export function hairline({ draw }, path, { matrix }, { width, height }, { stroke = "#1a202366", ...paint } = {}) {
  const contours = transform(path, matrix).contours.filter(({ knots }) => [width, height].every((size, axis) => {
    const places = knots.map(knot => knot[axis]), low = Math.min(...places), high = Math.max(...places);
    return low < size && high > 0 && high - low < 1e5;
  }));
  const knots = contours.reduce((sum, contour) => sum + contour.knots.length, 0);
  if (knots && knots < 2000) draw.path(data({ contours }), { stroke, strokeWidth: 0.7, round: true, nonzero: true, ...paint });
}

export const proof = ({ draw, width, height }, ground = "#f1ecdb") =>
  draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: gp.fade(ground, 0.6) });
