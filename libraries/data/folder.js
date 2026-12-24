import { readdir, stat } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { array, choice, endings, gp, input, instruments, plural, string, ui } from "@gemma/core";

const width = 264, rows = 6, pitch = 18, glass = 12 + rows * pitch, height = glass + 32, kinds = ["All", ...Object.keys(endings)];
const { compare } = new Intl.Collator("en", { numeric: true, sensitivity: "base" });
const reasons = {
  ENOENT: "There is no such folder",
  ENOTDIR: "This is a file, not a folder",
  EACCES: "Gemma may not read this folder",
  EPERM: "Gemma may not read this folder",
};

const placeOf = path => /^file:\/\//i.test(path) ? fileURLToPath(path) : path;
const nameOf = path => path.split(/[\\/]/).findLast(Boolean) ?? path;
const passes = (name, kind) => kind === "All" || endings[kind].includes(name.slice(name.lastIndexOf(".") + 1).toLowerCase());

export default {
  name: "Folder",
  config: { kind: "All" },
  validate: { kind: choice(...kinds) },
  inputs: { path: input(string(), "") },
  restart: ["path"],
  outputs: { files: array(string()), folders: array(string()) },
  labels: { inputs: { path: "Folder" } },
  async execute({ config: { kind }, inputs: { path }, watchFile }) {
    if (!path?.trim()) return null;
    const folder = placeOf(path.trim());
    watchFile(folder);
    const entries = await readdir(folder, { withFileTypes: true }).catch(error => { throw reasons[error.code] ?? error.message; });
    const files = [], folders = [];
    for (const entry of entries.sort((a, b) => compare(a.name, b.name))) {
      const own = join(folder, entry.name), about = entry.isSymbolicLink() ? await stat(own).catch(() => null) : entry;
      if (/^\.|^(?:thumbs\.db|desktop\.ini)$/i.test(entry.name) || !about) continue;
      if (about.isDirectory()) folders.push(own);
      else if (about.isFile() && passes(entry.name, kind)) files.push(own);
    }
    return { files, folders };
  },
  display(context) {
    const { output, busy, error } = context, path = (instruments.sample(context, "path") ?? "").trim(), files = output("files"), folders = output("folders");
    const face = instruments.face(width, height, p => {
      const { mint, amber, red, low, dim } = instruments, middle = (glass + 3 + height) / 2, known = files !== null;
      const names = known ? [...files.slice(0, rows).map(path => [nameOf(path), mint]), ...folders.slice(0, rows).map(path => [nameOf(path) + "/", low])].slice(0, rows) : [];
      p.well(0, 0, width, glass);
      p.well(0, glass + 3, width, height - glass - 3);
      if (error) instruments.complain(p, error, width, glass);
      else p.note(!names.length && !busy && "—", { y: glass / 2 });
      const more = known && files.length + folders.length > rows;
      names.forEach(([name, ink], i) => p.text(12, 20 + i * pitch, name, more && i === rows - 1 ? gp.fade(ink, 0.4) : ink, 13, "start", width - 24));
      p.lamp(16, middle, !!path && (busy || !!error || known), 5, error ? red : busy ? amber : mint);
      if (!known) return;
      p.text(30, middle + 4.5, [plural(files.length, "file"), ...folders.length ? [plural(folders.length, "folder")] : []].join(", "), files.length || folders.length ? mint : dim, 13, "start");
      p.text(width - 10, middle + 4.5, "on change", low, 13, "end");
    });
    return [
      instruments.mount(ui.fixed(width, height, face), {}, { files: glass / 2, folders: (glass + 3 + height) / 2 }),
      instruments.fileLine(context, "path", { width, press: ui.folder("path") }),
      instruments.sheets(context, "kind", [{ options: kinds.map(kind => [kind, kind]) }], { width, columns: 3 }),
    ];
  },

  description: "The files and folders in a folder, always up to date",
  tags: ["directory", "files", "list", "read", "path", "pictures", "images", "sounds", "browse", "watch", "data"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 14.2V4.2h4.8l1.8 2H16v8z"/>
  </svg>`,
  accent: "#9bd3a6",
};
