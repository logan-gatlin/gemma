import { gp, type Degrees, type Names, type Picture, type Range, type Vector2 } from "@gemma/core";
import { clamp, loose, plugged } from "@gemma/core/internal.ts";
import { pixels, type Dimensions } from "@gemma/graphics/size.ts";
import { canvas, column, field, moved, plate, roundUp, row } from "@gemma/ui";
import { lenses, optics, type Lens as Optics } from "./view.ts";

const least = 1e-4, width = 186, height = 66, pad = 78, share = { format: "percentage", step: 0.05 } as const;
const ordered = ([near, far]: Vector2): Vector2 => [Math.max(least, near), Math.max(least * (1 + 1e-9), near * (1 + 1e-9), far)];

function barrel(key: "viewHeight" | "viewAngle", value: number | null) {
  const locked = plugged(key), angle = key === "viewAngle", ink = locked ? "cable" : "bright", free = loose(key);
  const step = angle ? 10 : roundUp(Math.max(0.1, (value ?? 0) / 5)), radius = 82, turn = 0.55;
  const limits = angle ? { min: 1, max: 179 } : { min: 0.1 };
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "hole");
    if (free < 1) p.rect(4, 4, width - 8, height - 8, "#101c20");
    p.rect(4, 4, width - 8, height - 8, { fill: ["#20292d", "#475157"], opacity: free });
    const index = (value ?? 0) / step;
    for (let i = -14; i <= 14; i++) {
      const tick = Math.floor(index * 5) + i, n = tick * step / 5;
      const a = (tick / 5 - index) * turn, x = width / 2 + radius * Math.sin(a);
      if (Math.abs(a) > 1.45) continue;
      const w = 7.4 * Math.cos(a);
      p.rect(x - w / 2, 35, w, 24, { fill: ["#929c9b", "#242c2e", 90], opacity: free });
      if (n <= 0 || angle && n >= 180 || value === null) continue;
      p.path([[x, 32], [x, tick % 5 ? 29 : 25]], { stroke: ink, width: 1 });
      if (!(tick % 5) && Math.abs(a) < 1.05) p.show(n, x - 16, 9, 32, 16, { color: ink, unit: angle ? "°" : "", size: 11 });
    }
    p.path(`M${width / 2 - 5} 3h10l-5 7Z`, locked ? ink : "#ff6c4e");
    p.rect(0, 0, width, height, { cursor: "ew-resize", onDrag: ({ dx }) => ({ [key]: dx ? moved(value ?? 0, -dx, step / (radius * turn), limits) : value }) });
  }).ports({ output: "lens" });
}

function slide(value: Vector2 | null, size: Vector2 | null) {
  const { scale } = gp.fit(size ?? optics.frame, { width: 58, height: 30 }), [w, h] = (size ?? optics.frame).map(n => Math.max(4, n * scale));
  const [x, y] = value ?? [0, 0], ink = plugged("shift") ? "cable" : "bright", middle = [width / 2, pad / 2 + 8];
  const left = clamp(middle[0] + (x - 0.5) * w, 4, width - 4 - w), top = clamp(middle[1] - (y + 0.5) * h, 4, pad - 4 - h);
  return canvas(width, pad, p => {
    p.rect(0, 0, width, pad, "glass");
    p.rect(3, 3, width - 6, pad - 6, "#00000000", () => {
      p.rect(0, middle[1], width, pad, "#2b4a47");
      p.path(`M80 ${middle[1] + 6}V20l13 -11 13 11V${middle[1] + 6}Z`, "#4d7470");
      p.path([34, 23, 12, 1].map(up => `M86 ${middle[1] - up}h4M96 ${middle[1] - up}h4`).join(""), { stroke: "#1a2b2b", width: 4 });
    });
    p.rect(left, top, w, h, { fill: "#fffaef1c", stroke: ink, width: 1.6, cursor: "grab", onRightPress: { shift: [0, 0] },
      onDrag: ({ dx, dy }) => ({ shift: dx || dy ? [moved(x, dx, 1 / w), moved(y, -dy, 1 / h)] : value }) });
  }).ports({ input: "shift" });
}

type Row = {
  /** How wide the view is, in degrees; more shows more of the scene. */
  viewAngle: Degrees<1, 179> | null;
  /** How much of the scene fits in the picture from bottom to top. */
  viewHeight: Range<0.1> | null;
  /** The width and height of the new picture, in pixels, or a picture to take them from. */
  size: Dimensions | Picture | null;
  /** The nearest and the farthest distance that is drawn. */
  clipping: Vector2 | null;
  /** How far the picture slides right and up without the camera turning, in parts of its width and height. */
  shift: Vector2 & Names<["Across", "Up"]> | null;
};

type Result = {
  /** The lens, for Camera. */
  lens: Optics | null;
};

export default class Lens {
  static meta = {
    name: "Lens",
    description: "Set projection, framing and clipping for one or more cameras",
    tags: ["fov", "camera", "field of view", "perspective", "orthographic", "isometric", "far", "aspect", "near", "frame", "shift", "tilt-shift", "off-axis", "architecture"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
      <circle cx="9" cy="9" r="7.5"/><circle cx="9" cy="9" r="4.5"/><path d="M6.5 9a2.5 2.5 0 0 1 2.5-2.5"/>
    </svg>`,
  };
  projection: typeof lenses[number] = lenses[0];
  viewAngle: Degrees<1, 179> = optics.angle;
  viewHeight: Range<0.1> = optics.height;
  size: Dimensions | Picture = optics.frame;
  clipping = optics.clip;
  shift: Vector2 & Names<["Across", "Up"]> = optics.shift;

  execute(rows: readonly Row[]): Result[] {
    return rows.map(given => {
      const { size, clipping, shift } = given;
      const angle = this.projection === "Perspective" ? given.viewAngle : optics.angle;
      const height = this.projection === "Orthographic" ? given.viewHeight : optics.height;
      if (angle === null || height === null || !size || !clipping || !shift) return { lens: null };
      return { lens: {
        lens: this.projection, angle, height,
        frame: pixels(size), clip: ordered(clipping), shift,
      } };
    });
  }

  display({ clipping, shift, size, viewAngle, viewHeight }: Row) {
    const [near, far] = ordered(clipping ?? optics.clip), angle = this.projection === "Perspective", key = angle ? "viewAngle" : "viewHeight";
    return plate(
      field("projection", { label: "" }),
      row(field(key, { label: "", step: 1 }).size(106, height), barrel(key, angle ? viewAngle : viewHeight)),
      field("size"),
      row(
        field("clipping.0", { label: "Near", min: least, max: Math.max(least, far * (1 - 1e-9)), step: 1 }).width(146),
        field("clipping.1", { label: "Far", min: near * (1 + 1e-9), step: 1 }).width(146),
      ).ports({ input: "clipping" }),
      row(column(field("shift.0", { label: "Across", ...share }).size(106, 36), field("shift.1", { label: "Up", ...share }).size(106, 36)), slide(shift, size && pixels(size))),
    ).hide(angle ? "viewHeight" : "viewAngle");
  }
}
