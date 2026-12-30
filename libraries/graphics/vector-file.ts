import { all, warn, gp, read, signal, type Vector2, type Address, type Range, type Step } from "@gemma/core";
import { filePicker, number, vectorFile } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { blank, plot } from "./board.ts";
import { boxOf, data, drawings, gathered, lightness, mapped, markup, repaint, type Layer, type Paint, type Drawing } from "./drawing.ts";
import { type Matrix, type Path } from "./knots.ts";
import { type Piece } from "./pieces.ts";

interface Part {
  readonly name: string;
  readonly layers: readonly { readonly path: Path; readonly fill: Paint; readonly transform?: Matrix; readonly join?: number }[];
}
interface Document { readonly parts: readonly Part[]; readonly skipped: readonly string[] }

function unpack({ parts, skipped }: Document) {
  if (skipped.length) warn("Left out " + skipped.join(", ") + ".");
  const layers = parts.map(({ layers }) => drawings.from(layers.map(({ path, fill, transform }) =>
    ({ path, fill: transform ? repaint(fill, transform) : fill }))));
  const boxes = layers.map(drawing => boxOf(drawing));
  const textPieces = layers.map((drawing, order): Piece => {
    const [left, bottom, right] = boxes[order], position: Vector2 = [(left + right) / 2, bottom];
    const text = parts[order].name || "Part " + (order + 1);
    return {
      id: text + "#" + order, text, order, index: order / Math.max(1, parts.length - 1), position,
      characters: [order, order], words: [order, order], lines: [0, 0],
      drawing: mapped(drawing, [1, 0, 0, 1, -position[0], -position[1]]),
    };
  });
  const source = parts.flatMap(part => part.layers), placed = layers.flatMap(part => part.layers), joined: Layer[] = [];
  for (let i = 0; i < source.length;) {
    const count = source[i].join ?? 1;
    const layer = placed[i];
    joined.push(count === 1 ? layer : { ...layer, path: { contours: source.slice(i, i + count).flatMap(layer => layer.path.contours) } });
    i += count;
  }
  const drawing = drawings.from(joined);
  const path = { contours: drawing.layers.flatMap(layer => gathered(layer.path).contours) };
  const [left, bottom, right, top] = boxOf(drawing), { width, height } = sheet;
  const center: Vector2 = [(left + right) / 2, (bottom + top) / 2];
  const scale = Math.min((width - 30) / (right - left), (height - 30) / (top - bottom), 1e6);
  const image = `<svg viewBox="0 0 ${width} ${height}">${markup(drawing, { ...sheet, center, scale })}</svg>`;
  const at: Matrix = [scale, 0, 0, -scale, width / 2 - scale * center[0], height / 2 + scale * center[1]];
  const simple = parts.length <= 256 && image.length <= 65536;
  const targets = textPieces.map(({ text }, i) => ({
    text, box: boxes[i],
    way: simple ? mapped(layers[i], at).layers.map(({ path }) => data(gathered(path))).join("") : "",
  }));
  const preview = { image, scale, center, targets, simple, tone: lightness(drawing) > 0.68 ? 1 : 0 };
  return { drawing, path, textPieces, preview: { ...preview, skipped } };
}

type Preview = ReturnType<typeof unpack>["preview"];
const previews = new WeakMap<VectorFile, (Preview | undefined)[]>();
const sheet = { width: 328, height: 206 };

type Row = {
  /** The SVG file to open. */
  file: Address<".svg"> | null;
};

type Result = {
  /** The whole drawing with its colors. */
  drawing: Drawing | null;
  /** The outlines of the filled shapes and strokes. */
  path: Path | null;
  /** Each group or shape in order, with its SVG id as text. @label Parts */
  textPieces: readonly (Piece | null)[] | null;
};

