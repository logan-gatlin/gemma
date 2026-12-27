import { array, input, mesh, node, optional, output, string, struct, vector, type Kind, type Mesh, type Transform, address, signal } from "@gemma/core";
import { canvas, field, plate, readout, words } from "@gemma/ui";
import { again, busy, fileName, plural, watchFile } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { stampOf } from "./file-stamp.ts";
import { readModel } from "./model-file.ts";
import { preview } from "./copies-screen.ts";
import { viewSetting } from "./orbit.ts";
import { height, portrait, width } from "./portrait.ts";
import { rigShape } from "./rig.ts";
import { materialShape, placement } from "./shapes.ts";
import type { Solid } from "./model-plain.ts";

const pane = { width, height, rim: 26 };
type Piece = Solid & { readonly geometry: Mesh; readonly placement: Transform };
interface Known { readonly file?: string | null; readonly objects?: readonly Piece[] | null; readonly files?: readonly (readonly [path: string, stamp: string])[]; readonly lacks?: readonly unknown[]; readonly parts?: number; readonly moves?: number; readonly triangles?: number }
const part = struct({ name: string(), geometry: mesh({ position: vector(3), normal: vector(3) }), placement, material: optional(materialShape), rig: optional(rigShape) }, "object") as Kind<Piece>;

export default node({
  name: "Model",
  description: "The parts of a 3D file, such as a GLB or OBJ, with their places, materials and pictures",
  tags: ["3d", "file", "mesh", "open", "geometry", "glb", "gltf", "obj", "stl", "ply", "file in", "geo", "blender", "import", "asset", "scan", "load"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M3 1.8h8L15 5.8V16.2H3ZM11 1.8v4h4M9 7.6l3.2 1.8v3.4L9 14.6l-3.2-1.8V9.4ZM5.8 9.4 9 11.2l3.2-1.8M9 11.2v3.4"/>
  </svg>`,
  settings: { view: viewSetting },
  inputs: { file: input(address("model/*"), "", "The path of the 3D file.") },
  outputs: { objects: output(array(part), "The parts of the file, each with its place and material.") },
  async execute({ file }, { file: opened, objects: known, files: old = [], lacks: lacked = [] }: Known) {
    if (!file?.trim()) return null;
    const asked = again() || file !== opened, seen = await Promise.all(old.map(([path]) => stampOf(path)));
    const anew = asked || !known || seen.some((stamp, i) => stamp !== old[i][1]);
    const { files, lacks, objects } = anew ? await readModel(fileName(file), signal(), watchFile) : { files: old, lacks: lacked, objects: known };
    if (!anew) files.forEach(([path]) => watchFile(path));
    return {
      objects, files, lacks, parts: objects.length, moves: objects.find(({ rig }) => rig)?.rig?.animations.length ?? 0, triangles: objects.reduce((sum, { geometry }) => sum + about(geometry).vertices / 3, 0),
      picture: ({ view }, { objects }) => objects && portrait(objects.filter(object => object !== null), view, pane),
    };
  },
  display(_, { objects, picture, lacks = [], parts = 0, moves = 0, triangles = 0, error }) {
    const seen: ReturnType<typeof portrait> = objects && picture;
    const board = preview(seen, false, busy() ? null : error, { base: seen ? seen.center[1] - seen.half[1] : 0 });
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
  },
});
