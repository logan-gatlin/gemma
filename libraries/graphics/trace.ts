import { all, type Pull, type Picture, type Percent } from "@gemma/core";
import { controlDrag, clamp, plugged } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, row } from "@gemma/ui";
import { gripLook } from "./board.ts";
import { data } from "./drawing.ts";
import { mapped, type Path } from "./knots.ts";
import { kindOf } from "./pass.ts";
import { bars, histogram } from "./tones.ts";
import { foreseen, traced, type State } from "./traced.ts";

const width = 266, height = 154, side = 84, seen = 4000, strip = { width: width - side - 7, height: 52 };
const room = { x: 13, y: 7, w: strip.width - 26, h: 24 }, rail = room.y + room.h + 7;

function coarse({ contours }: Path): Path {
  let left = seen;
  return { contours: contours.flatMap(contour => {
    if (left <= 0) return [];
    const step = Math.ceil(contour.knots.length / seen);
    left -= contour.knots.length;
    return step < 2 ? contour : { closed: true, knots: contour.knots.filter((_, i) => i % step === 0).map(([x, y]) => [x, y, 0, 0, 0, 0] as const) };
  }) };
}

type Row = {
  /** The picture to trace, by its opacity if parts of it are clear, otherwise by its brightness. */
  image: Picture | null;
  /** How bright or solid a place must be to lie inside, from 0 to 1. */
  threshold: Percent | null;
};

type Result = {
  /** The closed lines around the shapes and their holes, the largest first. */
  path: Path | null;
};

export default class Trace {
  static meta = {
    name: "Trace",
    description: "Turn the shapes in a picture or mask into lines",
    tags: ["vectorize", "vectorise", "image trace", "autotrace", "potrace", "contour", "outline", "silhouette", "edge", "picture to path", "bitmap to vector", "svg", "logo", "drawing", "mask", "draw", "scan", "threshold"],
    accent: "#b18cff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6 14.8v-2.2H3.8V8.4H6V6.2h2.2V4h4.2v2.2h2.2v6.4h-2.2v2.2Z" fill="#ffd27a" fill-opacity=".45"/>
      <path d="M9.6 2.4C14 1.6 16.8 5 16.2 9.4S11.6 16.6 7 16.2 1 11.4 2.6 8.4" stroke="#b18cff"/>
    </svg>`,
  };
  threshold: Percent = 0.5;

  private history: ({ state: State; path: Path | null } | undefined)[] = [];

  execute(given: readonly Row[]): Result[] {
    foreseen();
    this.history.length = given.length;
    return given.map(({ image, threshold }, i) => {
      const known = this.history[i];
      if (!image || threshold === null) this.history[i] = undefined;
      else {
        const next = traced(image, threshold, known?.state);
        if (next) this.history[i] = { state: next.state, path: next.path ?? known?.path ?? null };
      }
      return { path: this.history[i]?.path ?? null };
    });
  }

  display({ image, threshold }: Row) {
    const { path, state } = this.history[all().index] ?? {};
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      const frame = p.show(image && (state?.shown ?? image), 5, 5, width - 10, height - 10, { opacity: 0.4 });
      if (!image || !path?.contours.length) return;
      const [x, y] = frame.at([0, 0]), line = data(mapped(coarse(path), [frame.scale, 0, 0, -frame.scale, x, y]));
      p.rect(4, 4, width - 8, height - 8, {}, () => {
        p.path(line, { stroke: "#0b1013c0", width: 4 });
        p.path(line, { stroke: "cable", width: 1.7 });
      });
    }).ports({ input: "image", output: "path" });
    const counts = image && histogram(image, !kindOf(image).startsWith("rgba") ? "Level" : state?.solid === false ? "Alpha" : "All");
    const cut = canvas(strip.width, strip.height, p => {
      p.rect(0, 0, strip.width, strip.height, "glass");
      const share = threshold === null ? 0 : clamp(threshold), x = room.x + room.w * share, foot = room.y + room.h;
      counts?.forEach((level, i) => {
        if (level) p.rect(room.x + i * room.w / bars, foot - level * room.h, room.w / bars + 0.3, level * room.h, (i + 0.5) / bars < share ? "faint" : "cable");
      });
      p.rect(room.x, foot + 3, room.w, 7, ["#000000", "#ffffff", 90]);
      if (threshold === null) return;
      const limits = { min: 0, max: 1 };
      p.rect(0, 0, strip.width, strip.height, { cursor: "ew-resize", onDrag: ({ from, dx }: Pull) => ({ threshold: moved(0, from.x - room.x + dx, 1 / room.w, limits) }) });
      p.path(`M${x} ${room.y - 3}V${rail}`, { stroke: plugged("threshold") ? "cable" : "hand", width: 1.6 });
      p.circle(x, rail, 8, gripLook(14, { color: "hand", cursor: "ew-resize", onDrag: controlDrag("threshold", ({ dx }: Pull) => ({ threshold: dx ? moved(share, dx, 1 / room.w, limits) : threshold })) }));
    });
    return plate(face, row(field("threshold").size(side, strip.height).fontSize(17), cut));
  }
}
