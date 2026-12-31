import { gp, type Pixels, type Picture, type Size, type Vector2, type Range, type Step } from "@gemma/core";
import { grid, nodeError, plugged } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { coordinates, face, handles } from "./pins.ts";
import { own, projection } from "./quad.ts";

type Pixel = readonly [Pixels, Pixels];
type Point = Pixel | { readonly position: Pixel };
const at = (point: Point) => "position" in point ? point.position : point;
type Corners = readonly Vector2[];
const { width, height } = face, blank = { width: 1280, height: 720 };
const sizeOf = (image: Picture | undefined) => image && { width: image.width, height: image.height };
function corners(list: Corners, size: Size) {
  if (!list.length) return own(size);
  if (list.length !== 4) throw "Place all four corners";
  return list;
}

function plane(key: "source" | "destination", image: Picture | undefined, size: Size, corners: Corners | undefined, mark: Point | undefined, selected: number, select: (i: number) => void, fault?: string | null) {
  const home = own(size), points = corners?.length === 4 ? home.map((p, i) => corners[i] ?? p) : home;
  const camera = key === "source", chosen = Math.floor(selected);
  const panel = canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    const frame = image ? p.show(image, 22, 22, width - 44, height - 44) : gp.fit(size, face, 22);
    const [x, y, w, h] = frame.box;
    if (!image) grid(p, x, y, x + w, y + h, 8, 6);
    if (mark) {
      const [x, y] = frame.at(at(mark));
      if (x > 5 && x < width - 5 && y > 5 && y < height - 5) {
        p.circle(x, y, 5, { fill: "#59ffd1", stroke: "#092820", width: 1.8 });
        p.circle(x, y, 1.7, "#092820");
      }
    }
    handles(p, key, frame, points, home, chosen, select, fault ? "fault" : plugged(key) ? "cable" : "hand", corners);
  }).ports({ input: camera ? "camera" : "plan" });
  const pair = coordinates(key, points[chosen], to => points.with(chosen, to));
  return [panel, pair] as const;
}

type Row = {
  /** The camera picture for placing the first four corners. */
  camera: Picture | undefined;
  /** Four points around the floor in the camera picture, in pixels right of and above the middle. */
  source: readonly Pixel[];
  /** A point or blob at floor level, where the feet touch the ground. */
  position: Point | undefined;
  /** The floor plan for placing the matching corners. */
  plan: Picture | undefined;
  /** The same four points on the plan, in the same order. */
  destination: readonly Pixel[];
};

type Result = {
  /** Position on the plan, in pixels right of and above its middle. */
  result: Pixel;
};

export default class MapFloor {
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
  private view: Size = blank;
  private floor?: Size;

  execute({ camera, source, position, plan, destination }: Row): Result | undefined {
    this.view = sizeOf(camera) ?? this.view;
    this.floor = sizeOf(plan) ?? this.floor;
    const map = projection(corners(source, this.view), corners(destination, this.floor ?? this.view));
    if (position === undefined) return;
    const result = map(at(position));
    if (result) return { result };
  }

  display({ camera, source, position, plan, destination }: Partial<Row>, made?: Result) {
    const result = made?.result;
    const size = sizeOf(camera) ?? this.view, floor = sizeOf(plan) ?? this.floor ?? size;
    const select = (i: number) => { this.selected = i; };
    const error = nodeError();
    return plate(
      ...plane("source", camera, size, source, position, this.selected, select, error),
      canvas(width, 24, p => {
        if (error) p.show(error, 0, 0, width, 24, { color: "fault", size: 12 });
        else p.path("M125 8l8 8 8-8", { stroke: "#397969", width: 2 });
      }).ports({ input: "position", output: "result" }),
      ...plane("destination", plan, floor, destination, result, this.selected, select, error),
    );
  }
}
