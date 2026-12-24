import { array, boolean, gp, input, instruments, number, readBuffer, role, texture, ui, union, vector } from "@gemma/core";
import { caption, finder, finderSize, mount, shut } from "./panels.js";
import { cameraShape, covered, mapFits, project, scaleAt } from "./view.js";

const { width: pane, height: glass } = finderSize;
const column = 66, width = pane + column, line = 30;
const states = {
  visible: "Visible", hidden: "Hidden", outside: "Outside", behind: "Behind camera", near: "Too near", far: "Too far",
};
const isList = points => typeof points[0] !== "number";

const isClear = ({ camera, depthMap, tolerance }, mapped) =>
  !mapped || depthMap !== null && tolerance !== null && mapFits(camera, depthMap.texture);

function survey({ camera, points, depthMap, tolerance }, mapped) {
  const map = mapped && readBuffer(depthMap);
  return (isList(points) ? points : [points]).map(point => {
    const seen = project(camera, point);
    const hidden = map && seen.state === "visible" && covered(camera, depthMap.texture, map, seen, tolerance);
    return hidden ? { ...seen, state: "hidden" } : seen;
  });
}

const shades = ["#223f3f", "#2f5553", "#3f6b67", "#52827c", "#689a92", "#83b4aa"];

function relief({ draw }, { camera, depthMap }, { left, top, w, h }) {
  const depths = readBuffer(depthMap), { width, height } = depthMap.texture, { frame } = camera;
  const none = Math.fround(camera.far);
  const columns = Math.max(1, Math.round(w / 2)), rows = Math.max(1, Math.round(h / 2));
  const xs = new Float64Array(columns * rows), ys = new Float64Array(columns * rows), zs = new Float64Array(columns * rows);
  for (let i = 0; i < zs.length; i++) {
    const column = Math.floor((i % columns + 0.5) / columns * width), row = Math.floor((Math.floor(i / columns) + 0.5) / rows * height);
    const depth = depths[row * width + column], size = 1 / scaleAt(camera, depth);
    zs[i] = depth < none ? depth : Infinity;
    xs[i] = ((column + 0.5) / width - 0.5) * frame[0] * size;
    ys[i] = (0.5 - (row + 0.5) / height) * frame[1] * size;
  }
  const beside = (i, before, after, step) => {
    const a = before ? Math.abs(zs[i - step] - zs[i]) : Infinity, b = after ? Math.abs(zs[i + step] - zs[i]) : Infinity;
    return a === Infinity && b === Infinity ? 0 : a < b ? -step : step;
  };
  const level = i => {
    if (zs[i] === Infinity) return -1;
    const column = i % columns, across = beside(i, column > 0, column < columns - 1, 1);
    const down = beside(i, i >= columns, i < zs.length - columns, columns);
    if (!across || !down) return 0;
    const j = i + across, k = i + down, side = Math.sign(across * down);
    const ax = xs[j] - xs[i], ay = ys[j] - ys[i], az = zs[j] - zs[i], bx = xs[k] - xs[i], by = ys[k] - ys[i], bz = zs[k] - zs[i];
    const x = side * (ay * bz - az * by), y = side * (az * bx - ax * bz), z = side * (ax * by - ay * bx);
    const light = (0.3 * y - 0.5 * x - 0.8 * z) / Math.sqrt(x * x + y * y + z * z);
    return Math.max(0, Math.min(shades.length - 1, Math.floor(Math.abs(light) * shades.length)));
  };
  const paths = shades.map(() => ""), round = n => Math.round(n * 100) / 100;
  for (let row = 0; row < rows; row++) {
    const y = round(top + row / rows * h), y1 = round(top + (row + 1) / rows * h);
    for (let from = 0, shade = level(row * columns), to; from < columns; from = to) {
      let next = -1;
      for (to = from + 1; to < columns && (next = level(row * columns + to)) === shade;) to++;
      const x = round(left + from / columns * w), x1 = round(left + to / columns * w);
      if (shade >= 0) paths[shade] += `M${x} ${y}H${x1}V${y1}H${x}Z`;
      shade = next;
    }
  }
  paths.forEach((d, i) => d && draw.path(d, { fill: shades[i] }));
}

