import { array, gp, input, instruments, node, output, texture, ui, vector, type Picture, type Size, type Vector2, type Vector3, setting, number } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { clip, pin } from "./board.ts";
import { copies, foreseeCopies, layered, scaled } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";

const code = (count: number) => scaled("Clear", count) + `input across: vec3f;
input down: vec3f;
input depth: vec3f;
input edges: array<vec3f>;
fn draw(at: vec2f) -> vec4f {
  let p = vec3f(at - 0.5 * size, 1);
  var cover = 1.0;
  for (var i = 0; i < 4; i++) { cover *= saturate(dot(edges[i], p) + 0.5); }
  let q = vec3f(dot(across, p), dot(down, p), dot(depth, p));
  if (cover <= 0.0 || q.z <= 0.0) { return vec4f(0); }
  let part = q.xy / q.z;
  let slopes = vec2f(length(across.xy - part.x * depth.xy), length(down.xy - part.y * depth.xy)) / q.z;
  return cover * scaled(saturate(part), slopes);
}`;
const nothing = "fn draw(at: vec2f) -> vec4f { return vec4f(0); }";
type Points = readonly Vector2[];
const { abs, hypot, max } = Math, { cross, dot, minus, mix, plus, times } = vectors;
const signs = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
const own = ({ width, height }: Size): Points => signs.map(([x, y]) => [x * width / 2, y * height / 2]);
const turnOf = (a: Vector2, b: Vector2, c: Vector2) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);

function cornersOf(points: readonly (Vector2 | null)[], size: Size): Points {
  if (!points.length) return own(size);
  if (points.length < 4) throw `Corner Pin needs four corners, not ${points.length}`;
  return own(size).map((home, i) => points[i] ?? home);
}

function sideOf(points: Points) {
  const turns = points.map((p, i) => turnOf(p, points[(i + 1) % 4], points[(i + 2) % 4])).filter(turn => abs(turn) > 0.01), left = turns.filter(turn => turn > 0).length;
  if (turns.length % 4) throw "Three corners lie on one line";
  if (left % 4) throw left === 2 ? "The sides cross" : "One corner points inward";
  return turns.length && (left ? 1 : -1);
}

function through([a, b, c, d]: Points): readonly Vector3[] {
  const e = minus(b, c), f = minus(d, c), g = minus(plus(minus(a, b), c), d);
  const det = e[0] * f[1] - f[0] * e[1], u = (g[0] * f[1] - f[0] * g[1]) / det, v = (e[0] * g[1] - g[0] * e[1]) / det;
  const x: Vector3 = [b[0] - a[0] + u * b[0], b[1] - a[1] + u * b[1], u], y: Vector3 = [d[0] - a[0] + v * d[0], d[1] - a[1] + v * d[1], v], z: Vector3 = [...a, 1];
  const rows = [cross(y, z), cross(z, x), cross(x, y)], scale = 1 / dot(rows[2], [...mix(a, c, 0.5), 1]);
  return rows.map(row => times(row, scale));
}

function pinned(image: Picture, points: Points) {
  const { width, height } = image.texture, way = sideOf(points);
  if (!way) return pass(nothing, { size: [width, height] }).image;
  const corners = points.map(([x, y]): Vector2 => [x, -y]), [across, down, depth] = through(corners);
  const edges = corners.map((p, i) => {
    const q = corners[(i + 1) % 4], length = way * hypot(q[0] - p[0], q[1] - p[1]), [x, y] = [(q[1] - p[1]) / length, (p[0] - q[0]) / length];
    return [x, y, -x * p[0] - y * p[1]];
  });
  const steepest = max(...corners.map(([x, y], i) => {
    const w = depth[0] * x + depth[1] * y + depth[2], [u, v] = [[0, 0], [1, 0], [1, 1], [0, 1]][i];
    return max(hypot(across[0] - u * depth[0], across[1] - u * depth[1]) * width, hypot(down[0] - v * depth[0], down[1] - v * depth[1]) * height) / w;
  }));
  const images = copies(image, steepest);
  return pass(code(images.length), { ...layered(images), across, down, depth, edges }).image;
}

const face = { width: 266, height: 182 }, near = 26, frameOf = ({ texture }: Picture) => gp.fit(texture, face, 26);

