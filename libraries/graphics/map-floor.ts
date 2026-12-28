import { array, gp, input, node, number, output, setting, texture, typeOf, union, type Picture, type Size, type Vector2 } from "@gemma/core";
import { grid } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { at, many, mapped, point, position, resultOf, type Positions } from "./floor.ts";
import { coordinates, face, handles } from "./pins.ts";
import { own, projection } from "./quad.ts";

type Corners = readonly (Vector2 | null)[] | null;
const { width, height } = face, blank = { width: 1280, height: 720 };
const sizeOf = (image: Picture | null) => image && { width: image.width, height: image.height };
function corners(list: Corners, size: Size) {
  if (!list?.length) return own(size);
  if (list.length !== 4 || list.includes(null)) throw "Place all four corners";
  return list as readonly Vector2[];
}

function plane(key: "source" | "destination", image: Picture | null, size: Size, corners: Corners, marks: Positions, selected: number, fault?: string | null) {
  const home = own(size), points = corners?.length === 4 ? home.map((p, i) => corners[i] ?? p) : home;
  const camera = key === "source", chosen = Math.floor(selected);
  const panel = canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    const frame = image ? p.show(image, 22, 22, width - 44, height - 44) : gp.fit(size, face, 22);
    const [x, y, w, h] = frame.box;
    if (!image) grid(p, x, y, x + w, y + h, 8, 6);
    const list = many(marks) ? marks : [marks];
    for (let i = 0; i < list.length; i += Math.max(1, Math.ceil(list.length / 256))) {
      const point = list[i];
      if (!point) continue;
      const [x, y] = frame.at(at(point));
      if (!(x > 5 && x < width - 5 && y > 5 && y < height - 5)) continue;
      p.circle(x, y, 5, { fill: "#59ffd1", stroke: "#092820", width: 1.8 });
      p.circle(x, y, 1.7, "#092820");
    }
    handles(p, key, frame, points, home, chosen, fault ? "fault" : typeOf(key) ? "cable" : "hand", corners);
  }).ports({ input: camera ? "camera" : "plan" });
  const pair = coordinates(key, points[chosen], to => points.with(chosen, to));
  return [panel, pair] as const;
}

export default node({
  name: "Map Floor",
  description: "Match four corners in a camera picture and a floor plan to put marks under people's feet",
  tags: ["perspective", "projection", "homography", "tracking", "points", "blobs", "camera", "calibrate", "quad", "corner pin"],
  accent: "#ff9d6e",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M5 2h8l3 5H2Z M2 11h14v5H2Z"/><path d="M8 4.5v9" stroke-dasharray="1.5 1.5"/>
    <circle cx="8" cy="4.5" r="1.5" fill="currentColor" stroke="none"/><circle cx="8" cy="13.5" r="1.5" fill="currentColor" stroke="none"/>
  </svg>`,
  settings: { selected: setting(number({ min: 0, max: 3, step: 1 }), 0) },
  inputs: {
    camera: input(texture(), null, "The camera picture for placing the first four corners."),
    source: input(array(position), [], "Four points around the floor in the camera picture, in pixels right of and above the middle."),
    position: input(union(point, array(point)), null, "A point, list of points or blobs at floor level, where feet touch the ground."),
    plan: input(texture(), null, "The floor plan for placing the matching corners."),
    destination: input(array(position), [], "The same four points on the plan, in the same order."),
  },
  outputs() {
    return { result: output<Vector2 | readonly Vector2[]>(resultOf(typeOf("position")), "Positions on the plan, in pixels right of and above its middle.") };
  },
  execute({ camera, source, position, plan, destination }, last) {
    const view = sizeOf(camera) ?? last.view ?? blank, floor = sizeOf(plan) ?? last.floor ?? null;
    if (!source || !destination) return { view, floor, result: null };
    const map = projection(corners(source, view), corners(destination, floor ?? view));
    return { view, floor, result: mapped(map, position, typeOf("position")) };
  },
  display({ camera, source, position, plan, destination, selected }, { view, floor, result, error }) {
    const size = sizeOf(camera) ?? view ?? blank;
    return plate(
      ...plane("source", camera, size, source, position, selected, error),
      canvas(width, 24, p => {
        if (error) p.show(error, 0, 0, width, 24, { color: "fault", size: 12 });
        else p.path("M125 8l8 8 8-8", { stroke: "#397969", width: 2 });
      }).ports({ input: "position", output: "result" }),
      ...plane("destination", plan, sizeOf(plan) ?? floor ?? size, destination, result ?? null, selected, error),
    );
  },
});
