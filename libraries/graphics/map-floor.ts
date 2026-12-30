import { all, gp, type Picture, type Size, type Vector2, type Range, type Step } from "@gemma/core";
import { grid, nodeError, plugged } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { at, many, mapped, packed, pair as pointAt, type Pixel, type Point, type Positions } from "./floor.ts";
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

function plane(key: "source" | "destination", image: Picture | null, size: Size, corners: Corners, marks: Positions | null, selected: number, select: (i: number) => void, fault?: string | null) {
  const home = own(size), points = corners?.length === 4 ? home.map((p, i) => corners[i] ?? p) : home;
  const camera = key === "source", chosen = Math.floor(selected);
  const panel = canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    const frame = image ? p.show(image, 22, 22, width - 44, height - 44) : gp.fit(size, face, 22);
    const [x, y, w, h] = frame.box;
    if (!image) grid(p, x, y, x + w, y + h, 8, 6);
    const list = many(marks) || packed(marks) ? marks : [marks];
    for (let i = 0; i < list.length; i += Math.max(1, Math.ceil(list.length / 256))) {
      const point = packed(list) ? pointAt(list, i) : list[i];
      if (!point) continue;
      const [x, y] = frame.at(at(point));
      if (!(x > 5 && x < width - 5 && y > 5 && y < height - 5)) continue;
      p.circle(x, y, 5, { fill: "#59ffd1", stroke: "#092820", width: 1.8 });
      p.circle(x, y, 1.7, "#092820");
    }
    handles(p, key, frame, points, home, chosen, select, fault ? "fault" : plugged(key) ? "cable" : "hand", corners);
  }).ports({ input: camera ? "camera" : "plan" });
  const pair = coordinates(key, points[chosen], to => points.with(chosen, to));
  return [panel, pair] as const;
}

type Row<P> = {
  /** The camera picture for placing the first four corners. */
  camera: Picture | null;
  /** Four points around the floor in the camera picture, in pixels right of and above the middle. */
  source: readonly (Pixel | null)[] | null;
  /** A point, list of points or blobs at floor level, where feet touch the ground. */
  position: P | null;
  /** The floor plan for placing the matching corners. */
  plan: Picture | null;
  /** The same four points on the plan, in the same order. */
  destination: readonly (Pixel | null)[] | null;
};

type Result<P> = {
  /** Positions on the plan, in pixels right of and above its middle. */
  result: (P extends Point ? Pixel : readonly (Pixel | null)[]) | null;
};

export default class MapFloor<P extends Positions> {
  static meta = {
    name: "Map Floor",
    description: "Match four corners in a camera picture and a floor plan to put marks under people's feet",
    tags: ["perspective", "projection", "homography", "tracking", "points", "blobs", "camera", "calibrate", "quad", "corner pin"],
    accent: "#ff9d6e",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M5 2h8l3 5H2Z M2 11h14v5H2Z"/><path d="M8 4.5v9" stroke-dasharray="1.5 1.5"/>
      <circle cx="8" cy="4.5" r="1.5" fill="currentColor" stroke="none"/><circle cx="8" cy="13.5" r="1.5" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  selected: Range<0, 3> & Step<1> = 0;
  source: Pixel[] = [];
  destination: Pixel[] = [];
  private frames: { view: Size; floor: Size | null }[] = [];

  execute(given: readonly Row<P>[]): Result<P>[] {
    this.frames.length = given.length;
    return given.map(({ camera, source, position, plan, destination }, i) => {
      const view = sizeOf(camera) ?? this.frames[i]?.view ?? blank, floor = sizeOf(plan) ?? this.frames[i]?.floor ?? null;
      this.frames[i] = { view, floor };
      if (!source || !destination) return { result: null };
      const map = projection(corners(source, view), corners(destination, floor ?? view));
      return { result: mapped(map, position) };
    }) as Result<P>[];
  }

  display({ camera, source, position, plan, destination }: Row<P>) {
    const { outputs, index } = all<MapFloor<P>>(), result = outputs[index]?.result;
    const size = sizeOf(camera) ?? this.frames[index]?.view ?? blank, floor = sizeOf(plan) ?? this.frames[index]?.floor ?? size;
    const select = (i: number) => { this.selected = i; };
    const error = nodeError();
    return plate(
      ...plane("source", camera, size, source, position, this.selected, select, error),
      canvas(width, 24, p => {
        if (error) p.show(error, 0, 0, width, 24, { color: "fault", size: 12 });
        else p.path("M125 8l8 8 8-8", { stroke: "#397969", width: 2 });
      }).ports({ input: "position", output: "result" }),
      ...plane("destination", plan, floor, destination, result ?? null, this.selected, select, error),
    );
  }
}
