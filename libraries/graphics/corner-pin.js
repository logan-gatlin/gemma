import { array, gp, input, instruments, integer, texture, ui, vector } from "@gemma/core";
import { clip, grip, pin } from "./board.js";
import { pass } from "./pass.js";
import { copies, scaled } from "./resample.js";

const code = count => scaled("Clear", count) + `fn draw(at: vec2f) -> vec4f {
  let p = vec3f(at - settings.middle, 1);
  var cover = 1.0;
  for (var i = 0; i < 4; i++) { cover *= saturate(dot(settings.edges[i].xyz, p) + 0.5); }
  let q = vec3f(dot(settings.across, p), dot(settings.down, p), dot(settings.depth, p));
  if (cover <= 0.0 || q.z <= 0.0) { return vec4f(0); }
  let part = q.xy / q.z;
  let slopes = vec2f(length(settings.across.xy - part.x * settings.depth.xy), length(settings.down.xy - part.y * settings.depth.xy)) / q.z;
  return cover * scaled(saturate(part), slopes);
}`;
const { hypot, max, min } = Math;
const signs = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
const own = ({ width, height }) => signs.map(([x, y]) => [x * width / 2, y * height / 2]);
const cross = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);

function cornersOf(points, size) {
  if (!points.length) return own(size);
  if (points.length < 4) throw `Corner Pin needs four corners, not ${points.length}.`;
  return points.slice(0, 4);
}

const turns = points => points.map((p, i) => cross(p, points[(i + 1) % 4], points[(i + 2) % 4]));
const side = points => turns(points).every(turn => turn > 0.01) ? 1 : turns(points).every(turn => turn < -0.01) ? -1 : 0;
function trouble(points) {
  const left = turns(points).filter(turn => turn > 0.01).length, right = turns(points).filter(turn => turn < -0.01).length;
  return left + right < 4 ? "Three corners lie on one line" : left === 2 ? "The sides cross" : "One corner points inward";
}

function through([a, b, c, d]) {
  const [e, f, g] = [0, 1].map(i => [b[i] - c[i], d[i] - c[i], a[i] - b[i] + c[i] - d[i]]).reduce((x, y) => x.map((n, i) => [n, y[i]]));
  const det = e[0] * f[1] - f[0] * e[1], u = (g[0] * f[1] - f[0] * g[1]) / det, v = (e[0] * g[1] - g[0] * e[1]) / det;
  const columns = [[b[0] - a[0] + u * b[0], b[1] - a[1] + u * b[1], u], [d[0] - a[0] + v * d[0], d[1] - a[1] + v * d[1], v], [a[0], a[1], 1]];
  const over = ([a, b, c], [d, e, f]) => [b * f - c * e, c * d - a * f, a * e - b * d], [x, y, z] = columns;
  const rows = [over(y, z), over(z, x), over(x, y)], scale = 1 / rows[2].reduce((sum, n, i) => sum + n * (i < 2 ? (a[i] + c[i]) / 2 : 1), 0);
  return rows.map(row => row.map(n => n * scale));
}

function pinned(image, points) {
  const { width, height } = image.texture, way = side(points);
  if (!way) return pass({ width, height, images: [image], code: "fn draw(at: vec2f) -> vec4f { return vec4f(0); }" });
  const corners = points.map(([x, y]) => [x, -y]), [across, down, depth] = through(corners);
  const edges = corners.map((p, i) => {
    const q = corners[(i + 1) % 4], length = way * hypot(q[0] - p[0], q[1] - p[1]), [x, y] = [(q[1] - p[1]) / length, (p[0] - q[0]) / length];
    return [x, y, -x * p[0] - y * p[1], 0];
  });
  const steepest = max(...corners.map(([x, y], i) => {
    const w = depth[0] * x + depth[1] * y + depth[2], [u, v] = [[0, 0], [1, 0], [1, 1], [0, 1]][i];
    return max(hypot(across[0] - u * depth[0], across[1] - u * depth[1]) * width, hypot(down[0] - v * depth[0], down[1] - v * depth[1]) * height) / w;
  }));
  const images = copies(image, steepest);
  return pass({ width, height, images, code: code(images.length), settings: { middle: [width / 2, height / 2], across, down, depth, edges } });
}

const face = { width: 266, height: 182 }, margin = 26, near = 26, center = [face.width / 2, face.height / 2];
const scaleOf = ({ width, height }) => min((face.width - 2 * margin) / width, (face.height - 2 * margin) / height);

