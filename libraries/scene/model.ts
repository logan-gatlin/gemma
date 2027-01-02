import type { Transform, Address } from "@gemma/core";
import { canvas, field, plate, readout, words } from "@gemma/ui";
import { endings, plural } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { readModel, type ModelMesh } from "./model-file.ts";
import { reader } from "./opened.ts";
import { preview } from "./copies-screen.ts";
import { home } from "./orbit.ts";
import { height, portrait, width } from "./portrait.ts";
import type { Solid } from "./model-plain.ts";

const pane = { width, height, rim: 26 };
type Piece = Omit<Solid, "geometry" | "placement"> & { readonly geometry: ModelMesh; readonly placement: Transform };
const models = reader(readModel);

type Row = {
  /** The path of the 3D file. */
  file: Address<"model/*">;
};

type Result = {
  /** The parts of the file, each with its place and material. */
  objects: readonly Piece[];
};

export default class Model {
  static meta = {
    name: "Model",
    description: "The parts of a 3D file, such as a GLB or OBJ, with their places, materials and pictures",
    tags: ["3d", "file", "mesh", "open", "geometry", ...endings.Models, "collada", "vrml", "lightwave", "file in", "geo", "blender", "import", "asset", "scan", "load"],
    accent: "#8fd0ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M3 1.8h8L15 5.8V16.2H3ZM11 1.8v4h4M9 7.6l3.2 1.8v3.4L9 14.6l-3.2-1.8V9.4ZM5.8 9.4 9 11.2l3.2-1.8M9 11.2v3.4"/>
    </svg>`,
  };
  view = home;
  file: Address<"model/*"> = "";

  async execute({ file }: Row): Promise<Result | undefined> {
    const data = await models.open(this, file);
    if (data) return { objects: data.objects };
  }

  display({ file }: Partial<Row>) {
    const { objects, lacks = [] } = models.known(this, file) ?? {};
    const parts = objects?.length ?? 0, moves = objects?.find(({ rig }) => rig)?.rig?.animations.length ?? 0;
    const triangles = objects?.reduce((sum, { geometry }) => sum + about(geometry).vertices / 3, 0) ?? 0;
    const seen = objects && portrait(objects, this.view, pane);
    const board = preview(this, seen, false, { base: seen ? seen.center[1] - seen.half[1] : 0 });
    const counts = [plural(parts, "part"), plural(triangles, "triangle"), moves && plural(moves, "animation")];
    if (seen) board.child(canvas(width, height, p => {
      p.show(seen.half.map(n => words(2 * n)).join(" × "), 12, 6, width - 24, 18, { color: "#63edcd", size: 12, align: "start" });
    }).absolute().inset(0));
    return plate(
      board.ports({ output: "objects" }),
      field("file"),
      seen && readout(counts.filter(Boolean).join(" · "), { size: 13, color: "quiet" }),
      !!lacks.length && readout(String(lacks[0]) + (lacks.length > 1 ? ` and ${lacks.length - 1} more` : ""), { color: "hand", size: 13 }),
    );
  }
}