export default class VectorFile {
  static meta = {
    name: "Vector File",
    accent: "#a5d86e",
    description: "Read an SVG drawing and separate its named parts",
    tags: ["svg", "import", "logo", "lettering", "illustration", "outlines", "path", "groups", "typography", "file"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M3 2h8l4 4v10H3ZM11 2v4h4M5 13Q8 6 13 10"/><path d="M4 12h2v2H4ZM12 9h2v2h-2Z" fill="currentColor"/>
    </svg>`,
  };
  file: Address<".svg"> = "";
  selected: Range<-1> & Step<1> = -1;

  async execute(given: readonly Row[]): Promise<Result[]> {
    const results = [], views: (Preview | undefined)[] = [];
    const running = signal();
    for (const { file } of given) {
      const bytes = file?.trim() && read(file);
      if (!bytes) {
        views.push(undefined);
        results.push({ drawing: null, path: null, textPieces: null });
        continue;
      }
      const { preview, ...result } = unpack(await vectorFile(bytes, running) as Document);
      views.push(preview);
      results.push(result);
    }
    if (!running.aborted) previews.set(this, views);
    return results;
  }

  display() {
    const { selected } = this, { outputs, index } = all<VectorFile>();
    const preview = outputs[index]?.drawing ? previews.get(this)?.[index] : undefined;
    const parts = preview?.targets ?? [], chosen = parts[selected];
    const face = plot({ ...sheet, sheet: (p, size) => blank(p, size, preview?.tone), picture: preview && gp.svg(preview.image, sheet) }, p => {
      if (!preview || !parts.length) return void p.show(null, 0, 0, sheet.width, sheet.height);
      if (preview.simple) {
        parts.forEach(({ way }, i) => {
          if (way) p.path(way, { fill: "#ffffff00", ...i === selected && { stroke: "#00bca5", width: 2 }, cursor: "pointer", onPress: () => { this.selected = i === selected ? -1 : i; } });
        });
        return;
      }
      const view = gp.view(sheet, preview.scale, preview.center);
      if (chosen) {
        const [left, bottom, right, top] = chosen.box, [x, y] = view.at([left, top]);
        p.rect(x, y, Math.max(1, (right - left) * view.scale), Math.max(1, (top - bottom) * view.scale), { stroke: "#00bca5", width: 2 });
      }
      p.rect(0, 0, sheet.width, sheet.height, { cursor: "pointer", onDrag: ({ x, y }) => {
        const [u, v] = view.from([x, y]);
        this.selected = parts.findLastIndex(({ box: [l, b, r, t] }) => l <= u && u <= r && b <= v && v <= t);
      } });
    });
    const strip = canvas(sheet.width, 34, p => {
      p.rect(0, 0, sheet.width, 34, "glass");
      if (chosen) p.show(chosen.text, 10, 0, sheet.width - 124, 34, { color: "bright", align: "start", size: 14 });
      if (preview && !preview.simple) {
        p.show(chosen ? selected + 1 : 0, sheet.width - 112, 2, 60, 30, { id: "part", type: number({ min: 0, max: parts.length, step: 1 }), onPress: ({ value }) => { this.selected = value - 1; } });
        p.show("/ " + parts.length, sheet.width - 50, 0, 48, 34, { size: 13, color: "cable" });
        return;
      }
      p.show(chosen ? `${selected + 1} / ${parts.length}` : parts.length + (parts.length === 1 ? " part" : " parts"), 10, 0, sheet.width - 20, 34, { align: "end", size: 13, color: "cable" });
    });
    const skipped = preview?.skipped ?? [];
    return plate(
      face.ports({ output: "drawing" }).ports({ output: "path" }),
      strip.ports({ output: "textPieces" }),
      skipped.length > 0 && canvas(sheet.width, skipped.length * 20, p => {
        skipped.forEach((part, i) => p.show("Left out " + part, 4, i * 20, sheet.width - 8, 20, { color: "fault", align: "start", size: 13 }));
      }),
      field("file", filePicker({ hint: "Choose an SVG", endings: ["svg"] })),
    );
  }
}
