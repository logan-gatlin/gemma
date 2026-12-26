import { boolean, glance, gp, input, instruments, memo, node, number, output, readBuffer, texture, ui, vector, type Picture, type Tools, type Vector2, type Vector3 } from "@gemma/core";
import { place, positionOf } from "@gemma/motion/elements.ts";
import { finder, finderSize, mount, type Mounted } from "./panels.ts";
import { cameraShape, covered, mapFits, project, scaleAt, type Camera } from "./view.ts";

interface Seen { readonly position: Vector2; readonly depth: number; readonly state: keyof typeof states }
interface Mapped { readonly depthMap: Picture | null; readonly depthMargin: number | null }
const { width, height: glass } = finderSize, line = instruments.jack;
const states = {
  visible: "Visible", hidden: "Hidden", outside: "Outside", behind: "Behind camera", near: "Too near", far: "Too far",
};

const isClear = (camera: Camera, { depthMap, depthMargin }: Mapped, mapped: boolean) =>
  !mapped || depthMap !== null && depthMargin !== null && mapFits(camera, depthMap.texture);

const mapOf = memo((depthMap: Picture) => readBuffer(depthMap, "r32f"));

function survey(camera: Camera, point: Vector3, depthMap: Picture | null, margin: number): Seen {
  const seen = project(camera, point);
  const hidden = depthMap && seen.state === "visible" && covered(camera, depthMap.texture, mapOf(depthMap), seen, margin);
  return hidden ? { ...seen, state: "hidden" } : seen;
}

const tidy = (n: number) => Math.round(n * 1e6) / 1e6;
const fromMiddle = ({ frame: [width, height] }: Camera, [x, y]: Vector2): Vector2 => [tidy(x - width / 2), tidy(height / 2 - y)];

const shades = ["#223f3f", "#2f5553", "#3f6b67", "#52827c", "#689a92", "#83b4aa"];

const judged = (camera: Camera, point: Vector3, visible: boolean | null): Seen => {
  const seen = project(camera, point);
  return seen.state === "visible" && visible === false ? { ...seen, state: "hidden" } : seen;
};

