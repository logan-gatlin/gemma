import { array, gp, input, instruments, mesh, node, optional, output, string, struct, ui, vector, type Kind, type Mesh, type Transform, type Vector2, type Vector3, address } from "@gemma/core";
import { again, fileName, plural, signal, vectors, watchFile } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { readModel, stampOf } from "./model-file.ts";
import { lookAround, orbit, scaleBar, viewSetting } from "./orbit.ts";
import { portrait } from "./portrait.ts";
import { rigShape } from "./rig.ts";
import { materialShape, placement } from "./shapes.ts";
import type { Solid } from "./model-plain.ts";

const { max } = Math, { minus } = vectors, pane = { width: 290, height: 254, rim: 24 }, { width, height } = pane;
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
  restart: ["file"],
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
  actions: { look: lookAround },
  display({ outputs: { objects }, busy, error }, { picture, lacks = [], parts = 0, moves = 0, triangles = 0 }) {
    const seen: ReturnType<typeof portrait> | null = objects && picture, fault = busy ? null : error ?? (seen && instruments.faultOf(seen.picture));
    const panel = instruments.face(width, height, p => {
      const { mint, low } = instruments;
      p.well(0, 0, width, height);
      if (fault) return instruments.complain(p, fault);
      if (!seen) return p.note("—");
      const { center, half, scale, view } = seen, eye = orbit(view);
      const px = (point: Vector3): Vector2 => { const [x, y] = eye.look(minus(point, center)); return [width / 2 + scale * x, height / 2 - scale * y]; };
      const base = center[1] - half[1], reach = max(half[0], half[2]);
      p.path([-1, 0, 1].flatMap(n => [[[n, -1], [n, 1]], [[-1, n], [1, n]]]).map(line =>
        gp.trail(line.map(([x, z]) => px([center[0] + x * reach, base, center[2] + z * reach])))).join(""), "#3a5a58", 0.8);
      p.picture(seen.picture, 0, 0, width, height);
      scaleBar(p, scale);
      p.text(half.map(n => instruments.numberText(2 * n, { digits: 4 })).join(" × "), 12, 20, mint, 11, "start");
      p.text([plural(parts, "part"), plural(triangles, "triangle"), ...(moves ? [plural(moves, "animation")] : [])].join(", "), width - 12, height - 11, low, 11, "end");
      if (lacks.length) p.text(String(lacks[0]) + (lacks.length > 1 ? ` and ${lacks.length - 1} more` : ""), 12, 36, instruments.amber, 11, "start", width - 24);
    });
    if (seen) panel.onDrag(ui.action("look"), { follows: true });
    return [
      ui.ports(ui.fixed(width, height, panel), { output: "objects" }),
      ui.textLine("file"),
    ];
  },
});
