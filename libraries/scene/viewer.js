import { gp, instruments, readBuffer, ui } from "@gemma/core";
import { surfacePoints } from "./surface.js";

const width = 322, height = 254, center = [127, 121], ports = { mesh: 76, faces: 156 };
const light = [-0.4, 0.75, 0.53];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const home = [32, 24];
const degree = Math.PI / 180;

export function turned({ start, dx, dy }, [w, h] = [width, height]) {
  if (!dx && !dy) return {};
  const [around, above] = start.view, pace = 0.6;
  const next = [around - dx * w * pace, Math.max(-90, Math.min(90, above + dy * h * pace))];
  next[0] = ((next[0] + 180) % 360 + 360) % 360 - 180;
  const near = next.every((n, i) => Math.abs(n - home[i]) < 4);
  return { view: near ? home : next.map(n => Math.round(10 * n) / 10) };
}

const arc = (x, y, rx, ry, from, to) => Array.from({ length: 25 }, (_, i) => {
  const a = (from + (to - from) * i / 24) * degree;
  return [x + rx * Math.cos(a), y + ry * Math.sin(a)];
});
const digits = [
  [arc(0, 0, 0.3, 0.5, 0, 360)],
  [[[-0.2, 0.3], [0.05, 0.5], [0.05, 0], [0.05, -0.5]]],
  [[...arc(0, 0.2, 0.29, 0.3, 160, -30), [-0.3, -0.5], [0, -0.5], [0.32, -0.5]]],
  [arc(-0.02, 0.24, 0.27, 0.26, 150, -90), arc(-0.02, -0.24, 0.3, 0.26, 90, -150)],
  [[[0.12, -0.5], [0.12, 0], [0.12, 0.5], [-0.32, -0.18], [0, -0.18], [0.34, -0.18]]],
  [[[0.26, 0.5], [-0.2, 0.5], [-0.24, 0.08], ...arc(-0.02, -0.18, 0.3, 0.32, 125, -145)]],
  [[[0.17, 0.5], [-0.12, 0.16], ...arc(0, -0.2, 0.29, 0.3, 160, -200)]],
  [[[-0.28, 0.5], [0, 0.5], [0.28, 0.5], [0.08, 0.05], [-0.1, -0.5]]],
  [arc(0, 0.26, 0.23, 0.24, -90, 270), arc(0, -0.24, 0.29, 0.26, 90, 450)],
  [[[-0.17, -0.5], [0.12, -0.16], ...arc(0, 0.2, 0.29, 0.3, -20, -380)]],
];

const blend = (a, b, t) => "#" + [1, 3, 5].map(i => {
  const [from, to] = [a, b].map(c => parseInt(c.slice(i, i + 2), 16));
  return Math.round(from + (to - from) * t).toString(16).padStart(2, "0");
}).join("");

const ladder = most => {
  const power = 10 ** Math.floor(Math.log10(most));
  return [5, 2, 1].map(n => n * power).find(n => n <= most * (1 + 1e-9));
};
export { blend, digits, ladder, light };

