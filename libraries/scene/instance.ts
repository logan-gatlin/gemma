import { array, choice, input, instruments, mesh, node, output, ui, union, vector, setting, typeOf, type Vector3 } from "@gemma/core";
import { dense, plural } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { drawing } from "@gemma/graphics";
import { boxOf, copied, copiesOf, geometryOf, holds, isMesh, type Geometry, type Solid } from "./copies.ts";
import { flatScreen, solidScreen } from "./copies-screen.ts";
import { markerFor } from "./marker.ts";
import { lookAround, viewSetting } from "./orbit.ts";
import { isFrames, placesOf, spotsShape, withoutGaps, type Frames, type Places } from "./places.ts";
import { portrait } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import { linesShape, objectShape, placement } from "./shapes.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";

type Original = Drawing | Solid | readonly (Solid | null)[];
const sampleGrid = Array.from({ length: 9 }, (_, i): Vector3 => [(i % 3 - 1) * 160, 0, (Math.floor(i / 3) - 1) * 160]);

const spotsOf = (places: Places | Frames) => isFrames(places) ? placesOf(places.filter(place => place !== null).map(({ origin }) => origin)) : withoutGaps(places);
const marked = (places: Places | Frames) => copied(markerFor(spotsOf(places)), places, "Origin").copies;

const countOf = { triangle: (thing: Geometry) => isMesh(thing) ? about(thing).vertices / 3 : 0, dot: (thing: Geometry) => "length" in thing ? thing.length : 0 };
const solidsIn = (value: Solid | readonly (Solid | null)[]) => (Array.isArray(value) as boolean ? value as readonly (Solid | null)[] : [value as Solid]).filter(thing => thing !== null);
function kindOf(value: Original) {
  if ("layers" in value) return "Drawing";
  const things = solidsIn(value).map(geometryOf);
  const counts = Object.entries(countOf).map(([word, count]) => [things.reduce((sum, thing) => sum + count(thing), 0), word] as const).filter(([n]) => n > 0);
  return [isMesh(value) ? "Mesh" : "links" in value ? "Lines" : plural(things.length, "object"), ...counts.map(([n, word]) => plural(n, word))].join(", ");
}

const original = union(drawing(), mesh({ position: vector(3) }), linesShape, objectShape, array(objectShape));

export default node({
  name: "Instance",
  description: "Copy a drawing, a mesh, lines or objects to every place or transform of a list",
  tags: ["copy", "copies", "many", "duplicate", "clone", "cloner", "repeat", "scatter", "geometry", "blocks", "2d", "3d", "instance on points"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="2" y="9.5" width="4" height="6" fill="currentColor"/><rect x="7" y="6" width="4" height="9.5"/><rect x="12" y="2.5" width="4" height="13"/>
  </svg>`,
  settings: { held: setting(choice(...holds), "Origin"), view: viewSetting },
  inputs: {
    original: input(original, null, "The thing to copy."),
    places: input(union(spotsShape, array(placement)), null, "Where the copies go, one at each place."),
  },
  outputs: () => ({ copies: output(copiesOf(typeOf<typeof original>("original") ?? original), "All copies together.") }),
  execute: ({ original, places, held }) => ({
    copies: original && places ? copied("layers" in original ? dense(original) : original, places, held).copies : null,
    picture: ({ original, places, held, view }, { copies }) => {
      const shown = !typeOf("original") && !typeOf("places") ? copied(previewBox(), sampleGrid, held).copies : copies ?? original ?? (places && marked(places));
      return shown && !("layers" in shown) ? portrait(solidsIn(shown), view) : null;
    },
  }),
  actions: { look: lookAround },
  display({ config: { held }, ports, error }, { picture }) {
    const veiled = !ports.original.connected && !ports.places.connected;
    const flat = !!ports.original.shape?.fields?.layers, original = ports.original.value, places = ports.places.value, drawn = original && "layers" in original ? original : null;

    return [ui.column([
      ui.ports(ui.readout(original && kindOf(original)), { input: "original" }),
      ui.ports(ui.readout(places && (isFrames(places) ? plural(places.filter(place => place !== null).length, "transform") : plural(withoutGaps(places).length, "place"))), { input: "places" }),
      ui.ports(flat ? flatScreen(!drawn ? {} : places ? instruments.attempt(() => copied(drawn, places, held)) : { copies: drawn, extent: boxOf(drawn) })
        : solidScreen(picture, { veiled, error }), { output: "copies" }),
      ui.select("held", { label: "Held at" }),
    ])];
  },
});
