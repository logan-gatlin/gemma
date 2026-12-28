import { dense, choice, input, node, number, output, setting, typeOf, type Pull } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { clamp, filled } from "@gemma/core/internal.ts";
import { fitBoard, outline, plot, squareRule, view } from "./board.ts";
import { boxOf } from "./drawing.ts";
import { path, type Path } from "./knots.ts";
import { measure, trim } from "./measure.ts";
import { bracket, carriage, chevron, inside, neat, notch, practice, rider, stand, type Rail } from "./rail.ts";

const { abs } = Math;
const sheet = { width: 264, height: 154 }, accent = "#b18cff", keys = ["start", "end", "offset"] as const;
type Key = typeof keys[number];
type Shares = Readonly<Record<Key, number>>;
const orders = ["In turn", "Together"] as const;
const cut = (path: Path, { start, end, offset }: Shares, contours: string) => trim(path, { start, end, offset, together: contours === "Together" });

function railOf(path: Path, contours: string) {
  const line = contours === "Together" && path.contours.length > 1
    ? path.contours.map(contour => measure({ contours: [contour] })).reduce((a, b) => b.length > a.length ? b : a) : measure(path);
  return line.length > 0 && Number.isFinite(line.length) ? line as Rail : null;
}

function standing({ ring }: Rail, { start, end, offset }: Shares) {
  const held = (n: number) => ring ? n : clamp(n);
  return { start: held(start + offset), end: held(end + offset), offset: held((start + end) / 2 + offset) };
}

export default node({
  name: "Trim Path",
  description: "Keep the part of a path between two places",
  tags: ["draw", "trim", "write", "cut", "reveal", "line", "start", "end", "offset", "section", "arc", "dash", "animate", "stroke", "draw on", "write on"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linecap="round">
    <path d="M1.2 11.5L3.4 10.4M14.6 7.6L16.8 6.5" stroke="#b18cff" stroke-opacity=".5"/>
    <path d="M6 9C7 6.6 8.2 7 9 9S11 11.4 12 9" stroke="#b18cff" stroke-width="2"/>
    <path d="M5.8 3.6H3.6v10.8h2.2M12.2 3.6h2.2v10.8h-2.2" stroke="#ffd27a" stroke-linejoin="round"/>
  </svg>`,
  settings: { contours: setting(choice(...orders), "In turn"), square: setting(number(), null, "", { check: squareRule }) },
  inputs: {
    path: input(path(), null, "The path to cut."),
    start: input(number({ span: [0, 1], unit: "%" }), 0, "Where the kept part begins, from 0 to 1 along the path."),
    end: input(number({ span: [0, 1], unit: "%" }), 1, "Where the kept part ends, from 0 to 1 along the path."),
    offset: input(number({ unit: "%" }), 0, "How far the kept part slides along the path, where 1 is once around."),
  },
  outputs: { path: output(path(), "The part that is kept.") },
  execute(given) {
    return filled(given, "path", ...keys) ? { path: cut(dense(given.path), given, given.contours) } : null;
  },
  display({ path: input, contours, square, start, end, offset }, last) {
    const path = typeOf("path") ? dense(input) : practice, size = fitBoard(sheet, path && boxOf(path), square), at = view(size);
    const values = { start, end, offset }, kept = path === practice && filled(values) ? cut(path, values, contours) : dense(last.path ?? null);
    const line = path && railOf(path, contours);
    const face = plot({ ...size, lines(p) {
      outline(p, path, at, sheet, accent, { trace: true });
      outline(p, kept, at, sheet, accent);
    } }, p => {
      if (!path) return void p.show(null, 0, 0, sheet.width, sheet.height);
      if (path === practice) p.rect(0, 0, sheet.width, sheet.height, { fill: "#f7f3e4", opacity: 0.45 });
      if (!line || !filled(values)) return;
      const { start, end, offset } = values, places = standing(line, values), low = start <= end ? "start" : "end";
      const roomy = abs(end - start) * line.length * at.scale > 44;
      const grip = (key: Key, side: number) => {
        const { place, along: [ux, uy] } = stand(line, places[key], side, at), [x, y] = place;
        if (!inside(place, sheet)) return;
        const out = roomy ? 0 : 9 * side;
        if (side) bracket(p, place, [side * ux, side * uy], key);
        else {
          carriage(p, place, [ux, uy], key);
          for (const along of [-3, 3]) chevron(p, place, [ux, uy], along, key);
        }
        notch(p, place, [ux, uy], key);
        const move = rider(line, places[key], at.scale, key === "offset" ? (start + end) / 2 : offset);
        const other = key === "start" ? "end" : "start", wall = values[other], free = key === "offset" || typeOf(other);
        const onDrag = { [key]: (pull: Pull) => {
          if (!pull.dx && !pull.dy) return values[key];
          const value = move(pull), lap = line.ring ? 1 : Infinity;
          if (free) return value;
          return key === low ? clamp(value, neat(wall - lap), wall) : clamp(value, wall, neat(wall + lap));
        } };
        p.circle(x - out * ux, y - out * uy, 12, { id: key, onDrag, cursor: "grab" });
      };
      if (roomy) grip("offset", 0);
      grip(low, 1);
      grip(low === "start" ? "end" : "start", -1);
    });
    const share = line?.ring ? {} : { min: 0, max: 1 };
    return plate(
      face.ports({ input: "path", output: "path" }),
      field("start", share), field("end", share), field("offset"), field("contours"),
    );
  },
});