export function viewer(context, { mesh, faces, flat, effective }) {
  const { config } = context;
  const sizes = effective(key => instruments.sample(context, key)).map(n => Math.max(0, n ?? 0));
  const [around, above] = config.view.map(n => n * degree);
  const right = [Math.cos(around), 0, -Math.sin(around)];
  const toward = [Math.sin(around) * Math.cos(above), Math.sin(above), Math.cos(around) * Math.cos(above)];
  const up = [-Math.sin(around) * Math.sin(above), Math.cos(above), -Math.cos(around) * Math.sin(above)];

  const saved = effective(key => config[key]);
  const reach = Math.hypot(...sizes.map((n, axis) => Math.max(n, saved[axis]))) / 2 || 1;
  const scale = 105 / 2 ** (Math.ceil(Math.log2(Math.max(1e-15, reach)) * 2) / 2);
  const handles = [];
  const place = p => [center[0] + scale * dot(p, right), center[1] - scale * dot(p, up)];
  const at = ([x, y]) => x.toFixed(2) + " " + y.toFixed(2);

  const { low, ivory } = instruments;
  const gauges = mesh && faces ? [0, 1, 2].map(measure).filter(Boolean) : [];
  function measure(axis) {
    const [i, k] = [0, 1, 2].filter(other => other !== axis);
    const ends = [];
    for (const a of [-1, 1]) for (const b of [-1, 1]) {
      if (a * toward[i] > 0 === b * toward[k] > 0) continue;
      const end = sign => {
        const corner = sizes.map(n => sign * n / 2);
        corner[i] = a * sizes[i] / 2;
        corner[k] = b * sizes[k] / 2;
        return place(corner);
      };
      ends.push([end(-1), end(1)]);
    }
    const [from, to] = ends.sort((a, b) => b[0][1] + b[1][1] - a[0][1] - a[1][1])[0] ?? [center, center];
    const run = [to[0] - from[0], to[1] - from[1]], long = Math.hypot(...run);
    if (long < 4) return;
    const middle = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2];
    let out = [run[1] / long, -run[0] / long];
    if (out[0] * (middle[0] - center[0]) + out[1] * (middle[1] - center[1]) < 0) out = out.map(n => -n);
    const beside = ([x, y], far) => [x + out[0] * far, y + out[1] * far];
    const [mx, my] = beside(middle, 21);
    const x = Math.min(width - 32, Math.max(31, mx)), y = Math.min(height - 14, Math.max(13, my));
    const key = ["width", "height", "depth"][axis];
    const locked = context.ports[key].connected;
    const color = locked ? low : instruments.amber;
    const dir = [right[axis], -up[axis]], norm = Math.hypot(...dir);
    const drag = (point, sign, w, h) => {
      if (locked || norm < 0.08) return;
      const units = 2 * sign / (scale * norm ** 2);
      handles.push({ point, w, h, key, dx: w * dir[0] * units, dy: h * dir[1] * units });
    };
    drag(beside(from, 7), -1, 16, 16);
    drag(beside(to, 7), 1, 16, 16);
    if (long >= 19) {
      drag([x, y], 1, 54, 18);
      if (!flat && Math.abs(toward[axis]) > 0.1) {
        const side = Math.sign(toward[axis]);
        drag(place(sizes.map((n, i) => i === axis ? n * side / 2 : 0)), side, 28, 28);
      }
    }
    return p => {
      const { draw, text, path } = p;
      path("M" + at(beside(from, 4)) + "L" + at(beside(from, 10)) + "M" + at(beside(to, 4)) + "L" + at(beside(to, 10)) +
        "M" + at(beside(from, 7)) + "L" + at(beside(to, 7)), low, 1);
      for (const end of [from, to]) draw.circle(...beside(end, 7), 3.2, { fill: color, stroke: "#172528" });
      if (long < 19) return;
      draw.rect(x - 27, y - 9, 54, 18, { radius: 3, fill: "#142326", stroke: color });
      text(x - 22, y + 4, "WHD"[axis], color, 11, "start");
      p.number(sizes[axis], { x: x - 10, y, width: 33, color: ivory, compact: true, slots: 1, size: 12, digits: 4 });
    };
  }

  const panel = instruments.face(width, height, p => {
    const { draw, path, text } = p, { mint } = instruments;
    p.well(0, 0, width, height);
    const port = (y, name, value) => {
      text(width - 12, y - 2, name, mint, 13, "end");
      text(width - 12, y + 12, value, low, 11, "end");
    };
    port(ports.mesh, "Mesh", mesh ? mesh.vertices / 3 + " tris" : "—");
    port(ports.faces, "Faces", faces ? String(faces.length) : "—");
    if (!mesh || !faces) {
      text(...center, "—", low, 24);
      return;
    }
    const bar = ladder(46 / scale), length = bar * scale;
    path(`M12 ${height - 16}v5h${length.toFixed(2)}v-5`, low, 1.4);
    text(12, height - 21, instruments.formatNumber("default", bar, { compact: true }).text, low, 11, "start");
    paintMesh();
    for (const gauge of gauges) gauge(p);

    function paintMesh() {
      const position = readBuffer(mesh, "position"), normal = readBuffer(mesh, "normal");
      const n = Math.round(Math.sqrt(mesh.vertices / 6 / faces.length)), step = Math.ceil(n / 16);
      const ticks = [];
      for (let i = 0; i < n; i += step) ticks.push(i);
      ticks.push(n);
      const last = ticks.length - 1, fills = new Map();
      let cells = "", edges = "";
      faces.forEach((_, index) => {
        const vertex = (column, row) => {
          const c = Math.min(column, n - 1), r = Math.min(row, n - 1);
          return 6 * (n * n * index + r * n + c) + [[0, 5], [1, 2]][column - c][row - r];
        };
        const read = (data, i) => [data[3 * i], data[3 * i + 1], data[3 * i + 2]];
        const grid = ticks.map(column => ticks.map(row => place(read(position, vertex(column, row)))));
        const front = ticks.slice(1).map((_, c) => ticks.slice(1).map((_, r) => {
          const [a, b, d, e] = [grid[c][r], grid[c + 1][r], grid[c + 1][r + 1], grid[c][r + 1]];
          return (d[0] - a[0]) * (e[1] - b[1]) - (d[1] - a[1]) * (e[0] - b[0]) < 0;
        }));
        const shown = (c, r) => front[c]?.[r] || flat;
        for (let c = 0; c < last; c++) {
          for (let r = 0; r < last; r++) {
            if (!shown(c, r)) continue;
            const v = read(normal, vertex(ticks[c], ticks[r])), w = read(normal, vertex(ticks[c + 1], ticks[r + 1]));
            const m = v.map((x, k) => x + w[k]), size = Math.hypot(...m) || 1;
            const glow = (light[0] * dot(m, right) + light[1] * dot(m, up) + light[2] * dot(m, toward)) / size;
            const shade = front[c][r] ? Math.round(20 * Math.max(0, 0.35 + 0.65 * glow)) : -1;
            const quad = "M" + [grid[c][r], grid[c + 1][r], grid[c + 1][r + 1], grid[c][r + 1]].map(at).join("L") + "Z";
            fills.set(shade, (fills.get(shade) ?? "") + quad);
          }
        }
        for (let i = 0; i <= last; i++) {
          for (let k = 0; k < last; k++) {
            let lines = "";
            if (shown(i, k) || shown(i - 1, k)) lines += "M" + at(grid[i][k]) + "L" + at(grid[i][k + 1]);
            if (shown(k, i) || shown(k, i - 1)) lines += "M" + at(grid[k][i]) + "L" + at(grid[k + 1][i]);
            if (i % last) cells += lines;
            else edges += lines;
          }
        }
      });
      for (const [shade, d] of fills) {
        const color = shade < 0 ? "#1d3435" : blend("#1a4742", "#5fb9a2", shade / 20);
        draw.path(d, { fill: color, stroke: color, strokeWidth: 0.6 });
      }
      if (cells) path(cells, mint + "48", 0.7);
      if (edges) path(edges, mint, 1.6);
      paintDigits();
    }

    function paintDigits() {
      const find = surfacePoints(mesh), facing = spot => spot && dot(spot.normal, toward) > 0.05;
      for (const { id, size } of faces) {
        const tall = 0.42 * Math.min(...size);
        if (!tall) continue;
        const on = ([x, y]) => find(id, 0.5 + x * tall / size[0], 0.5 + y * tall / size[1]);
        const frame = [[-0.3, 0], [0.3, 0], [0, -0.5], [0, 0.5], [-0.3, -0.5], [0.3, -0.5], [0.3, 0.5], [-0.3, 0.5]].map(on);
        if (!frame.every(facing)) continue;
        const [left, end, bottom, top] = frame.map(spot => place(spot.position));
        const small = Math.min(Math.hypot(end[0] - left[0], end[1] - left[1]) / 0.6, Math.hypot(top[0] - bottom[0], top[1] - bottom[1]));
        if (small < 9) continue;
        path(digits[id].map(stroke => "M" + stroke.map(point => at(place(on(point).position))).join("L")).join(""),
          ivory, Math.min(2.2, 0.6 + small * 0.05));
      }
    }
  });
  const board = gp.div().relative().sizeFull().child(panel.absolute().inset(0).cursor("grab").onDrag(ui.action("turn")));
  for (const { point: [x, y], w, h, ...data } of handles) {
    board.child(gp.div().absolute().left(x - w / 2).top(y - h / 2).size(w, h).rounded(4)
      .cursor("grab").hover({ bg: "#ffb45c33" }).onDrag(ui.action("resize", data)));
  }
  const glass = ui.fixed(width, height, board);
  return Object.entries(ports).reduce((part, [output, y]) => ui.ports(part, { output, at: y / height }), glass);
}

