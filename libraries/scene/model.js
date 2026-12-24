import { array, createTexture, endings, gp, input, instruments, mesh, optional, plural, readBuffer, string, struct, ui, vector, vectors } from "@gemma/core";
import { readModel, stampOf } from "./model-file.js";
import { angles, home, orbit, scaleBar, turned } from "./orbit.js";
import { portrait } from "./portrait.js";
import { rigShape } from "./rig.js";
import { materialShape, placement } from "./shapes.js";

const { max } = Math, { minus } = vectors, pane = { width: 290, height: 254, rim: 24 }, { width, height } = pane;
const kinds = { filters: [["3D files", endings.Models]] };
const part = struct({ name: string(), geometry: mesh({ position: vector(3), normal: vector(3) }), placement: optional(placement), material: optional(materialShape), rig: optional(rigShape) }, "object");

const pictureOf = (() => {
  let last;
  return ({ text, ...size }) => {
    if (last?.text !== text) last = { text, picture: createTexture(size, Uint8Array.fromBase64(text)) };
    return last.picture;
  };
})();

let held;

export default {
  name: "Model",
  description: "The parts of a 3D file, such as a GLB or OBJ, with their places, materials and pictures",
  tags: ["3d", "file", "import", "open", "mesh", "geometry", "glb", "gltf", "obj", "stl", "ply", "file in", "geo", "blender", "asset", "scan"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M3 1.8h8L15 5.8V16.2H3ZM11 1.8v4h4M9 7.6l3.2 1.8v3.4L9 14.6l-3.2-1.8V9.4ZM5.8 9.4 9 11.2l3.2-1.8M9 11.2v3.4"/>
  </svg>`,
  stateful: true,
  restart: ["path"],
  config: { view: home },
  validate: { view: angles },
  inputs: { path: input(string(), "") },
  outputs: { objects: array(part) },
  pixels: [],
  labels: { inputs: { path: "File" } },
  async execute({ inputs: { path }, config: { view }, previous, again, changed, signal, watchFile, saveState, report }) {
    if (!path) return null;
    let { files, lacks } = previous?.state ?? {}, objects = previous?.outputs.objects;
    const seen = files && await Promise.all(files.map(([file]) => stampOf(file)));
    if (again || changed("path") || !objects || seen.some((stamp, i) => stamp !== files[i][1])) {
      const read = await readModel(path, signal, watchFile);
      ({ files, lacks, objects } = read);
      held = { files: files.join(), objects };
    } else files.forEach(([file]) => watchFile(file));
    if (held?.files !== files.join()) held = { files: files.join(), objects };
    saveState({ files, lacks });
    const about = { lacks, parts: objects.length, moves: objects.find(({ rig }) => rig)?.rig.animations.length ?? 0, triangles: objects.reduce((sum, { geometry }) => sum + geometry.vertices / 3, 0) };
    try {
      const seen = portrait(held.objects, view, pane), { width, height } = seen?.picture.texture ?? {};
      report({ ...about, ...seen, picture: seen && { width, height, text: readBuffer(seen.picture, "rgba8").toBase64() } });
    } catch (error) {
      report({ ...about, fault: error.message ?? error });
    }
    return { objects };
  },
  actions: { look: drag => turned(drag, [width, height]) },
  display(context) {
    const { report, busy, error } = context, seen = context.output("objects") && report, fault = seen?.fault ?? (seen || busy ? null : error);
    const panel = instruments.face(width, height, p => {
      const { mint, low } = instruments;
      p.well(0, 0, width, height);
      if (fault) return instruments.complain(p, fault, width, height);
      if (!seen?.picture) return p.note("—");
      const { center, half, scale, view, parts, moves, triangles, lacks } = seen, eye = orbit(view);
      const px = point => { const [x, y] = eye.look(minus(point, center)); return [width / 2 + scale * x, height / 2 - scale * y]; };
      const base = center[1] - half[1], reach = max(half[0], half[2]);
      p.path([-1, 0, 1].flatMap(n => [[[n, -1], [n, 1]], [[-1, n], [1, n]]]).map(line =>
        gp.trail(line.map(([x, z]) => px([center[0] + x * reach, base, center[2] + z * reach])))).join(""), "#3a5a58", 0.8);
      p.picture(pictureOf(seen.picture), 0, 0, width, height);
      scaleBar(p, scale);
      p.text(12, 20, half.map(n => instruments.formatNumber("default", 2 * n, { digits: 4, compact: true }).text).join(" × "), mint, 11, "start");
      p.text(width - 12, height - 11, [plural(parts, "part"), plural(triangles, "triangle"), ...(moves ? [plural(moves, "animation")] : [])].join(", "), low, 11, "end");
      if (lacks.length) p.text(12, 36, lacks[0] + (lacks.length > 1 ? ` and ${lacks.length - 1} more` : ""), instruments.amber, 11, "start", width - 24);
    });
    if (seen) panel.cursor("grab").onDrag(ui.action("look"));
    return [
      ui.ports(ui.fixed(width, height, panel), { output: "objects" }),
      instruments.fileLine(context, "path", { width, press: ui.file("path", kinds) }),
    ];
  },
};