function relief({ draw }: Tools, camera: Camera, depthMap: Picture, { left, top, w, h }: Mounted) {
  const map = glance(depthMap, "r32f"), { width, height } = depthMap.texture, { frame } = camera;
  if (!map) return;
  const spots = (count: number, small: number, size: number) => Array.from({ length: count }, (_, i) => {
    const at = Math.floor((i + 0.5) / count * small);
    return [at, Math.floor((at + 0.5) * size / small)];
  });
  const none = Math.fround(camera.far);
  const columns = Math.max(1, Math.round(w / 2)), rows = Math.max(1, Math.round(h / 2));
  const across = spots(columns, map.width, width), down = spots(rows, map.height, height);
  const xs = new Float64Array(columns * rows), ys = new Float64Array(columns * rows), zs = new Float64Array(columns * rows);
  for (let i = 0; i < zs.length; i++) {
    const [x, column] = across[i % columns], [y, row] = down[Math.floor(i / columns)];
    const depth = map.data[y * map.width + x], size = 1 / scaleAt(camera, depth);
    zs[i] = depth < none ? depth : Infinity;
    xs[i] = ((column + 0.5) / width - 0.5) * frame[0] * size;
    ys[i] = (0.5 - (row + 0.5) / height) * frame[1] * size;
  }
  const beside = (i: number, before: boolean, after: boolean, step: number) => {
    const a = before ? Math.abs(zs[i - step] - zs[i]) : Infinity, b = after ? Math.abs(zs[i + step] - zs[i]) : Infinity;
    return a === Infinity && b === Infinity ? 0 : a < b ? -step : step;
  };
  const level = (i: number) => {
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
  const paths = shades.map(() => "");
  for (let row = 0; row < rows; row++) {
    const y = gp.round(top + row / rows * h), y1 = gp.round(top + (row + 1) / rows * h);
    for (let from = 0, shade = level(row * columns), to; from < columns; from = to) {
      let next = -1;
      for (to = from + 1; to < columns && (next = level(row * columns + to)) === shade;) to++;
      const x = gp.round(left + from / columns * w), x1 = gp.round(left + to / columns * w);
      if (shade >= 0) paths[shade] += `M${x} ${y}H${x1}V${y1}H${x}Z`;
      shade = next;
    }
  }
  paths.forEach((d, i) => d && draw.path(d, { fill: shades[i] }));
}

function mark(p: Tools, camera: Camera, seen: readonly Seen[], size: number) {
  const { draw, path } = p, { at } = mount(camera, { x: 0, y: 0, width, height: glass }), cx = width / 2, cy = glass / 2;
  const marks = { visible: "", hidden: "", away: "", arrow: "" }, step = Math.max(1, Math.ceil(seen.length / 600));
  for (let i = 0; i < seen.length; i += step) {
    const { position, state } = seen[i], [x, y] = at(position), dx = x - cx, dy = y - cy;
    const reach = Math.min((width / 2 - 8) / Math.abs(dx), (glass / 2 - 8) / Math.abs(dy));
    if (reach < 1) {
      const length = Math.hypot(dx, dy), [ux, uy] = [dx / length * size, dy / length * size], tip: Vector2 = [cx + dx * reach, cy + dy * reach];
      const corner = (side: number): Vector2 => [tip[0] - 7 * ux - side * 4 * uy, tip[1] - 7 * uy + side * 4 * ux];
      marks.arrow += gp.trail([tip, corner(1), corner(-1)], true);
    } else {
      const r = size * (state === "visible" ? 3 : 2.6);
      marks[state === "visible" || state === "hidden" ? state : "away"] += gp.oval([x, y], r);
    }
  }
  if (marks.away) draw.path(marks.away, { fill: "#9fb1b1" });
  if (marks.arrow) draw.path(marks.arrow, { fill: instruments.amber });
  if (marks.hidden) path(marks.hidden, "#0c1517", 3.4), path(marks.hidden, instruments.ivory, 1.4);
  if (marks.visible) path(marks.visible, "#0c1517", 2.4, "#0c1517"), draw.path(marks.visible, { fill: instruments.mint });
}

function ring({ draw }: Tools, camera: Camera, { position }: Seen) {
  const [x, y] = mount(camera, { x: 0, y: 0, width, height: glass }).at(position);
  draw.circle(x, y, 8, { stroke: "#0c1517", strokeWidth: 3.4 });
  draw.circle(x, y, 8, { stroke: instruments.ivory, strokeWidth: 1.4 });
}

function register(p: Tools, camera: Camera | null, seen: Seen | null, verdict: string | undefined) {
  const { mint, low, dim } = instruments, right = width - 12, left = 12;
  p.well(0, 0, width, 3 * line);
  p.path(`M${left} ${line}H${right}M${left} ${2 * line}H${right}`, instruments.grid, 1);
  const y = (row: number) => (row + 0.5) * line, word = (row: number, text: string, color = text === "—" ? dim : low) => p.text(text, right, y(row) + 5, color, 14, "end", right - left);
  if (!camera || !seen) return [0, 1].forEach(row => word(row, "—")), p.lamp(null, left + 8, y(2), 6), word(2, verdict ?? "—");
  const { position, depth, state } = seen;
  fromMiddle(camera, position).forEach((n, i, peers) => {
    const half = (right - left) / 2, inset = i ? 10 : 0;
    p.number(n, { x: left + i * half + inset, y: y(0), width: half - inset, label: "XY"[i], size: 15, digits: 5, peers });
  });
  p.number(depth, { x: left, y: y(1), width: right - left, size: 15, digits: 8 });
  const on = state === "visible";
  p.lamp(verdict ? null : on, left + 8, y(2), 6);
  word(2, verdict ?? states[state], on && !verdict ? mint : undefined);
}

export default node({
  name: "Project Point",
  description: "Find where a 3D point falls in the frame of a camera, how deep it lies and whether the camera sees it",
  tags: ["3d", "projection", "point", "position", "screen", "label", "2d", "depth", "overlay", "visible", "visibility", "hidden", "camera",
    "occlusion", "scene", "annotation", "billboard", "anchor", "text"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="1.8" y="6.2" width="10" height="10" rx="1"/><path d="M14.4 3.6L8 9.9"/><circle cx="15.2" cy="2.9" r="1.1" fill="currentColor"/><circle cx="6.9" cy="10.9" r="1.1" fill="currentColor"/>
  </svg>`,
  inputs: {
    camera: input(cameraShape, null, "The camera to look through."),
    place: input(place, null, "The point in space to look for."),
    depthMap: input(texture(), null, "The depth map from Render, to notice things standing in front.", { role: "optional" }),
    depthMargin: input(number(), 0, "How far a point may lie behind a surface and still count as seen."),
  },
  when: { depthMargin: ({ connected }) => connected.includes("depthMap") },
  outputs: {
    position: output(vector(2), "Where the point falls in the picture, in pixels right of and above the middle."),
    depth: output(number(), "How far it is from the camera."),
    visible: output(boolean(), "Whether the camera sees it."),
  },
  execute({ inputs, connected }) {
    const { camera, depthMap, depthMargin } = inputs, point = positionOf(inputs.place), mapped = connected.includes("depthMap");
    if (camera === null || point === null) return null;
    const clear = isClear(camera, inputs, mapped), { position, depth, state } = survey(camera, point, mapped && clear ? depthMap : null, depthMargin ?? 0);
    return { position: fromMiddle(camera, position), depth, visible: clear ? state === "visible" : null };
  },
  display({ config, ports, outputs, allOutputs, item }) {
    const mapped = ports.depthMap.connected;
    const inputs = {
      camera: ports.camera.value, point: positionOf(ports.place.value), depthMap: ports.depthMap.value,
      depthMargin: ports.depthMargin.connected ? ports.depthMargin.value : config.depthMargin,
    };
    const { camera, point, depthMap } = inputs;
    const clear = camera !== null && isClear(camera, inputs, mapped), seen = camera !== null && point !== null ? judged(camera, point, outputs.visible) : null;
    const verdict = !mapped || !camera || clear ? undefined : [depthMap, inputs.depthMargin].includes(null) ? "—" : "Wrong map shape";

    const view = ui.fixed(width, glass, instruments.face(width, glass, p => {
      finder(p, camera, { width, height: glass },
        view => mapped && clear && camera && depthMap && relief(p, camera, depthMap, view));
      if (!camera) return;
      const visible = allOutputs.visible;
      const others = ports.place.all.flatMap((place, i) => {
        const point = i === item ? null : positionOf(place);
        return point ? [judged(camera, point, visible[i])] : [];
      });
      mark(p, camera, others, 1);
      if (seen) mark(p, camera, [seen], 1.35);
      if (seen && others.length) ring(p, camera, seen);
    }));
    const results = instruments.face(width, 3 * line, p => register(p, camera, seen, verdict));
    return [
      instruments.mount(view, { camera: (glass - line) / 2, place: (glass + line) / 2 }),
      instruments.mount(ui.fixed(width, 3 * line, results), {}, { position: line / 2, depth: 1.5 * line, visible: 2.5 * line }),
      ui.column([
        ui.ports(ui.readout(instruments.extent(depthMap, true)), { input: "depthMap" }),
        ui.number("depthMargin", { min: 0 }),
      ]),
    ];
  },
});
