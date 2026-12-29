import { dense, choice, input, node, number, output, setting, typeOf, type Pull } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { clamp, filled, memo } from "@gemma/core/internal.ts";
import { fitBoard, outline, plot, squareSize, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { path, type Path } from "./knots.ts";
import { measure, trim } from "./measure.ts";
import { bracket, carriage, chevron, inside, neat, notch, practice, rider, stand, type Rail } from "./rail.ts";

const { abs, min, max } = Math;
const sheet = { width: 264, height: 154 }, accent = "#b18cff";
type Key = "start" | "end";
type Shares = Readonly<Record<Key, number>>;
const orders = ["In turn", "Together"] as const;
const cut = (path: Path, { start, end }: Shares, contours: string) => trim(path, { start, end, together: contours === "Together" });

function railOf(path: Path, contours: string) {
  const line = contours === "Together" && path.contours.length > 1
    ? path.contours.map(contour => measure({ contours: [contour] })).reduce((a, b) => b.length > a.length ? b : a) : measure(path);
  return line.length > 0 && Number.isFinite(line.length) ? line as Rail : null;
}

export default node({
  name: "Trim Path",
  description: "Keep the part of a path between two places",
  tags: ["draw", "trim", "write", "cut", "reveal", "line", "start", "end", "section", "arc", "dash", "animate", "stroke", "draw on", "write on"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
    <path d="M1.2 11.5L3.4 10.4M14.6 7.6L16.8 6.5" stroke="#b18cff" stroke-opacity=".5"/>
    <path d="M6 9C7 6.6 8.2 7 9 9S11 11.4 12 9" stroke="#b18cff" stroke-width="2"/>
    <path d="M5.8 3.6H3.6v10.8h2.2M12.2 3.6h2.2v10.8h-2.2" stroke="#ffd27a" stroke-linejoin="round"/>
  </svg>`,
  settings: { contours: setting(choice(...orders), "In turn"), square: setting(squareSize, null) },
  inputs: {
    path: input(path(), null, "The path to cut."),
    start: input(number({ span: [0, 1], unit: "%" }), 0, "Where the kept part begins, from 0 to 1 along the path."),
    end: input(number({ span: [0, 1], unit: "%" }), 1, "Where the kept part ends, from 0 to 1 along the path."),
  },
  outputs: { path: output(path(), "The part that is kept.") },
  execute(given) {
    return filled(given, "path", "start", "end") ? { path: cut(dense(given.path), given, given.contours) } : null;
  },
  display({ path: input, contours, square, start, end }, last) {
    const path = typeOf("path") ? dense(input) : practice, size = fitBoard(sheet, path && boxOf(path), square), at = view(size);
    const values = { start, end }, kept = path === practice && filled(values) ? cut(path, values, contours) : dense(last.path ?? null);
    const line = path && railOf(path, contours);
    const face = plot({ ...size, lines(p) {
      outline(p, path, at, sheet, accent, { trace: true });
      outline(p, kept, at, sheet, accent);
    } }, p => {
      if (!path) return void p.show(null, 0, 0, sheet.width, sheet.height);
      if (path === practice) p.rect(0, 0, sheet.width, sheet.height, { fill: "#f7f3e4", opacity: 0.45 });
      if (!line || !filled(values)) return;
      const { start, end } = values, low = start <= end ? "start" : "end", high = low === "start" ? "end" : "start";
      const roomy = abs(end - start) * line.length * at.scale > 44;
      const placeOf = (n: number) => line.ring ? n : clamp(n);
      const center = placeOf((start + end) / 2), { place, along } = stand(line, center, 0, at);
      if (roomy && inside(place, sheet) && !typeOf("start") && !typeOf("end")) {
        const move = rider(line, center, at.scale, center), shift = memo((pull: Pull) => {
          const delta = pull.dx || pull.dy ? move(pull) : 0;
          return line.ring ? delta : clamp(delta, min(0, -values[low]), max(0, 1 - values[high]));
        });
        carriage(p, place, along, low);
        for (const n of [-3, 3]) chevron(p, place, along, n, low);
        p.circle(...place, 12, { id: "middle", onDrag: { start: pull => start + shift(pull), end: pull => end + shift(pull) }, cursor: "grab" });
      }
      const grip = (key: Key, other: Key, side: number) => {
        const fraction = placeOf(values[key]), { place, along: [ux, uy] } = stand(line, fraction, side, at);
        if (!inside(place, sheet)) return;
        const out = roomy ? 0 : 9 * side, move = rider(line, fraction, at.scale), wall = values[other], free = typeOf(other);
        bracket(p, place, [side * ux, side * uy], key);
        notch(p, place, [ux, uy], key);
        const onDrag = { [key]: (pull: Pull) => {
          if (!pull.dx && !pull.dy) return values[key];
          const value = move(pull), lap = line.ring ? 1 : Infinity;
          if (free) return value;
          return key === low ? clamp(value, neat(wall - lap), wall) : clamp(value, wall, neat(wall + lap));
        } };
        p.circle(place[0] - out * ux, place[1] - out * uy, 12, { id: key, onDrag, cursor: "grab" });
      };
      grip(low, high, 1);
      grip(high, low, -1);
    });
    const share = line?.ring ? {} : { min: 0, max: 1 };
    return plate(
      face.ports({ input: "path", output: "path" }),
      field("start", share), field("end", share), field("contours"),
    );
  },
});
