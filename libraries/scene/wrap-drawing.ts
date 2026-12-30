import { all, dense, rgba, type Degrees, type Kind, type Mesh, type Range, type Several, type Span, type Step, type Unit, type Vector2, type Vector3 } from "@gemma/core";
import { column, field, plate, readout, row, words } from "@gemma/ui";
import { nodeError, plugged, plural } from "@gemma/core/internal.ts";
import { ellipse, polygon } from "@gemma/graphics";
import { stacked, type Drawing } from "@gemma/graphics/drawing.ts";
import { locate, pieces, spread, type Faces, type Pieces } from "./attachment.ts";
import { mat } from "./net-view.ts";
import { home } from "./orbit.ts";
import { previewBox } from "./primitives.ts";
import { kept } from "./solids.ts";
import { solid, width } from "./surface-view.ts";
import { net, unfold } from "./unfolding.ts";

const low = 230;
const sticker: Drawing = { layers: [
  { path: ellipse({ width: 127, height: 127 }), fill: rgba(1, 0.42, 0.2) },
  { path: polygon({ width: 77, height: 77, sides: 3 }), fill: rgba(1, 0.93, 0.6) },
] };

const wrapped = kept((faces: Faces, face: number, u: number, v: number, rotation: number, unit: number, sheet: string, ...drawings: readonly Drawing[]) => {
  const spot = locate(faces, { face, u, v });
  if (!spot) throw `This mesh has no face ${face}`;
  const cuts = spread(faces, drawings, spot, { angle: rotation, scale: 1 / unit });
  return { drawingPieces: pieces(faces, cuts), flatNet: net(faces, cuts, { unit, bare: sheet === "Clear" }) };
});

function covered(faces: Faces | undefined, pieces: Pieces | null | undefined) {
  const names = pieces?.map(({ face }) => faces?.find(({ id }) => id === face)?.name).filter(name => name !== undefined);
  if (!names?.length) return null;
  const list = names.join(", ");
  return plural(names.length, "piece") + (list.length > 20 ? "" : " · " + list);
}

type Row = {
  /** The mesh to wrap. */
  mesh: Mesh<{ position: Kind<Vector3>, normal: Kind<Vector3>, uv: Kind<Vector2>, face: Kind<number> }> | null;
  /** A drawing to stick on, from back to front. */
  drawing: Several<readonly (Drawing | null)[] | null>;
  /** Which face the drawing is centered on, by its number. */
  face: Step<1> | null;
  /** How far across the face its middle lies, from 0 to 1. */
  across: Unit<"%"> & Span<0, 1> | null;
  /** How far up the face its middle lies, from 0 to 1. */
  up: Unit<"%"> & Span<0, 1> | null;
  /** How far the drawing is turned, in degrees. */
  rotation: Degrees | null;
  /** How large the drawing is, where 1 is unchanged. */
  scale: Range<0.001> & Step<0.01> | null;
};

type Result = {
  /** The part of the drawing on each face. */
  drawingPieces: Pieces | null;
  /** The mesh unfolded flat with the drawing on it. */
  flatNet: Drawing | null;
};

export default class WrapDrawing {
  static meta = {
    name: "Wrap Drawing",
    description: "Fold drawings around a mesh, as a piece for each face and as a flat net",
    tags: ["face", "surface", "sticker", "decal", "label", "wrap", "fold", "unfold", "net", "seam", "cube", "clip", "cut", "paper", "box", "uv",
      "texture", "mesh", "3d", "2d", "drawing"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M9 1.8 15.4 5.3V12.7L9 16.2 2.6 12.7V5.3ZM2.6 5.3 9 8.8l6.4-3.5M9 8.8v7.4"/><path d="M5.6 7v4.4L9 13.3l3.4-1.9V7L9 8.8Z" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  view = home;
  sheet: "Paper" | "Clear" = "Paper";
  face: Step<1> = 0;
  across: Unit<"%"> & Span<0, 1> = 0.5;
  up: Unit<"%"> & Span<0, 1> = 0.5;
  rotation: Degrees = 0;
  scale: Range<0.001> & Step<0.01> = 1;
  execute(given: readonly Row[]): Result[] {
    const { sheet } = this;
    return given.map(({ mesh, face, across, up, rotation, scale, drawing }) => {
      if (!mesh || face === null || across === null || up === null || rotation === null || scale === null) return { drawingPieces: null, flatNet: null };
      return wrapped(mesh.faces ?? [], face, across, up, rotation, 1 / scale, sheet, ...dense(stacked(drawing)));
    });
  }

  display({ mesh: given, face, across: u, up: v, rotation, scale, drawing }: Row) {
    const { sheet } = this;
    const { outputs, index } = all<WrapDrawing>(), shown = outputs[index];
    const preview = !plugged("mesh"), mesh = preview ? previewBox() : given, faces = mesh?.faces ?? [], unit = 1 / (scale ?? 1);
    const spot = mesh && locate(faces, { face, u, v });
    let drawingPieces = dense(shown?.drawingPieces ?? null), flatNet = dense(shown?.flatNet ?? null), error = nodeError();
    if (preview && mesh && face !== null && u !== null && v !== null && rotation !== null && scale !== null) {
      try {
        const drawings = dense(stacked(drawing));
        ({ drawingPieces, flatNet } = wrapped(faces, face, u, v, rotation, unit, sheet, ...drawings.length ? drawings : [sticker]));
      } catch (fault) { error = String(fault); }
    }
    const inputs = ["mesh", ...drawing.map((_, i) => "drawing" + i), "drawing"], height = Math.max(low, 47 * inputs.length);
    const board = solid(this, { preview, mesh, chosen: spot?.face, height, pieces: drawingPieces });
    inputs.forEach((input, i) => board.ports({ input, at: (20 + 47 * i) / height }));
    const size = shown?.flatNet && faces.length ? unfold(faces).size.map(n => words(n * unit)).join(" × ") + " px" : null;
    return plate(row(
      column(
        board, field("face"), field("across"), field("up"), field("rotation", { step: 1 }), field("scale"),
      ).width(width),
      column(
        mat({ preview, mesh, spot, rotation, net: flatNet, unit, bare: sheet === "Clear", face, u, v }),
        readout(error ?? covered(faces, preview ? null : drawingPieces), { color: error ? "fault" : "cable" }).ports({ output: "drawingPieces" }),
        readout(size, { color: "cable" }).ports({ output: "flatNet" }), field("sheet", { label: "Backing" }),
      ).width(width),
    ).style({ align_items: "FlexStart" }));
  }
}
