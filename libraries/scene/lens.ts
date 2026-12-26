import { choice, gp, input, instruments, node, number, output, ui, vector, type Face, type Port, type Table, type Vector2, setting } from "@gemma/core";
import { pixels, sizeField, sizePort } from "@gemma/graphics/size.ts";
import { lenses, lensShape, optics, type Lens } from "./view.ts";

const least = 1e-4, width = 284, fields = 100, ringWidth = width - fields - 7, clip = optics.clip as readonly number[] as Vector2;
const ordered = ([near, far]: Vector2): Vector2 => [Math.max(least, near), Math.max(least * (1 + 1e-9), near * (1 + 1e-9), far)];

function barrel(context: Face<Table<unknown>, Table<Port>>, settings: { readonly projection: Lens; readonly viewAngle: number | null; readonly viewHeight: number | null }) {
  const key = settings.projection === "Orthographic" ? "viewHeight" : "viewAngle";
  const active = settings[key], locked = context.ports[key].connected, angle = key === "viewAngle";
  const ink = locked ? instruments.mint : instruments.ivory, step = angle ? 10 : gp.roundUp(Math.max(0.1, (active ?? 0) / 5)), round = 75, turn = 0.55;
  const ring = instruments.face(ringWidth, 66, p => {
    const { draw, line, text } = p, mid = ringWidth / 2;
    p.opening(0, 0, ringWidth, 66);
    draw.rect(4, 4, ringWidth - 8, 58, { fill: locked ? "#101c20" : gp.linear("#20292d", "#475157") });
    const index = (active ?? 0) / step;
    for (let i = -14; i <= 14; i++) {
      const tick = Math.floor(index * 5) + i, n = tick * step / 5;
      const a = (tick / 5 - index) * turn, x = mid + round * Math.sin(a);
      if (Math.abs(a) > 1.45) continue;
      const w = 6.8 * Math.cos(a);
      draw.rect(x - w / 2, 35, w, 24, { fill: locked ? "#24413f" : gp.linear("#929c9b", "#242c2e", 90) });
      if (n <= 0 || (angle && n >= 180) || active == null) continue;
      line(x, 32, x, tick % 5 ? 29 : 25, ink, 1);
      if (!(tick % 5) && Math.abs(a) < 1.05) {
        const label = instruments.numberText(n, { digits: 4 });
        text(label + (angle ? "°" : ""), x, 21, ink, 11, "middle", 32);
      }
    }
    draw.path(`M${mid - 5} 3h10l-5 7Z`, { fill: locked ? ink : "#ff6c4e" });
    p.lip(0, 0, ringWidth, 66);
  });
  ring.cursor("ew-resize").onDrag(!locked && ui.action("focus", { key, unit: step / (round * turn) }));
  const window = { width: fields, height: 33 };
  return ui.row([ui.column([ui.number("viewAngle", { ...window, step: 1 }),
    ui.number("viewHeight", { ...window, step: 1 })], { gap: "joined" }), ui.fixed(ringWidth, 66, ring)]);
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
    clipping: input(vector(2), clip, "The nearest and the farthest distance that is drawn."),
  }),
  types: {} as { data: { focus: { key: "viewAngle" | "viewHeight"; unit: number } } },
  outputs: { lens: output(lensShape, "The lens, for Camera.") },
  execute({ inputs, config }) {
    const { size, clipping, viewAngle: angle = optics.angle, viewHeight: height = optics.height } = inputs;
    if (angle === null || height === null || !size || !clipping) return null;
    return { lens: {
      projection: config.projection, angle, height,
      frame: pixels(size), clip: ordered(clipping),
    } };
  },
  actions: {
    focus: ({ start, dx, moved, data: { key, unit } }) => ({ [key]: moved(start[key] ?? 0, -dx, unit, key === "viewAngle" ? { min: 1, max: 179 } : { min: 0.1 }) }),
  },
  display(context) {
    const [near, far] = ordered(instruments.sample(context, "clipping") ?? clip);
    const settings = { projection: context.config.projection, ...instruments.samples(context, ["viewAngle", "viewHeight"]) };
    return [
      ui.select("projection"),
      ui.ports(barrel(context, settings), { output: "lens" }),
      ui.ports(sizeField(context), { input: "size" }),
      ui.ports(ui.row([
        ui.number("clipping", { path: [0], label: "Near", min: least, max: Math.max(least, far * (1 - 1e-9)), step: 1 }),
        ui.number("clipping", { path: [1], label: "Far", min: near * (1 + 1e-9), step: 1 }),
      ], { gap: "joined" }), { input: "clipping" }),
    ];
  },
});
