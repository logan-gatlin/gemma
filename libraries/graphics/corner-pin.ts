import { type Picture, type Size, type Vector2, all, type Pixels, type Range, type Step } from "@gemma/core";
import { nodeError, plugged } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { own, sideOf, through, type Points } from "./quad.ts";
import { coordinates, face, handles } from "./pins.ts";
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
const { hypot, max } = Math;

function cornersOf(points: readonly (Vector2 | null)[], size: Size): Points {
  if (!points.length) return own(size);
  if (points.length < 4) throw `Corner Pin needs four corners, not ${points.length}`;
  return own(size).map((home, i) => points[i] ?? home);
}

function pinned(image: Picture, points: Points) {
  const { width, height } = image, way = sideOf(points);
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

type Row = {
  /** The picture to pull into place. */
  image: Picture | null;
  /** Where the four corners go, in pixels right of and above the middle. */
  corners: readonly (readonly [Pixels, Pixels] | null)[] | null;
};

type Result = {
  /** The pulled picture. */
  image: Picture | null;
};

export default class CornerPin {
  static meta = {
    name: "Corner Pin",
    description: "Pull a picture into place by its four corners, to project it onto a wall or an object",
    tags: ["projection mapping", "keystone", "homography", "distort", "perspective", "skew", "shear", "slant", "straighten", "quad", "four corners", "screen insert", "vanishing point", "kantan"],
    accent: "#ff9d6e",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M3 5 15 2.8V15.2L3 12Z" fill="currentColor" fill-opacity=".3"/>
      <circle cx="3" cy="5" r="1.7" fill="currentColor" stroke="none"/><circle cx="15" cy="2.8" r="1.7" fill="currentColor" stroke="none"/><circle cx="15" cy="15.2" r="1.7" fill="currentColor" stroke="none"/><circle cx="3" cy="12" r="1.7" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  selected: Range<0, 3> & Step<1> = 0;
  corners: (readonly [Pixels, Pixels])[] = [];

  execute(rows: readonly Row[]): Result[] {
    foreseePass(() => [nothing]);
    foreseeCopies(code);
    return rows.map(({ image, corners }) => {
      if (!image || !corners) return { image: null };
      const points = cornersOf(corners, image);
      return { image: `${points}` === `${own(image)}` ? image : pinned(image, points) };
    });
  }

  display({ image, corners }: Row) {
    const { outputs, index } = all<CornerPin>(), result = outputs[index]?.image;
    const chosen = this.selected, locked = plugged("corners");
    const points = image && corners && (!corners.length || corners.length >= 4) ? cornersOf(corners, image) : null;
    const replace = (i: number, point: Vector2) => (corners?.length ? corners : points)?.with(i, point);
    const panel = canvas(face.width, face.height, p => {
      p.rect(0, 0, face.width, face.height, "glass");
      if (!image || !points) return p.show(result, 5, 5, face.width - 10, face.height - 10);
      const fault = nodeError();
      const ink = fault ? "fault" : locked ? "cable" : "hand";
      const frame = p.show(fault ? image : result, 26, 26, face.width - 52, face.height - 52);
      handles(p, "corners", frame, points, own(image), chosen, i => { this.selected = i; }, ink, corners);
      if (fault) p.show(fault, 6, face.height - 21, face.width - 12, 16, { color: "fault", size: 12 });
    });
    return plate(panel.ports({ input: "image", output: "image" }),
      coordinates("corners", points?.[chosen] ?? corners?.[chosen], to => replace(chosen, to)));
  }
}
