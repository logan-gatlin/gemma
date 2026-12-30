import { join } from "node:path";
import { all, signal, read, type Address } from "@gemma/core";
import { busy, endings, fileAddress, fileName, unescapeName } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";

const width = 304, pitch = 20, height = 8 * pitch;
const nameOf = (path: string) => unescapeName(path.split(/[\\/]/).findLast(Boolean) ?? path);
type Kind = "All" | keyof typeof endings;
const passes = (name: string, kind: Kind) => kind === "All" || endings[kind].includes(name.slice(name.lastIndexOf(".") + 1).toLowerCase());

type Row = {
  /** The path of the folder. */
  folder: Address<"/"> | null;
};

type Result = {
  /** The paths of the files in the folder. */
  files: readonly (string | null)[] | null;
  /** The paths of the folders in it. */
  folders: readonly (string | null)[] | null;
};

export default class Folder {
  static meta = {
    name: "Folder",
    description: "The files and folders in a folder, always up to date",
    tags: ["directory", "files", "list", "read", "path", "pictures", "images", "sounds", "browse", "watch", "data"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 14.2V4.2h4.8l1.8 2H16v8z"/>
    </svg>`,
    accent: "#9bd3a6",
  };
  folder: Address<"/"> = "";
  kind: "All" | "Images" | "Films" | "Sounds" | "Models" | "Texts" = "All";

  async execute(given: readonly Row[]): Promise<Result[]> {
    const { kind } = this;
    return given.map(({ folder: path }) => {
      signal();
      if (!path) return { files: null, folders: null };
      const folder = `${path.replace(/\/$/, "")}/` as const, names = read(folder);
      if (!names) return { files: null, folders: null };
      const files: string[] = [], folders: string[] = [], root = fileName(path);
      for (const name of names) {
        if (/^(?:thumbs\.db|desktop\.ini)$/i.test(name)) continue;
        const child = name.replace(/\/$/, ""), directory = name.endsWith("/");
        const own = fileAddress(join(root, child), directory);
        if (directory) folders.push(own);
        else if (passes(name, kind)) files.push(own);
      }
      return { files, folders };
    });
  }

  display() {
    const view = all<Folder>(), { files, folders } = view.outputs[view.index] ?? {};
    const waiting = busy(), split = 5 * pitch;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!files || !folders) return void p.show(null, 0, 0, width, height);
      p.path([[9, split], [width - 9, split]], { stroke: "faint" });
      const list = (names: NonNullable<typeof files>, top: number, bottom: number, folder: boolean) => {
        const rows = (bottom - top) / pitch - 1, y = (top + bottom) / 2, color = folder ? "quiet" : "cable";
        names.slice(0, rows).forEach((path, i) => {
          const name = path && nameOf(path);
          p.show(folder ? name + "/" : name, 12, top + 10 + i * pitch, width - 98, pitch,
            { align: "start", size: 13, color, opacity: i === rows - 1 && names.length > rows ? 0.55 : 1 });
        });
        p.path(folder ? `M222 ${y + 6}v-12h6l2 3h8v9Z` : `M224 ${y + 7}v-14h7l5 5v9ZM231 ${y - 7}v5h5`, { stroke: color, width: 1.3 });
        p.show(names.length, 240, y - 12, 52, 24, { align: "end", color: waiting ? "hand" : color, size: 17 });
      };
      list(files, 0, split, false);
      list(folders, split, height, true);
    });
    return plate(panel.ports({ output: "files", at: split / 2 / height }).ports({ output: "folders", at: (height + split) / 2 / height }),
      field("folder"), field("kind", { label: "" }));
  }
}
