import { gp, instruments, ui } from "@gemma/core";

export const sizes = [];
for (let power = -6; power < 10; power++) for (const n of [1, 2, 5]) sizes.push(Number(n + "e" + power));

export const tidy = n => Number(n.toPrecision(12)) || 0;
export const snap = (n, step) => tidy(Math.round(n / step) * step);
export const clamp = (n, limit) => Math.max(-limit, Math.min(limit, n));
export const point = ([x, y]) => x.toFixed(2) + " " + y.toFixed(2);
export const wound = (degrees, near) => degrees + 360 * Math.round((near - degrees) / 360);
export const free = (connected, key) => !connected.some(name => name === key || name.startsWith(key + "."));
export const axisFree = (connected, key, i) => !connected.includes(key) && !connected.includes(key + "." + "xyz"[i]);

export const drags = actions => Object.fromEntries(Object.entries(actions).map(([name, act]) => [name, event => {
  const patch = act(event);
  return event.dx || event.dy ? patch : Object.fromEntries(Object.keys(patch).map(key => [key, event.start[key]]));
}]));

export const hold = (grip, key) => grip.onPress(ui.set(key, null));

export function sizeFor({ position, pivot, square }, reach) {
  const need = position.reduce((n, p, i) => Math.max(n, Math.abs(p + pivot[i]) / reach[i], Math.abs(pivot[i]) / 3), 0);
  return sizes.find(size => size >= square && size >= need * (1 - 1e-9)) ?? sizes.at(-1);
}

export const shrink = (scale, limit) => Math.min(1, limit / Math.max(...scale.map(Math.abs), 1e-9));

export function mark(n) {
  if (!n) return "0";
  const [size, unit] = [[1e9, "G"], [1e6, "M"], [1e3, "k"]].find(([size]) => Math.abs(n) >= size) ?? [1, ""];
  const text = Math.abs(n) < 0.01 ? n.toExponential() : String(tidy(n / size));
  return text.replace("-", "−") + unit;
}

export const windowHeight = 28;
export function coordinates(p, y, values, count, { label, fault } = {}) {
  const inset = label ? 50 : 11, cell = (p.width - inset - 5) / count;
  p.well(0, y, p.width, windowHeight);
  if (label) p.text(9, y + 18.5, label, instruments.low, 12, "start");
  if (fault) return p.text(p.width - 10, y + 18.5, fault, instruments.amber, 12, "end", p.width - inset - 10);
  for (let i = 0; i < count; i++) {
    const x = inset + i * cell;
    p.text(x, y + 18.5, "XYZ"[i], instruments.low, 12, "start");
    p.number(values?.[i], { x: x + 12, y: y + windowHeight / 2, width: cell - 20, size: 16, digits: 6 });
  }
}

export function whole(p, y, held, solid) {
  const { low } = instruments, left = 11, pitch = (p.width - left - 5) / 4;
  const lengths = held && [held.x, held.y, ...(held.z ? [held.z] : [])].map(axis => Number(Math.hypot(...axis).toPrecision(6)));
  const angle = held && tidy(Math.round(Math.atan2(held.x[1], held.x[0]) * 18000 / Math.PI) / 100), at = held?.origin ?? [];
  p.well(0, y, p.width, windowHeight);
  [["X", at[0]], ["Y", at[1]], solid ? ["Z", at[2]] : ["∠", angle, "°"], ["×", lengths && Math.max(...lengths)]].forEach(([letter, value, unit], i) => {
    const x = left + pitch * i;
    p.text(x, y + 18.5, letter, low, 12, "start");
    p.number(value, { x: x + 10, y: y + windowHeight / 2, width: pitch - 17, size: 13, slots: 1, digits: 3, compact: true, unit });
  });
}

export const zoomKeys = {
  paint({ draw, line, cast }, x, y, sizes) {
    const { linear } = gp;
    draw.rect(x, y, 54, 28, { radius: 4, fill: "#39454a", shadow: cast(1.2) });
    draw.rect(x + 0.7, y + 0.7, 52.6, 26.6, { radius: 3.4, fill: linear("#f4f6f5", "#a3aeb0") });
    sizes.forEach((next, i) => {
      const left = x + 4 + 24 * i, ink = next ? instruments.ink : "#87949a";
      draw.rect(left, y + 3, 22, 22, { radius: 3.4, fill: "#20272a" });
      draw.rect(left + 1, y + 4, 20, 18.6, { radius: 2.6, fill: next ? linear("#fffef8", "#d2d2c9") : linear("#cfd7d9", "#aab6b9") });
      line(left + 6.5, y + 13.2, left + 15.5, y + 13.2, ink, 1.8);
      if (i) line(left + 11, y + 8.7, left + 11, y + 17.7, ink, 1.8);
    });
  },
  mount(board, x, y, sizes) {
    sizes.forEach((next, i) => {
      const key = gp.div().absolute().left(x + 4 + 24 * i).top(y + 3).size(22, 22);
      board.child(next ? key.cursor("pointer").hover({ bg: "#ffffff30" }).onPress(ui.set("square", next)) : key);
    });
  },
};
export function neighbors(size, fits) {
  const i = sizes.indexOf(size), nearer = sizes[i - 1];
  return [sizes[i + 1], nearer !== undefined && fits(nearer) ? nearer : undefined];
}

