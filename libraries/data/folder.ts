import { readdir, stat } from "node:fs/promises";
import { join } from "node:path";
import { array, choice, gp, input, instruments, node, output, string, ui, setting, address } from "@gemma/core";
import { endings, fileFault, filled, keysOf, plural } from "@gemma/core/internal.ts";

const width = 264, rows = 6, pitch = 18, glass = 12 + rows * pitch, height = glass + 32, kinds = ["All", ...keysOf(endings)] as const;
const { compare } = new Intl.Collator("en", { numeric: true, sensitivity: "base" });
const nameOf = (path: string) => path.split(/[\\/]/).findLast(Boolean) ?? path;
type Kind = "All" | keyof typeof endings;
const passes = (name: string, kind: Kind) => kind === "All" || endings[kind].includes(name.slice(name.lastIndexOf(".") + 1).toLowerCase());

export default node({
  name: "Folder",
  settings: { kind: setting(choice(...kinds), "All") },
  inputs: { folder: input(address("/"), "", "The path of the folder.") },
  restart: ["folder"],
  outputs: {
    files: output(array(string()), "The paths of the files in the folder."),
    folders: output(array(string()), "The paths of the folders in it."),
  },
  async execute({ config: { kind }, inputs: { folder: path }, watchFile }) {
    if (!path?.trim()) return null;
    const folder = watchFile(path), near = /^\s*file:/i.test(path) ? folder : path.trim();
    const entries = await readdir(folder, { withFileTypes: true }).catch(error => { throw fileFault(error, path.trim(), "folder"); });
    const files: string[] = [], folders: string[] = [];
    for (const entry of entries.sort((a, b) => compare(a.name, b.name))) {
      const own = join(near, entry.name), about = entry.isSymbolicLink() ? await stat(own).catch(() => null) : entry;
      if (/^\.|^(?:thumbs\.db|desktop\.ini)$/i.test(entry.name) || !about) continue;
      if (about.isDirectory()) folders.push(own);
      else if (about.isFile() && passes(entry.name, kind)) files.push(own);
    }
    return { files, folders };
  },
  display(context) {
    const { outputs, busy, error } = context, path = (instruments.sample(context, "folder") ?? "").trim(), known = filled(outputs), { files, folders } = known ? outputs : { files: [], folders: [] };
    const face = instruments.face(width, height, p => {
      const { mint, amber, red, low, dim } = instruments, middle = (glass + 3 + height) / 2;
      const names = [...files.slice(0, rows).map(path => [nameOf(path), mint] as const), ...folders.slice(0, rows).map(path => [nameOf(path) + "/", low] as const)].slice(0, rows);
      p.well(0, 0, width, glass);
      p.well(0, glass + 3, width, height - glass - 3);
      if (error) instruments.complain(p, error, width, glass);
      else p.note(!names.length && !busy && "—", { y: glass / 2 });
      const more = files.length + folders.length > rows;
      names.forEach(([name, ink], i) => p.text(name, 12, 20 + i * pitch, more && i === rows - 1 ? gp.fade(ink, 0.4) : ink, 13, "start", width - 24));
      if (path) p.lamp(busy || !!error || known, 16, middle, 5, error ? red : busy ? amber : mint);
      if (!known) return;
      p.text([plural(files.length, "file"), ...folders.length ? [plural(folders.length, "folder")] : []].join(", "), 30, middle + 4.5, files.length || folders.length ? mint : dim, 13, "start");
      p.text("on change", width - 10, middle + 4.5, low, 13, "end");
    });
    return [
      instruments.mount(ui.fixed(width, height, face), {}, { files: glass / 2, folders: (glass + 3 + height) / 2 }),
      ui.textLine("folder"),
      ui.select("kind", { width }),
    ];
  },

  description: "The files and folders in a folder, always up to date",
  tags: ["directory", "files", "list", "read", "path", "pictures", "images", "sounds", "browse", "watch", "data"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 14.2V4.2h4.8l1.8 2H16v8z"/>
  </svg>`,
  accent: "#9bd3a6",
});
