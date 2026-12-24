import { array, choice, instruments, mesh, ui, union, vector } from "@gemma/core";
import { drawing } from "@gemma/graphics";
import { boxOf, copied, copiesOf, holds, isMesh } from "./copies.js";
import { extentOf, home, look, screen, width } from "./copies-screen.js";
import { spot } from "./places.js";
import { plural, reading } from "./rows.js";
import { previewBox } from "./primitives.js";

const sampleGrid = Array.from({ length: 9 }, (_, i) => [(i % 3 - 1) * 1.6, 0, (Math.floor(i / 3) - 1) * 1.6]);

export default {
  name: "Instance",
  description: "Copy a drawing or a mesh to every place of a list",
  tags: ["copy", "copies", "clone", "cloner", "duplicate", "repeat", "scatter", "geometry", "blocks", "2d", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="2" y="9.5" width="4" height="6" fill="currentColor"/><rect x="7" y="6" width="4" height="9.5"/><rect x="12" y="2.5" width="4" height="13"/>
  </svg>`,
  inputs: {
    original: union(drawing(), mesh({ position: vector(3) })),
    elements: array(spot),
  },
  config: { held: "Origin", view: home },
  validate: {
    held: choice(...holds),
    view: value => Array.isArray(value) && value.length === 2 && value.every(Number.isFinite) && Math.abs(value[1]) <= 90,
  },
  outputs: ({ shapes, connected }) => ({ copies: connected.includes("original") ? copiesOf(shapes.original) : drawing() }),
  labels: { inputs: { original: "Drawing or mesh", elements: "Places" } },
  pixels: ["original"],
  execute({ inputs: { original, elements }, config: { held } }) {
    return { copies: original && elements && copied(original, elements, held).copies || null };
  },
  actions: { look },
  display(context) {
    const { config: { held, view }, ports } = context, preview = !ports.original.connected && !ports.elements.connected;
    const [original, elements] = preview ? [previewBox(), sampleGrid] : [ports.original.value, ports.elements.value];
    const fault = !preview && instruments.lacking(ports), { places, ...made } = fault ? { fault } : copied(original, elements, held);
    const told = (key, hint, text) => ui.ports(reading(ports[key].connected ? ports[key].value ? text(ports[key].value) : "—" : hint,
      !!ports[key].value, width), { input: key });
    return [ui.column([
      told("original", "Drawing or mesh", value => isMesh(value) ? "Mesh, " + plural(value.vertices / 3, "triangle") : "Drawing"),
      told("elements", "Points", value => plural(value.length, "place")),
      ui.ports(screen({
        original, places, view, preview, ...made, none: "No copies", extent: places && extentOf(boxOf(original), places.map(({ transform }) => transform)),
      }), { output: "copies" }),
      instruments.bank("held", holds, { label: "Held at", width }),
    ])];
  },
};