export function graduation(context, key, i, width, height) {
  const axis = key + "." + "xyz"[i], letter = !context.ports[axis] && "XYZ"[i], angle = key === "rotation";
  const driven = context.ports[key]?.connected || context.ports[axis]?.connected;
  const settings = { width, height, inlineEntry: true, step: angle ? 1 : 0.01 };
  if (i !== undefined) settings.path = [i];
  const paint = (p, { value, entry }) => {
    const y = height / 2, c = instruments.axisInk[i] ?? instruments.ink;
    p.draw.rect(0, 0, width, height, { fill: "#d8dfdf" });
    p.draw.rect(5, 3, width - 10, height - 6, { radius: 3, stroke: entry ? "#be561d" : "#a4acab", fill: driven ? "#bdcfcc" : "#fffdf1" });
    if (i !== undefined) p.draw.rect(5.5, 3.5, 3.5, height - 7, { radius: 2.5, fill: c });
    if (letter) p.text(13, y + 4.5, letter, c, 12, "start");
    p.number(value, { x: letter ? 26 : 13, width: width - (letter ? 37 : 24), y, compact: true, slots: 1, size: 14, color: driven ? "#16574e" : instruments.ink,
      entry, unit: angle ? "°" : "", unitColor: c });
  };
  if (!driven) return instruments.numberFace(context, key, settings, paint);
  const v = context.ports[key].value, n = Array.isArray(v) ? v[i] : v;
  return ui.fixed(width, height, instruments.face(width, height, p => paint(p, { value: n })));
}

const signs = {
  position: ({ path }, x, y, ink) => {
    path(`M${x - 8} ${y}h16M${x} ${y - 8}v16`, ink, 1.6);
    path(`M${x - 6} ${y - 2.5}l-2.5 2.5 2.5 2.5M${x + 6} ${y - 2.5}l2.5 2.5-2.5 2.5M${x - 2.5} ${y - 6}l2.5-2.5 2.5 2.5M${x - 2.5} ${y + 6}l2.5 2.5 2.5-2.5`, ink, 1.6);
  },
  rotation: ({ path }, x, y, ink) => path(`M${x + 7} ${y + 1}A7 7 0 1 1 ${x + 3.5} ${y - 6}M${x + 0.5} ${y - 9}l3.4 3-3.6 2.8`, ink, 1.6),
  scale: ({ path }, x, y, ink) => {
    path(`M${x - 7.5} ${y - 0.5}h8v8h-8Z`, ink, 1.6);
    path(`M${x + 2} ${y - 2}l5.5-5.5M${x + 3} ${y - 7.7}h4.7v4.7`, ink, 1.6);
  },
  pivot: ({ draw, path }, x, y, ink) => {
    draw.circle(x, y, 5, { stroke: ink, strokeWidth: 1.6 });
    path(`M${x - 9} ${y}h6M${x + 3} ${y}h6M${x} ${y - 9}v6M${x} ${y + 3}v6`, ink, 1.6);
  },
};
export function header(key, width, height) {
  return ui.fixed(width, height, instruments.face(width, height, p => {
    p.draw.rect(0, 0, width, height, { fill: gp.linear("#f2f5f4", "#b2bcbc") });
    signs[key](p, 20, height / 2, instruments.ink);
    p.screw(width - 12, height / 2, 3.5);
  }));
}

export function rail(context, keys, width, height) {
  const fields = [];
  for (const key of keys) {
    const value = context.config[key];
    if (!Array.isArray(value)) {
      fields.push(ui.ports(graduation(context, key, undefined, width, height), { input: key }));
      continue;
    }
    fields.push(ui.ports(header(key, width, height), { input: key }));
    value.forEach((_, i) => {
      const part = graduation(context, key, i, width, height);
      const axis = key + "." + "xyz"[i];
      fields.push(context.ports[axis] ? ui.ports(part, { input: axis }) : part);
    });
  }
  return ui.column(fields, { gap: "joined" });
}

export function reference(context) {
  const select = instruments.bank("space", ["Local", "World"], context.ports.parent.connected ? {} : { color: "#a9b4b7" });
  return ui.ports(select, { input: "parent" });
}
