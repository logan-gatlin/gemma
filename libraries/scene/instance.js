import { array, choice, instruments, mesh, plural, ui, union, vector } from "@gemma/core";
import { drawing } from "@gemma/graphics";
import { copied, copiesOf, geometryOf, holds, isMesh } from "./copies.js";
import { flatScreen, lookAround, solidScreen } from "./copies-screen.js";
import { angles, home } from "./orbit.js";
import { spot, spots } from "./places.js";
import { portrait, width } from "./portrait.js";
import { reading } from "./rows.js";
import { previewBox } from "./primitives.js";
import { objectShape, placement } from "./shapes.js";

const sampleGrid = Array.from({ length: 9 }, (_, i) => [(i % 3 - 1) * 1.6, 0, (Math.floor(i / 3) - 1) * 1.6]);

const thingsOf = value => Array.isArray(value) ? value : [value];
function kindOf(value) {
  if (value.layers) return "Drawing";
  const things = thingsOf(value), triangles = plural(things.reduce((sum, thing) => sum + (geometryOf(thing).vertices ?? 0) / 3, 0), "triangle");
  return (isMesh(value) ? "Mesh" : plural(things.length, "object")) + ", " + triangles;
}

export default {
  name: "Instance",
  description: "Copy a drawing, a mesh or objects to every place of a list, or move them with one transform",
  tags: ["copy", "copies", "clone", "cloner", "duplicate", "repeat", "scatter", "geometry", "blocks", "2d", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="2" y="9.5" width="4" height="6" fill="currentColor"/><rect x="7" y="6" width="4" height="9.5"/><rect x="12" y="2.5" width="4" height="13"/>
  </svg>`,
  inputs: {
    original: union(drawing(), mesh({ position: vector(3) }), objectShape, array(objectShape)),
    elements: union(spots, array(spot), placement),
  },
  config: { held: "Origin", view: home },
  validate: { held: choice(...holds), view: angles },
  outputs: ({ shapes, connected }) => ({ copies: connected.includes("original") ? copiesOf(shapes.original) : drawing() }),
  labels: { inputs: { original: "Original", elements: "Places" } },
  pixels: [],
  execute({ inputs: { original, elements }, config: { held, view }, connected, report }) {
    if (!connected.length) return report(() => portrait([copied(previewBox(), sampleGrid, held).copies], view)), null;
    if (!original || !elements) return null;
    const { copies, fault } = copied(original, elements, held);
    report(() => fault ? { fault } : original.layers ? { original } : portrait(thingsOf(copies), view));
    return { copies: copies ?? null };
  },
  actions: { look: lookAround },
  display(context) {
    const { config: { held }, ports, report, error } = context, preview = !ports.original.connected && !ports.elements.connected;
    const flat = !!ports.original.shape?.fields?.layers;
    const told = (key, text) => ui.ports(reading(ports[key].value ? text(ports[key].value) : "—", !!ports[key].value, width), { input: key });
    return [ui.column([
      told("original", kindOf),
      told("elements", ({ length }) => length === undefined ? "Transform" : plural(length, "place")),
      ui.ports(flat ? flatScreen(report?.original ? copied(report.original, ports.elements.value, held) : report ?? {})
        : solidScreen(report, { preview, error }), { output: "copies" }),
      instruments.bank("held", holds, { label: "Held at", width }),
    ])];
  },
};