export function resize({ start, dx, dy, shift, data }) {
  if (!dx && !dy) return {};
  const travel = (dx * data.dx + dy * data.dy) / (shift ? 10 : 1);
  return { [data.key]: Math.max(0, Number((start[data.key] + travel).toPrecision(6))) };
}

export function controls(context, dimensions, flat, limit) {
  const { divisions } = context.config;
  const fieldWidth = width - 126 - 7;
  const { face, ink, numberFace } = instruments;
  const rows = dimensions.map((key, i) => {
    const blank = flat && i === 2;
    const paint = (p, { value, entry, connected }) => {
      p.opening(0, 0, fieldWidth, 32, { fill: "#e9e9df" });
      p.text(9, 20, ["Width", "Height", "Depth"][i], ink, 13, "start");
      p.draw.rect(63, 4, fieldWidth - 67, 24, { radius: 3, fill: blank || connected ? "#c0cecb" : "#fffdf2", stroke: entry ? "#a53527" : "#aeb3ac" });
      p.number(value, { x: 70, width: fieldWidth - 82, size: 15, slots: 1, compact: true, color: ink, entry });
    };
    const field = blank ? ui.fixed(fieldWidth, 32, face(fieldWidth, 32, p => paint(p, { value: null })))
      : numberFace(context, key, { width: fieldWidth, height: 32, step: 0.01, min: 0, inlineEntry: true }, paint);
    return ui.ports(field, { input: key, role: blank ? "optional" : "override" });
  });
  const wheel = face(126, 60, p => {
    p.text(63, 13, "Divisions", ink, 12);
    p.opening(0, 19, 126, 41);
    for (let j = -10; j <= 10; j++) {
      const a = (j + (divisions % 4) / 4) * Math.PI / 20;
      if (Math.abs(a) >= Math.PI / 2) continue;
      const x = 63 + 59 * Math.sin(a), w = 8 * Math.cos(a);
      p.draw.rect(x - w / 2, 23, w, 33, { fill: gp.linear("#434e52", "#99a5a7", 90) });
    }
    p.line(63, 20, 63, 28, "#ce3528", 2);
    p.lip(0, 19, 126, 41);
  }).cursor("ew-resize").onDrag(ui.action("divide", { limit }));
  const counter = numberFace(context, "divisions", { width: 126, height: 32, min: 1, max: limit, format: "integer", inlineEntry: true },
    (p, r) => {
      p.well(0, 0, 126, 32);
      p.number(r.value, { x: 10, width: 106, size: 17, slots: 2, align: "center", color: instruments.amber, token: r.text, entry: r.entry });
    });
  return ui.row([ui.column(rows, { gap: "joined" }),
    ui.column([ui.fixed(126, 60, wheel), counter], { gap: "tight" })]);
}
