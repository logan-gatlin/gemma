import { all, type Mesh, type Kind, type Vector3, type Vector2, type Step, type Unit, type Span, type Transform, type Degrees } from "@gemma/core";
import { nodeError, plugged } from "@gemma/core/internal.ts";
import { field, plate, readout, words } from "@gemma/ui";
import { locate, pose, type Faces, type Seat } from "./attachment.ts";
import { home } from "./orbit.ts";
import { previewBox } from "./primitives.ts";
import { solid } from "./surface-view.ts";

const height = 230;

function standing(mesh: Mesh, spot: Seat | null, face: number, rotation: number) {
  const transform = spot && pose(mesh, spot, rotation);
  if (!transform) throw spot ? "This place is off the surface" : `This mesh has no face ${face}`;
  return { transform };
}

function spotted(faces: Faces | undefined, spot: Seat | null, u: number | null, v: number | null, fault: string | null | undefined) {
  const name = faces?.find(({ id }) => id === spot?.face)?.name ?? "—";
  if (fault || !spot) return readout(fault ?? null, { color: fault ? "fault" : "quiet" });
  const pair = (x: number | null, y: number | null) => [x, y].map(n => words(n, "%")).join(", ");
  const at = pair(spot.u, spot.v);
  return readout(at === pair(u, v) ? name : `${name}  (${at})`, { color: "cable" });
}

type Row = {
  /** The mesh to sit on. */
  mesh: Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3>; uv: Kind<Vector2>; face: Kind<number> }> | null;
  /** Which face to sit on, by its number. */
  face: Step<1> | null;
  /** How far across the face it sits, from 0 to 1. */
  across: Unit<"%"> & Span<0, 1> | null;
  /** How far up the face it sits, from 0 to 1. */
  up: Unit<"%"> & Span<0, 1> | null;
  /** How far it is turned on the face, in degrees. */
  rotation: Degrees | null;
};

type Result = {
  /** The place and direction on the face, to put something there. */
  transform: Transform<3> | null;
};

export default class AttachToSurface {
  static meta = {
    name: "Attach to Surface",
    description: "A transform that sits on a face of a mesh",
    tags: ["face", "surface", "pin", "place", "normal", "stick", "label", "uv", "mesh", "anchor", "cube", "3d", "transform", "scene"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.6 9.6 1.8 11.7 9 15.8l7.2-4.1-3.8-2.1"/><path d="M9 11.8C6.6 9 5.4 7.4 5.4 5.6a3.6 3.6 0 0 1 7.2 0C12.6 7.4 11.4 9 9 11.8Z"/><circle cx="9" cy="5.5" r=".9" fill="currentColor"/>
    </svg>`,
  };
  view = home;
  face: Step<1> = 0;
  across: Unit<"%"> & Span<0, 1> = 0.5;
  up: Unit<"%"> & Span<0, 1> = 0.5;
  rotation: Degrees = 0;

  execute(rows: readonly Row[]): Result[] {
    return rows.map(({ mesh, face, across, up, rotation }) => {
      if (!mesh || face === null || across === null || up === null || rotation === null) return { transform: null };
      const spot = locate(mesh.faces ?? [], { face, u: across, v: up });
      return standing(mesh, spot, face, rotation);
    });
  }

  display({ mesh: given, face, across: u, up: v, rotation }: Row) {
    const { outputs, index } = all<AttachToSurface>();
    const preview = !plugged("mesh"), mesh = preview ? previewBox() : given, spot = mesh && locate(mesh.faces ?? [], { face, u, v });
    let placed = outputs[index]?.transform, fault = nodeError();
    if (preview && mesh && face !== null && u !== null && v !== null && rotation !== null) {
      try { placed = standing(mesh, spot, face, rotation).transform; } catch (error) { fault = String(error); }
    }
    return plate(
      solid(this, { mesh, height, placed, preview, chosen: spot?.face, face, across: u, up: v, rotation }).ports({ input: "mesh" }),
      spotted(mesh?.faces, spot, u, v, fault).ports({ output: "transform" }),
      field("face"), field("across"), field("up"), field("rotation", { step: 1 }),
    );
  }
}
