import { clamp, gp, instruments, memo, rangeOf, ui, vectors } from "@gemma/core";
import { data, markup, once } from "./drawing.js";
import { flatten, mapped } from "./knots.js";

export const pitch = 22;
export const scaleHeight = 25;

export function squareRule(square) {
  if (!(square > 0 && square < Infinity)) throw "A square needs a size above 0";
}

export const view = ({ square, ...size }) => gp.view(size, pitch / square);
export function around(box, size, rim) {
  if (!box) return view({ ...size, square: 100 });
  const [left, bottom, right, top] = box;
  return gp.fit([right - left, top - bottom], size, rim, [(left + right) / 2, (bottom + top) / 2]);
}

const farthest = memo(() => ({ need: 0 }));
export const limits = ({ width, height }, square) => [width, height].map(room => Math.floor(room / pitch - 1) / 2 * square);
export function fitted(config, box, size) {
  const need = box && Math.max(...limits(size, 1).map((limit, i) => Math.abs(clamp(0, box[i], box[i + 2])) / limit)) || 0, last = farthest(config);
  last.need = Math.max(last.need, need);
  return { ...instruments.ruling(config.square, need), square: instruments.ruling(config.square, last.need).square };
}
export const kept = (n, limit, from = 0) => ({ min: Math.min(n, -limit - from), max: Math.max(n, limit - from) });
export const slid = size => ({ start: { position }, dx, dy, moved, data: { square } }) => {
  const most = limits(size, square);
  return dx || dy ? { position: [dx, -dy].map((way, i) => moved(position[i], way, square / pitch, kept(position[i], most[i]))), square } : {};
};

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

export const glass = ({ draw }, { width, height }) => draw.checks(0, 0, width, height, pitch);

export function picture(drawings, { width, height }, options) {
  const images = drawings.map(drawing => gp.svg(`<svg viewBox="0 0 ${width} ${height}">` +
    `${markup(drawing, { width, height, ...options })}</svg>`, { width, height }));
  return gp.div().absolute().left(1).top(1).size(width - 2, height - 1).overflowHidden()
    .children(images.map(image => image.absolute().left(-1).top(-1)));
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
  const shown = mapped(path, matrix), knots = shown.contours.flatMap(contour => contour.knots);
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

export function pin({ draw, line, bead }, [x, y], { r = 6.5, locked = false, cross = false, dot = instruments.ivory } = {}) {
  const ink = bead(x, y, r, locked), color = locked ? ink : dot;
  if (cross) {
    line(x - r * 0.5, y, x + r * 0.5, y, color, 1.5);
    line(x, y - r * 0.5, x, y + r * 0.5, color, 1.5);
  } else draw.circle(x, y, r * 0.33, { fill: color });
}

export function hub({ draw }, [x, y], color) {
  draw.circle(x, y, 3.4, { fill: "#0b1013b0" });
  draw.circle(x, y, 2.4, { fill: color });
}

export function arrow({ draw, line }, from, to, color, weight = 2.4) {
  const { minus, plus, unit } = vectors, way = minus(to, from), length = Math.hypot(...way);
  if (length < 1) return;
  const [x, y] = unit(way), head = Math.min(8, length), at = (back, aside) => plus(to, [x * back - y * aside, y * back + x * aside], -head);
  line(...from, ...at(0.7, 0), color, weight);
  draw.path(gp.trail([to, at(1, 0.5), at(1, -0.5)], true), { fill: color });
}

export function slats() {
  const steel = gp.canvas(({ draw, width, height }) => {
    for (let i = 0; i < 3; i++) draw.rect(0, i * height / 3, width, height / 3 - 0.8, { fill: gp.linear("#f2f5f3", "#97a3a7") });
  }, { width: 100, height: 22 }).size("auto").absolute().inset(3);
  return gp.div().sizeFull().relative().rounded(4).bg("#202628").child(steel);
}

export function board({ width, height, square, squares = instruments.squares, sheet = paper, picture, note, fault = note ? instruments.faultOf() : null }, paint, parts = []) {
  const { linear } = gp, ruled = square !== undefined, tall = height + (ruled ? scaleHeight : 0);
  const layer = paint => instruments.face(width, tall, paint).absolute().inset(0);
  const front = layer(p => {
    const { draw, path, text } = p;
    if (fault) instruments.complain(p, fault, width, height);
    else if (note) {
      const wide = 13 * instruments.measure(note) + 16;
      draw.rect((width - wide) / 2, height / 2 - 10, wide, 20, { radius: 2, fill: instruments.paper });
      p.note(note, { y: height / 2, color: instruments.legend });
    } else paint(p);
    if (!ruled) return p.lip(0, 0, width, height, { ends: 5 });
    p.lip(0, 0, width, height + 1, { ends: 5 });
    draw.rect(0, height, width, scaleHeight, { fill: "#39454a", shadow: { y: -1, blur: 2, color: "#0b101360" } });
    draw.rect(0, height + 1, width, scaleHeight - 1, { fill: linear("#101a1e", "#243537") });
    const marks = Math.floor((width / 2 - 38) / pitch);
    for (let i = -marks; i <= marks; i++) path(`M${width / 2 + i * pitch} ${height + 2}v${i % 2 ? 4 : 7}`, instruments.mint, 1);
    for (const i of [-2, 0, 2]) text(instruments.markText(i * square), width / 2 + i * pitch, height + 20, instruments.mint, 11);
  });
  const interior = gp.div().absolute().inset(1).overflowHidden().child(gp.div().absolute().inset(-1)
    .child(layer(p => sheet(p, { width, height }))).children(picture ? [picture] : []).child(front));
  return ui.fixed(width, tall, gp.div().sizeFull().relative()
    .child(interior)
    .child(layer(({ draw }) => draw.rect(0, 0, width, tall, { radius: 3, stroke: "#39454a", strokeWidth: 1.4 })))
    .children(fault ? [] : parts)
    .children(ruled ? instruments.zoomKeys(square, squares).map((key, i) =>
      instruments.key(key, 26, 21).absolute()[i ? "right" : "left"](5).top(height + 2).size(26, 21)) : []));
}

const reach = once(({ knots }) => [0, 1].map(axis => rangeOf(knots.map(knot => knot[axis]))));

export function hairline({ draw }, path, { matrix }, { width, height }, { stroke = "#1a202366", ...paint } = {}) {
  const [a, , , d, e, f] = matrix, contours = path.contours.filter(contour => {
    const [[left, right], [bottom, top]] = reach(contour), x = [a * left + e, a * right + e], y = [d * top + f, d * bottom + f];
    return [[...x, width], [...y, height]].every(([low, high, size]) => low < size && high > 0 && high - low < 1e5);
  });
  if (!contours.length || contours.reduce((sum, { knots }) => sum + knots.length, 0) >= 2000) return;
  draw.path(data(mapped({ contours }, matrix)), { stroke, strokeWidth: 0.7, round: true, nonzero: true, ...paint });
}
