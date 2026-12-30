import { all, dense, type Kind, type Mesh, type Vector2, type Vector3 } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { memo, nodeError, plugged, plural, typeOf } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { hasSplats } from "./dots.ts";
import { assemble } from "@gemma/graphics";
import { boxOf, copied, dealt, drawingsIn, formsOf, geometryOf, isDrawn, isMesh, type Drawn, type Geometry, type Solid } from "./copies.ts";
import { flatScreen, preview } from "./copies-screen.ts";
import { markerFor } from "./marker.ts";
import { home } from "./orbit.ts";
import { eachFrame, isFrames, placesOf, present, withoutGaps, type Frames, type Places, type Spots } from "./places.ts";
import { portrait } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import type { Lines, Thing } from "./shapes.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";

type Flat = Drawing | readonly (Drawing | { position: Vector2 | Vector3; drawing: Drawing } | null)[];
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
  if ("layers" in value) return true;
  if (!Array.isArray(value)) return false;
  const first = value.find(item => item !== null);
  if (first) return "layers" in first || "drawing" in first;
  const kind = typeOf<Kind>("original");
  return !!kind && isDrawn(kind);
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
  if (isFlat(value)) {
    const first = value.find(item => item !== null);
    const pieces = first ? "drawing" in first : formsOf(typeOf("original")).every(({ fields }) => fields?.drawing);
    return plural(value.length, pieces ? "text piece" : "drawing");
  }
  const things = solidsIn(value).map(geometryOf);
  const counts = Object.entries(countOf).map(([word, count]) => [things.reduce((sum, thing) => sum + count(thing), 0), word] as const).filter(([n]) => n > 0);
  return [isMesh(value) ? "Mesh" : "links" in value ? "Lines" : plural(things.length, "object"), ...counts.map(([n, word]) => plural(n, word))].join(", ");
}

type Model = Lines | Thing | readonly (Thing | null)[];
type Surface = { position: Kind<Vector3> };
type Original = Flat | Mesh<Surface> | Model;
type Copies<T> = T extends Flat ? Drawing : T;

type Row<T> = {
  /** The thing to copy, or a list with one drawing for each place. */
  original: T | null;
  /** Where the copies go, one at each place. */
  places: Spots | Frames | null;
};

type Result<T> = {
  /** All copies together. */
  copies: Copies<T> | null;
};

export default class Instance<T extends Original> {
  static meta = {
    name: "Instance",
    description: "Copy a drawing, a mesh, lines or objects to every place or transform of a list",
    tags: ["copy", "copies", "many", "duplicate", "clone", "cloner", "repeat", "scatter", "geometry", "blocks", "2d", "3d", "instance on points"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <rect x="2" y="9.5" width="4" height="6" fill="currentColor"/><rect x="7" y="6" width="4" height="9.5"/><rect x="12" y="2.5" width="4" height="13"/>
    </svg>`,
  };
  view = home;
  held: "Origin" | "Middle" | "Base" = "Origin";

  execute(given: readonly Row<T>[]): Result<T>[] {
    const { held } = this;
    return given.map(({ original, places }) => ({
      copies: original && places ? (isFlat(original) ? flatCopies(original, places, held) : copied(original, places, held)).copies : null,
    })) as Result<T>[];
  }

  display({ original, places }: Row<Original>) {
    const { held } = this;
    const { outputs, index } = all<Instance<Original>>(), result = outputs[index], copies = result?.copies;
    const error = nodeError(), loose = !plugged("places"), own = original && isFlat(original) ? original : null;
    const drawing = own && ("layers" in own ? dense(own) : together(own));
    const flat = !error && own && places && copies ? flatCopies(own, places, held) : null;
    const thing = original && !isFlat(original) ? original : null;
    const shown = !result || error || drawing ? null : loose && !plugged("original") ? copied(previewBox(), sampleGrid, held).copies : (copies as typeof thing) ?? thing ?? (places && marked(places));
    const picture = shown && portrait(solidsIn(shown), this.view);
    const count = places && (isFrames(places) ? plural(present(places).length, "transform") : plural(withoutGaps(places).length, "place"));
    return plate(
      readout(original && kindOf(original), { color: "cable" }).ports({ input: "original" }),
      (loose && plugged("original") ? readout("Connect places", { color: "hand" }) : readout(count, { color: "cable" })).ports({ input: "places" }),
      (drawing ? flatScreen(flat?.copies ?? (error ? null : drawing), flat?.extent ?? boxOf(drawing), loose) : preview(this, picture, loose)).ports({ output: "copies" }),
      field("held", { label: "Held at" }),
    );
  }
}