function locations(seen, camera) {
  const { at } = mount(camera, { x: column, y: 0, width: pane, height: glass });
  const cx = column + pane / 2, cy = glass / 2;
  const spots = [], step = Math.max(1, Math.ceil(seen.length / 600));
  for (let i = 0; i < seen.length; i += step) {
    const { position, state } = seen[i], [x, y] = at(position);
    const dx = x - cx, dy = y - cy, length = Math.hypot(dx, dy);
    const reach = Math.min((pane / 2 - 8) / Math.abs(dx), (glass / 2 - 8) / Math.abs(dy));
    if (reach >= 1) spots.push({ i, x, y, state });
    else spots.push({ i, x: cx + dx * reach, y: cy + dy * reach, state, ux: dx / length, uy: dy / length });
  }
  return spots;
}

function mark(p, spots, selected, seen) {
  const { draw, path } = p;
  const marks = { visible: "", hidden: "", away: "", arrow: "" };
  const spot = (px, py, r) => `M${px - r} ${py}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1 ${-2 * r} 0Z`;
  for (const { x, y, state, ux, uy } of spots) {
    if (ux === undefined) marks[state === "visible" || state === "hidden" ? state : "away"] += spot(x, y, state === "visible" ? 3 : 2.6);
    else {
      const corner = side => `${x - 7 * ux - side * 4 * uy} ${y - 7 * uy + side * 4 * ux}`;
      marks.arrow += `M${x} ${y}L${corner(1)}L${corner(-1)}Z`;
    }
  }
  if (marks.away) draw.path(marks.away, { fill: "#9fb1b1" });
  if (marks.arrow) draw.path(marks.arrow, { fill: instruments.amber });
  if (marks.hidden) path(marks.hidden, "#0c1517", 3.4), path(marks.hidden, instruments.ivory, 1.4);
  if (marks.visible) path(marks.visible, "#0c1517", 2.4, "#0c1517"), draw.path(marks.visible, { fill: instruments.mint });
  const hit = spots.find(s => s.i === selected);
  if (!hit) return;
  const { position, depth } = seen[selected];
  draw.circle(hit.x, hit.y, 7, { stroke: instruments.amber, strokeWidth: 1.6 });
  const y = hit.y < glass / 2 ? glass - 20 : 20;
  draw.rect(column + 7, y - 13, pane - 14, 26, { radius: 3, fill: "#0c1719f0", stroke: "#586a69" });
  p.text(column + 14, y + 4, "P" + (selected + 1), instruments.amber, 12, "start", 38);
  [...position, depth].forEach((n, i) => {
    const x = column + 55 + 72 * i;
    p.text(x, y + 4, ["X", "Y", "D"][i], instruments.low, 11, "start");
    p.number(n, { x: x + 11, y, width: 55, size: 13, digits: 5 });
  });
}

function register(p, seen, points, verdict) {
  const { mint, low, dim } = instruments, right = pane - 12, left = 12;
  p.well(0, 0, pane, 3 * line);
  p.path(`M${left} ${line}H${right}M${left} ${2 * line}H${right}`, instruments.grid, 1);
  const y = row => (row + 0.5) * line, word = (row, text, color = mint, x = right, align = "end") =>
    p.text(x, y(row) + 5, text, color, 14, align, right - left);
  if (!seen) return [0, 1].forEach(row => word(row, "—", dim)), p.lamp(left + 8, y(2), null, 6), word(2, verdict ?? "—", verdict ? low : dim);
  if (isList(points)) {
    const depths = seen.map(({ depth }) => depth), count = seen.length;
    const short = n => instruments.formatNumber("default", n, { digits: 4 }).text;
    word(0, count + (count === 1 ? " point" : " points"));
    word(1, count ? `${short(depths.reduce((a, b) => Math.min(a, b)))} to ${short(depths.reduce((a, b) => Math.max(a, b)))}` : "—", count ? mint : dim);
    const open = seen.filter(({ state }) => state === "visible").length;
    p.lamp(left + 8, y(2), verdict ? null : open > 0, 6);
    return word(2, verdict ?? `${open} of ${count}`, verdict ? low : open ? mint : low);
  }
  const [{ position, depth, state }] = seen;
  position.forEach((n, i) => {
    const x = left + i * (right - left) / 2;
    p.text(x + (i ? 10 : 0), y(0) + 5, "XY"[i], low, 12, "start");
    p.number(n, { x: x + (i ? 22 : 12), y: y(0), width: (right - left) / 2 - (i ? 22 : 12), size: 15, digits: 5 });
  });
  p.number(depth, { x: left, y: y(1), width: right - left, size: 15, digits: 8 });
  const on = state === "visible";
  p.lamp(left + 8, y(2), verdict ? null : on, 6);
  word(2, verdict ?? states[state], on && !verdict ? mint : low);
}

