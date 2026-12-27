import { array, choice, input, mesh, node, output, union, vector, setting, typeOf, type Gappy, type Vector3 } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { dense, plural } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { drawing } from "@gemma/graphics";
import { boxOf, copied, copiesOf, geometryOf, holds, isMesh, type Geometry, type Solid } from "./copies.ts";
import { flatScreen, preview } from "./copies-screen.ts";
import { markerFor } from "./marker.ts";
import { viewSetting } from "./orbit.ts";
import { isFrames, placesOf, spotsShape, withoutGaps, type Frames, type Places } from "./places.ts";
import { portrait } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import { linesShape, objectShape, placement } from "./shapes.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";

type Original = Gappy<Drawing> | Solid | readonly (Solid | null)[];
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
  display({ original, places, held }, { picture, error, copies }) {
    const veiled = !typeOf("original") && !typeOf("places"), drawing = original && "layers" in original ? dense(original) : null;
    const flat = drawing && !error && places && copies ? copied(drawing, places, held) : null;
    const count = places && (isFrames(places) ? plural(places.filter(place => place !== null).length, "transform") : plural(withoutGaps(places).length, "place"));
    return plate(
      readout(original && kindOf(original), { color: "cable" }).ports({ input: "original" }),
      readout(count, { color: "cable" }).ports({ input: "places" }),
      (drawing ? flatScreen(flat?.copies ?? (error ? null : drawing), flat?.extent ?? boxOf(drawing)) : preview(picture, veiled, error)).ports({ output: "copies" }),
      field("held", { label: "Held at" }),
    );
  },
});
