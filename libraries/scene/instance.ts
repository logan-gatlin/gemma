import { dense, array, choice, input, mesh, node, output, union, vector, setting, typeOf, type Gappy, type Vector3, type Kind } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { memo, plural } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { hasSplats } from "./dots.ts";
import { assemble, drawing } from "@gemma/graphics";
import { boxOf, copied, copiesOf, dealt, drawingsIn, formsOf, geometryOf, holds, isDrawn, isMesh, piece, type Drawn, type Geometry, type Solid } from "./copies.ts";
import { flatScreen, preview } from "./copies-screen.ts";
import { markerFor } from "./marker.ts";
import { viewSetting } from "./orbit.ts";
import { eachFrame, framesShape, isFrames, placesOf, present, spotsShape, withoutGaps, type Frames, type Places } from "./places.ts";
import { portrait } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import { linesShape, objectShape, placement } from "./shapes.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";

type Flat = Gappy<Drawing> | readonly (Drawn | null)[];
type Original = Flat | Solid | readonly (Solid | null)[];
const sampleGrid = Array.from({ length: 9 }, (_, i): Vector3 => [(i % 3 - 1) * 160, 0, (Math.floor(i / 3) - 1) * 160]);

function spotsOf(places: Places | Frames) {
  if (!isFrames(places)) return withoutGaps(places);
  const spots: Vector3[] = [];
  eachFrame(places, (_, frame) => spots.push([frame[9], frame[10], frame[11]]));
  return placesOf(spots);
}
const marked = (places: Places | Frames) => copied(markerFor(spotsOf(places)), places, "Origin").copies;

const countOf = { triangle: (thing: Geometry) => isMesh(thing) ? about(thing).vertices / 3 : 0, dot: (thing: Geometry) => "length" in thing && !hasSplats(thing) ? thing.length : 0, splat: (thing: Geometry) => "length" in thing && hasSplats(thing) ? thing.length : 0 };
const solidsIn = (value: Solid | readonly (Solid | null)[]) => (Array.isArray(value) as boolean ? value as readonly (Solid | null)[] : [value as Solid]).filter(thing => thing !== null);
const isFlat = (value: Original): value is Flat => {
  const kind = typeOf<Kind>("original");
  return "layers" in value || !!kind && isDrawn(kind);
};
const flatCopies = (value: Flat, places: Places | Frames, held: string) => "layers" in value ? copied(dense(value), places, held) : dealt(drawingsIn(value), places, held);
const together = memo((list: readonly (Drawn | null)[]) => {
  const drawings = drawingsIn(list);
  return assemble(list.flatMap((item, i) => {
    const drawing = drawings[i];
    return item && drawing ? [{ position: "layers" in item ? [0, 0] as const : dense(item.position), drawing }] : [];
  }));
});
function kindOf(value: Original) {
  if ("layers" in value) return "Drawing";
  if (isFlat(value)) return plural(value.length, formsOf(typeOf("original")).every(({ fields }) => fields?.drawing) ? "text piece" : "drawing");
  const things = solidsIn(value).map(geometryOf);
  const counts = Object.entries(countOf).map(([word, count]) => [things.reduce((sum, thing) => sum + count(thing), 0), word] as const).filter(([n]) => n > 0);
  return [isMesh(value) ? "Mesh" : "links" in value ? "Lines" : plural(things.length, "object"), ...counts.map(([n, word]) => plural(n, word))].join(", ");
}

const single = [drawing(), mesh({ position: vector(3) }), linesShape, objectShape, array(objectShape)] as const;
const original = union(...single, array(union(drawing(), piece)));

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
    original: input(original, null, "The thing to copy, or a list with one drawing for each place."),
    places: input(union(spotsShape, framesShape, array(placement)), null, "Where the copies go, one at each place."),
  },
  outputs: () => ({ copies: output(copiesOf(typeOf<typeof original>("original") ?? union(...single)), "All copies together.") }),
  execute: ({ original, places, held }) => ({
    copies: original && places ? (isFlat(original) ? flatCopies(original, places, held) : copied(original, places, held)).copies : null,
    picture: ({ original, places, held, view }, { copies }) => {
      const thing = original && !isFlat(original) ? original : null;
      if (original && !thing) return null;
      const shown = !typeOf("original") && !typeOf("places") ? copied(previewBox(), sampleGrid, held).copies : (copies as typeof thing) ?? thing ?? (places && marked(places));
      return shown ? portrait(solidsIn(shown), view) : null;
    },
  }),
  display({ original, places, held }, { picture, error, copies }) {
    const loose = !typeOf("places"), own = original && isFlat(original) ? original : null;
    const drawing = own && ("layers" in own ? dense(own) : together(own));
    const flat = own && !error && places && copies ? flatCopies(own, places, held) : null;
    const count = places && (isFrames(places) ? plural(present(places).length, "transform") : plural(withoutGaps(places).length, "place"));
    return plate(
      readout(original && kindOf(original), { color: "cable" }).ports({ input: "original" }),
      (loose && typeOf("original") ? readout("Connect places", { color: "hand" }) : readout(count, { color: "cable" })).ports({ input: "places" }),
      (drawing ? flatScreen(flat?.copies ?? (error ? null : drawing), flat?.extent ?? boxOf(drawing), loose) : preview(picture, loose, error)).ports({ output: "copies" }),
      field("held", { label: "Held at" }),
    );
  },
});