export default {
  name: "Project",
  description: "Find where 3D points fall in the frame of a camera, how deep they lie and whether it sees them",
  tags: ["projection", "3d", "2d", "point", "position", "screen", "overlay", "label", "depth", "visible", "visibility",
    "occlusion", "hidden", "camera", "scene"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.8" y="6.2" width="10" height="10" rx="1"/><path d="M14.4 3.6L8 9.9"/><circle cx="15.2" cy="2.9" r="1.1" fill="currentColor"/><circle cx="6.9" cy="10.9" r="1.1" fill="currentColor"/>
  </svg>`,
  inputs: {
    camera: cameraShape,
    points: union(vector(3), array(vector(3))),
    depthMap: role("optional", texture({ format: "r32f" })),
    tolerance: input(number(), 0),
  },
  config: { selected: -1 },
  validate: { selected: n => Number.isSafeInteger(n) && n >= -1 },
  actions: {
    inspect({ x, y, config, data }) {
      const distance = s => Math.hypot(s.x - column - x * pane, s.y - y * glass);
      const matches = data.filter(s => distance(s) <= 12).sort((a, b) => distance(a) - distance(b));
      const next = matches.findIndex(s => s.i === config.selected) + 1;
      return { selected: matches[next]?.i ?? -1 };
    },
  },
  outputs({ shapes: { points }, connected }) {
    const open = connected.includes("points") && points.union, list = points.items?.items;
    const each = shape => open ? union(shape, array(shape)) : list ? array(shape, points.length) : shape;
    return { position: each(vector(2)), depth: each(number()), visible: each(boolean()) };
  },
  execute({ inputs, connected }) {
    const { camera, points } = inputs, mapped = connected.includes("depthMap");
    if (camera === null || points === null) return null;
    const clear = isClear(inputs, mapped), seen = survey(inputs, mapped && clear);
    const each = read => isList(points) ? seen.map(read) : read(seen[0]);
    return {
      position: each(({ position }) => position), depth: each(({ depth }) => depth),
      visible: clear ? each(({ state }) => state === "visible") : null,
    };
  },
  display({ config, ports }) {
    const mapped = ports.depthMap.connected;
    const inputs = {
      camera: ports.camera.value, points: ports.points.value, depthMap: ports.depthMap.value,
      tolerance: ports.tolerance.connected ? ports.tolerance.value : config.tolerance,
    };
    const { camera, points, depthMap } = inputs, ready = camera !== null && points !== null;
    const clear = camera !== null && isClear(inputs, mapped), seen = ready ? survey(inputs, mapped && clear) : null;
    const verdict = !mapped || !camera || clear ? undefined
      : !depthMap ? "No depth map" : inputs.tolerance === null ? "No tolerance" : "Wrong map shape";

    const jacks = { camera: ["Camera", 20], points: ["Points", 59], depthMap: ["Depth\nmap", 98] };
    const spots = seen ? locations(seen, camera) : [];
    const view = instruments.face(width, glass, p => {
      finder(p, camera, { x: column, width: pane, height: glass, fault: "No camera" },
        view => mapped && clear && relief(p, inputs, view));
      if (seen) mark(p, spots, config.selected, seen);
    }).absolute().inset(0);
    const top = gp.div().sizeFull().relative().child(view);
    if (spots.length) top.child(gp.div().absolute().left(column).top(0).size(pane, glass).cursor("crosshair")
      .onPress(ui.action("inspect", spots.map(({ x, y, i }) => ({ x, y, i })))));
    for (const [name, y] of Object.values(jacks)) top.child(caption(name, y));
    const results = gp.div().sizeFull().relative()
      .child(instruments.face(pane, 3 * line, p => register(p, seen, points, verdict)).absolute().left(column).top(0).size(pane, 3 * line));
    const outputs = { position: "Position", depth: "Depth", visible: "Visible" };
    Object.values(outputs).forEach((name, i) => results.child(caption(name, (i + 0.5) * line)));
    return [
      Object.entries(jacks).reduce((part, [input, [, y]]) => ui.ports(part, { input, at: y / glass }), ui.fixed(width, glass, top)),
      Object.keys(outputs).reduce((part, output, i) => ui.ports(part, { output, at: (i + 0.5) / 3 }), ui.fixed(width, 3 * line, results)),
      mapped ? ui.number("tolerance", { label: "Tolerance", min: 0 }) : shut("tolerance", "Tolerance"),
    ];
  },
};