export default node({
  name: "Corner Pin",
  description: "Pull a picture into place by its four corners, to project it onto a wall or an object",
  tags: ["projection mapping", "keystone", "homography", "distort", "perspective", "skew", "shear", "slant", "straighten", "quad", "four corners", "screen insert", "vanishing point", "kantan"],
  accent: "#ff9d6e",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M3 5 15 2.8V15.2L3 12Z" fill="currentColor" fill-opacity=".3"/>
    <circle cx="3" cy="5" r="1.7" fill="currentColor" stroke="none"/><circle cx="15" cy="2.8" r="1.7" fill="currentColor" stroke="none"/><circle cx="15" cy="15.2" r="1.7" fill="currentColor" stroke="none"/><circle cx="3" cy="12" r="1.7" fill="currentColor" stroke="none"/>
  </svg>`,
  settings: { selected: setting(number({ min: 0, max: 3, step: 1 }), 0) },
  inputs: {
    image: input(texture(), null, "The picture to pull into place."),
    corners: input(array(vector(2, { unit: "px" })), [], "Where the four corners go, in pixels right of and above the middle."),
  },
  outputs: { image: output(texture(), "The pulled picture.") },
  types: {} as { data: { pull: { readonly i: number } } },
  execute({ image, corners }) {
    foreseePass(() => [nothing]);
    foreseeCopies(code);
    if (!image || !corners) return null;
    const points = cornersOf(corners, image.texture);
    return { image: `${points}` === `${own(image.texture)}` ? image : pinned(image, points) };
  },
  actions: {
    pull({ start: { image, corners }, data: { i }, dx, dy, moved }) {
      if (!image || !corners || !dx && !dy) return { selected: i };
      const points = cornersOf(corners, image.texture), home = own(image.texture)[i], unit = 1 / frameOf(image).scale;
      const pulled = (way: number, k: 0 | 1) => moved(points[i][k], way, unit, { stops: [home[k]] });
      return { selected: i, corners: points.with(i, [pulled(dx, 0), pulled(-dy, 1)]) };
    },
    move({ start: { image, corners }, dx, dy, moved }) {
      if (!image || !corners || !dx && !dy) return {};
      const unit = 1 / frameOf(image).scale, by = [moved(0, dx, unit), moved(0, -dy, unit)];
      return { corners: cornersOf(corners, image.texture).map(point => plus(point, by)) };
    },
    place({ config, inputs: { image }, path, value }) {
      const [i, axis] = path.map(Number), points = image ? cornersOf(config.corners, image.texture) : config.corners;
      if (!points[i]) return {};
      const [x, y] = points[i];
      return { corners: points.with(i, axis ? [x, value] : [value, y]) };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, selected = Math.floor(config.selected), image = ports.image.value, result = outputs.image, locked = ports.corners.connected;
    const given = instruments.sample(context, "corners"), points = image && given && (!given.length || given.length > 3) ? cornersOf(given, image.texture) : null;
    const frame = image && points && frameOf(image), spots = frame && points ? points.map(frame.at) : [], fault = frame && !result && context.error;
    const middle = spots.reduce<Vector2>((sum, at) => plus(sum, at, 1 / 4), [0, 0]), pins = spots.map(spot => {
      const away = minus(spot, middle), length = hypot(...away);
      return gp.within(length && length < near ? plus(middle, away, near / length) : spot, face, 10);
    });
    const panel = instruments.picturePanel(result ?? (fault ? image : null), {
      ...face, frame, ...fault && { fault: null },
      paint(p) {
        if (!frame) return;
        const { amber, ivory, mint, red } = instruments, ink = locked ? mint : amber;
        p.draw.rect(...frame.box, { stroke: ivory, strokeWidth: 1.4 });
        for (const line of clip([...spots, spots[0]], face)) p.guide(gp.trail(line), fault ? red : ink);
        if (fault) p.text(fault, face.width / 2, face.height - 8, red, 12);
        pins.forEach((at, i) => hypot(at[0] - spots[i][0], at[1] - spots[i][1]) > 1 && p.path(gp.trail([spots[i], at]), ink + "90", 1));
        pins.forEach((at, i) => pin(p, at, { locked, dot: i === selected ? amber : ivory }));
        p.draw.circle(...pins[selected], 9.5, { stroke: ink, strokeWidth: 1.8 });
      },
      grips: frame ? [gp.div().absolute().inset(0).onDrag(!locked && ui.action("move")), ...pins.map((at, i) => instruments.grip(at, "pull", { i }).cursor(locked ? "pointer" : "grab"))] : [],
    });
    return [
      ui.ports(panel, { input: "image", output: "image" }),
      ui.vector("corners", ["X", "Y"], { path: [selected], from: points?.[selected], action: "place", step: 1 }),
    ];
  },
});
