import { array, choice, input, instruments, mesh, number, role, ui, union, vector } from "@gemma/core";
import { drawing } from "@gemma/graphics";
import { pan } from "@gemma/graphics/board.js";
import { placed } from "@gemma/motion/elements.js";
import { arrangeCopies, copiesOf, holds, isMesh, makeCopies } from "./copies.js";
import { home, look, screen } from "./copies-screen.js";
import { fields, glass, letters, reading } from "./rows.js";
import { previewBox } from "./primitives.js";

const places = Array.from({ length: 9 }, (_, i) => [(i % 3 - 1) * 1.6, 0, (Math.floor(i / 3) - 1) * 1.6]);
const sampleGrid = () => ({ original: previewBox().mesh, elements: places });

const { max, min } = Math;
const keys = ["original", "elements", "amount", "move", "turn", "scale", "color", "opacity"];
const words = { elements: "places", amount: "strength" };
const missing = (values, connected) => keys.find(key => values[key] == null && (key !== "color" || connected.includes(key)));

const wide = 254;
const bars = amounts => ui.fixed(wide, 28, glass(draw => {
  const top = max(1, ...amounts), count = min(amounts.length, 120), step = (wide - 16) / count;
  let d = "";
  for (let i = 0; i < count; i++) {
    const tall = max(1, 18 * max(0, amounts[Math.floor(i * amounts.length / count)]) / top), x = 8 + i * step;
    d += `M${x.toFixed(2)} 23V${(23 - tall).toFixed(2)}H${(x + step - min(1.4, step * 0.3)).toFixed(2)}V23Z`;
  }
  if (d) draw.path(d, { fill: instruments.mint });
}));

export default {
  name: "Instance",
  description: "Copies of one drawing or mesh, each posed by an amount of its own",
  tags: ["copy", "copies", "clone", "cloner", "duplicate", "repeat", "scatter", "geometry", "blocks", "wave", "stagger", "falloff",
    "move", "rotate", "scale", "tint", "color", "opacity", "2d", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="2" y="9.5" width="4" height="6" fill="currentColor"/><rect x="7" y="6" width="4" height="9.5"/><rect x="12" y="2.5" width="4" height="13"/>
  </svg>`,
  inputs: {
    original: union(drawing(), mesh({ position: vector(3) })),
    elements: placed,
    amount: input(union(number(), array(number())), 1),
    move: input(union(vector(2), vector(3)), [0, 0, 0]),
    turn: input(union(number(), vector(3)), [0, 0, 0]),
    scale: input(union(number(), vector(2), vector(3)), [1, 1, 1]),
    color: role("optional", union(vector(3), vector(4))),
    opacity: input(number(), 1),
  },
  config: { held: "Origin", pose: "1", ease: "Linear", view: home },
  validate: {
    amount: value => typeof value === "number", move: value => value.length === 3,
    turn: value => value.length === 3, scale: value => value.length === 3,
    held: choice(...holds), pose: choice("0", "1"), ease: choice("Linear", "Smooth"),
    view: value => Array.isArray(value) && value.length === 2 && value.every(Number.isFinite) && Math.abs(value[1]) <= 90,
  },
  outputs: ({ shapes, connected }) => ({ copies: connected.includes("original") ? copiesOf(shapes.original) : drawing() }),
  labels: { inputs: { elements: "Places", amount: "Strength" } },
  pixels: ["original"],
  execute({ inputs, config, connected }) {
    return { copies: missing(inputs, connected) ? null : makeCopies(inputs, config) };
  },
  actions: { look },
  display(context) {
    const { config, ports } = context, connected = Object.keys(ports).filter(key => ports[key].connected);
    const values = Object.fromEntries(keys.map(key => [key, instruments.sample(context, key)])), { original, amount, color } = values;
    const preview = !ports.original.connected && !ports.elements.connected && !Array.isArray(amount);
    const shown = preview ? { ...values, ...sampleGrid() } : values;
    const lacks = missing(shown, connected), made = lacks ? { fault: "No " + (words[lacks] ?? lacks) } : arrangeCopies(shown, config);

    const flat = original && !isMesh(original), many = Array.isArray(amount);
    const row = (key, cells) => ui.ports(ui.row(cells), { input: key });
    const told = (key, hint, text) => ui.ports(reading(
      !ports[key].connected ? hint : values[key] == null ? "—" : text(values[key]), values[key] != null, wide), { input: key });
    const strip = (label, key, options, labels = options) => ui.select(key, { options, labels, label, color: instruments.amber, wrap: false });
    const count = (n, one) => n.toLocaleString("en") + " " + one + (n === 1 ? "" : "s");
    return [ui.row([
      ui.column([
        told("original", "Drawing or mesh", value => isMesh(value) ? "Mesh, " + count(value.vertices / 3, "triangle") : "Drawing"),
        told("elements", "Points", value => count(value.length, "place")),
        many ? row("amount", [bars(amount)])
          : instruments.scaleField(context, "amount", { width: wide, step: 0.01, span: [0, 1] }),
        ui.column([
          ui.column([letters([0, 1, 2]), row("move", fields(context, "move", [0, 1, flat ? null : 2]))], { gap: "tight" }),
          row("turn", fields(context, "turn", [0, 1, 2])),
          row("scale", fields(context, "scale", [0, 1, flat ? null : 2])),
        ], { gap: "normal" }),
        row("color", [ui.fill({ width: wide, height: 28 }, pan(color && [...color.slice(0, 3), color[3] ?? 1].map(n => max(0, min(1, n)))))]),
        instruments.scaleField(context, "opacity", { width: wide, format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ]),
      ui.column([
        ui.ports(screen(shown, made, config, context.output("copies"), ports.amount.connected, preview), { output: "copies" }),
        strip("Held at", "held", holds),
        strip("Full at", "pose", ["0", "1"], ["Strength 0", "Strength 1"]),
        strip("Ease", "ease", ["Linear", "Smooth"]),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
