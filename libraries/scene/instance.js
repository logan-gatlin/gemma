import { array, choice, input, instruments, literal, mesh, output, plural, ui, union, vector } from "@gemma/core";
import { drawing } from "@gemma/graphics";
import { boxOf, copied, copiesOf, geometryOf, holds, isMesh } from "./copies.js";
import { flatScreen, solidScreen } from "./copies-screen.js";
import { markerFor } from "./marker.js";
import { angles, home, lookAround } from "./orbit.js";
import { isFrames, placesOf, spotsShape, withoutGaps } from "./places.js";
import { portrait } from "./portrait.js";
import { previewBox } from "./primitives.js";
import { linesShape, objectShape, placement } from "./shapes.js";

const sampleGrid = Array.from({ length: 9 }, (_, i) => [(i % 3 - 1) * 160, 0, (Math.floor(i / 3) - 1) * 160]);

const spotsOf = places => isFrames(places) ? placesOf(places.filter(Boolean).map(({ origin }) => origin)) : withoutGaps(places);
const marked = places => copied(markerFor(spotsOf(places)), places, "Origin").copies;

const countOf = { triangle: ({ vertices = 0 }) => vertices / 3, dot: ({ length = 0 }) => length };
function kindOf(value) {
  if (value.layers) return "Drawing";
  const things = [value].flat().filter(Boolean).map(geometryOf);
  const counts = Object.entries(countOf).map(([word, count]) => [things.reduce((sum, thing) => sum + count(thing), 0), word]).filter(([n]) => n > 0);
  return [isMesh(value) ? "Mesh" : value.links ? "Lines" : plural(things.length, "object"), ...counts.map(([n, word]) => plural(n, word))].join(", ");
}

export default {
  name: "Instance",
  description: "Copy a drawing, a mesh, lines or objects to every place or transform of a list",
  tags: ["copy", "copies", "many", "duplicate", "clone", "cloner", "repeat", "scatter", "geometry", "blocks", "2d", "3d", "instance on points"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="2" y="9.5" width="4" height="6" fill="currentColor"/><rect x="7" y="6" width="4" height="9.5"/><rect x="12" y="2.5" width="4" height="13"/>
  </svg>`,
  inputs: {
    original: input(union(drawing(), mesh({ position: vector(3) }), linesShape, objectShape, array(union(objectShape, literal(null)))), null, "The thing to copy."),
    places: input(union(spotsShape, array(union(placement, literal(null)))), null, "Where the copies go, one at each place."),
  },
  config: { held: "Origin", view: home },
  view: ["view"],
  validate: { held: choice(...holds), view: angles },
  outputs: ({ shapes }) => ({ copies: output(copiesOf(shapes.original), "All copies together.") }),
  execute: ({ inputs: { original, places }, config: { held } }) => original && places ? { copies: copied(original, places, held).copies } : null,
  preview({ inputs: { original, places }, outputs, config: { held, view }, connected }) {
    const shown = !connected.length ? copied(previewBox(), sampleGrid, held).copies : outputs.copies ?? original ?? (places && marked(places));
    return shown && !shown.layers ? portrait([shown].flat().filter(Boolean), view) : null;
  },
  actions: { look: lookAround },
  display(context) {
    const { config: { held }, ports, preview, error } = context, veiled = !ports.original.connected && !ports.places.connected;
    const flat = !!ports.original.shape?.fields?.layers, [original, places] = [ports.original.value, ports.places.value];
    const told = (key, text) => ui.ports(ui.readout(ports[key].value && text(ports[key].value)), { input: key });
    return [ui.column([
      told("original", kindOf),
      told("places", list => isFrames(list) ? plural(list.filter(Boolean).length, "transform") : plural(withoutGaps(list).length, "place")),
      ui.ports(flat ? flatScreen(!original ? {} : places ? instruments.attempt(() => copied(original, places, held)) : { copies: original, extent: boxOf(original) })
        : solidScreen(preview, { veiled, error }), { output: "copies" }),
      ui.select("held", { options: holds, label: "Held at" }),
    ])];
  },
};