export default {
  name: "Corner Pin",
  description: "Pull a picture into place by its four corners, to project it onto a wall or an object",
  tags: ["perspective", "projection mapping", "keystone", "homography", "distort", "skew", "quad", "four corners", "screen insert", "vanishing point", "kantan"],
  accent: "#ff9d6e",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M3 5 15 2.8V15.2L3 12Z" fill="currentColor" fill-opacity=".3"/>
    <circle cx="3" cy="5" r="1.7" fill="currentColor" stroke="none"/><circle cx="15" cy="2.8" r="1.7" fill="currentColor" stroke="none"/><circle cx="15" cy="15.2" r="1.7" fill="currentColor" stroke="none"/><circle cx="3" cy="12" r="1.7" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to pull into place."],
    corners: input(array(vector(2)), [], "Where the four corners go."),
  },
  outputs: { image: [texture(), "The pulled picture."] },
  config: { selected: 0 },
  view: ["selected"],
  validate: { selected: integer({ min: 0, max: 3 }) },
  execute({ inputs: { image, corners } }) {
    if (!image || !corners) return null;
    const points = cornersOf(corners, image.texture);
    return { image: `${points}` === `${own(image.texture)}` ? image : pinned(image, points) };
  },
  actions: {
    pull({ start, inputs: { image }, data: { i }, dx, dy, moved }) {
      if (!image || !dx && !dy) return { selected: i };
      const points = cornersOf(start.corners, image.texture), home = own(image.texture)[i], unit = 1 / scaleOf(image.texture);
      return { selected: i, corners: points.with(i, [dx, -dy].map((way, k) => moved(points[i][k], way, unit, { stops: [home[k]] }))) };
    },
    move({ start, inputs: { image }, dx, dy, moved }) {
      if (!image || !dx && !dy) return {};
      const by = [dx, -dy].map(way => moved(0, way, 1 / scaleOf(image.texture)));
      return { corners: cornersOf(start.corners, image.texture).map(point => point.map((n, i) => n + by[i])) };
    },
    place({ config, inputs: { image }, path: [i, axis], value }) {
      const points = cornersOf(config.corners, image?.texture);
      return { corners: points.with(i, points[i].with(axis, value)) };
    },
  },
  display(context) {
    const { ports, output, config: { selected } } = context, image = ports.image.value, result = output("image"), locked = ports.corners.connected;
    const given = instruments.sample(context, "corners"), shown = image && given && (!given.length || given.length > 3);
    const points = shown && cornersOf(given, image.texture), scale = shown && scaleOf(image.texture), whole = shown && side(points);
    const spots = shown && points.map(([x, y]) => [center[0] + x * scale, center[1] - y * scale]);
    const pins = spots && spots.map(spot => {
      const middle = [0, 1].map(i => spots.reduce((sum, at) => sum + at[i] / 4, 0)), away = spot.map((n, i) => n - middle[i]), length = hypot(...away);
      const [x, y] = length && length < near ? away.map((n, i) => middle[i] + n * near / length) : spot;
      return [max(10, min(face.width - 10, x)), max(10, min(face.height - 10, y))];
    });
    const panel = instruments.picturePanel(null, {
      ...face, note: shown ? "" : "—", of: result,
      paint(p) {
        if (!shown) return;
        const [w, h] = [image.texture.width, image.texture.height].map(n => max(1, n * scale)), frame = [center[0] - w / 2, center[1] - h / 2, w, h];
        const { amber, ivory, red } = instruments;
        p.draw.checks(...frame, 6);
        if (result) p.draw.image(result, ...frame);
        p.draw.rect(...frame, { stroke: ivory, strokeWidth: 1.4 });
        for (const line of clip([...spots, spots[0]], face)) {
          p.path(gp.trail(line), "#0b1013b0", 3.6);
          p.path(gp.trail(line), whole ? amber : red, 1.6);
        }
        if (!whole) p.text(center[0], face.height - 8, trouble(points), red, 12);
        pins.forEach((at, i) => hypot(at[0] - spots[i][0], at[1] - spots[i][1]) > 1 && p.path(gp.trail([spots[i], at]), amber + "90", 1));
        pins.forEach((at, i) => pin(p, at, { locked, dot: i === selected ? amber : ivory }));
        if (!locked) p.draw.circle(...pins[selected], 9.5, { stroke: amber, strokeWidth: 1.8 });
      },
      grips: shown && !locked ? [gp.div().absolute().inset(0).cursor("grab").onDrag(ui.action("move")), ...pins.map((at, i) => grip(at, "pull", 13, { i }))] : [],
    });
    return [
      instruments.mount(panel, { image: center[1] }, { image: center[1] }),
      ui.vector("corners", ["X", "Y"], { path: [selected], from: points?.[selected], action: "place", step: 1, unit: "px" }),
    ];
  },
};
