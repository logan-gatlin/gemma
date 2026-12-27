import { choice, input, node, number, output, vector, type Vector2, setting, typeOf } from "@gemma/core";
import { pixels, sizePort } from "@gemma/graphics/size.ts";
import { canvas, field, moved, plate, roundUp, row } from "@gemma/ui";
import { lenses, lensShape, optics } from "./view.ts";

const least = 1e-4, width = 186, height = 66;
const ordered = ([near, far]: Vector2): Vector2 => [Math.max(least, near), Math.max(least * (1 + 1e-9), near * (1 + 1e-9), far)];

function barrel(key: "viewHeight" | "viewAngle", value: number | null) {
  const locked = !!typeOf(key), angle = key === "viewAngle", ink = locked ? "cable" : "bright";
  const step = angle ? 10 : roundUp(Math.max(0.1, (value ?? 0) / 5)), radius = 82, turn = 0.55;
  const limits = angle ? { min: 1, max: 179 } : { min: 0.1 };
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "hole");
    p.rect(4, 4, width - 8, height - 8, locked ? "#101c20" : ["#20292d", "#475157"]);
    const index = (value ?? 0) / step;
    for (let i = -14; i <= 14; i++) {
      const tick = Math.floor(index * 5) + i, n = tick * step / 5;
      const a = (tick / 5 - index) * turn, x = width / 2 + radius * Math.sin(a);
      if (Math.abs(a) > 1.45) continue;
      const w = 7.4 * Math.cos(a);
      p.rect(x - w / 2, 35, w, 24, locked ? "#24413f" : ["#929c9b", "#242c2e", 90]);
      if (n <= 0 || angle && n >= 180 || value === null) continue;
      p.path([[x, 32], [x, tick % 5 ? 29 : 25]], { stroke: ink, width: 1 });
      if (!(tick % 5) && Math.abs(a) < 1.05) p.show(n, x - 16, 9, 32, 16, { color: ink, unit: angle ? "°" : "", size: 11 });
    }
    p.path(`M${width / 2 - 5} 3h10l-5 7Z`, locked ? ink : "#ff6c4e");
    p.rect(0, 0, width, height, { cursor: "ew-resize", onDrag: { [key]: ({ dx }) => dx ? moved(value ?? 0, -dx, step / (radius * turn), limits) : value } });
  }).ports({ output: "lens" });
}

export default node({
  name: "Lens",
  description: "Set projection, framing and clipping for one or more cameras",
  tags: ["fov", "camera", "field of view", "perspective", "orthographic", "isometric", "far", "aspect", "near", "frame"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <circle cx="9" cy="9" r="7.5"/><circle cx="9" cy="9" r="4.5"/><path d="M6.5 9a2.5 2.5 0 0 1 2.5-2.5"/>
  </svg>`,
  settings: { projection: setting(choice(...lenses), lenses[0]) },
  inputs: ({ projection }) => ({
    ...projection === "Perspective" && { viewAngle: input(number({ min: 1, max: 179, unit: "°" }), optics.angle, "How wide the view is, in degrees; more shows more of the scene.") },
    ...projection === "Orthographic" && { viewHeight: input(number({ min: 0.1 }), optics.height, "How much of the scene fits in the picture from bottom to top.") },
    size: sizePort,
    clipping: input(vector(2), optics.clip, "The nearest and the farthest distance that is drawn."),
  }),
  outputs: { lens: output(lensShape, "The lens, for Camera.") },
  execute(given) {
    const { size, clipping, viewAngle: angle = optics.angle, viewHeight: height = optics.height } = given;
    if (angle === null || height === null || !size || !clipping) return null;
    return { lens: {
      lens: given.projection, angle, height,
      frame: pixels(size), clip: ordered(clipping),
    } };
  },
  display({ clipping, projection, viewAngle, viewHeight }) {
    const [near, far] = ordered(clipping ?? optics.clip), angle = projection === "Perspective", key = angle ? "viewAngle" : "viewHeight";
    return plate(
      field("projection", { label: "" }),
      row(field(key, { label: "", step: 1 }).size(106, height), barrel(key, (angle ? viewAngle : viewHeight) ?? null)),
      field("size"),
      row(
        field("clipping.0", { label: "Near", min: least, max: Math.max(least, far * (1 - 1e-9)), step: 1 }).width(146),
        field("clipping.1", { label: "Far", min: near * (1 + 1e-9), step: 1 }).width(146),
      ).ports({ input: "clipping" }),
    );
  },
});
