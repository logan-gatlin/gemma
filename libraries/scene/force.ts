import { number, node, output, ui, type Tools, type Vector2, setting, string } from "@gemma/core";
import { dense } from "@gemma/core/internal.ts";
import { board, squareRule, view } from "@gemma/graphics/board.ts";
import { isColumn } from "@gemma/graphics/pass.ts";
import { arrived, feed, row } from "@gemma/graphics/program.ts";
import { judge, page, program, pushed, pushing, reachOf, type Pushing } from "./pushes.ts";
import { forceShape } from "./shapes.ts";

interface Pushed { readonly ways: readonly Vector2[]; readonly reach: number | null }
const initial = `name Gravity;
input amount: vec3f = 0, -980, 0, "How strongly and which way they are pulled.";

fn push(p: Particle) -> vec3f {
  return amount;
}`;
const paper = { width: 264, height: 150 }, pitch = 26, columns = 10, rows = 6, count = columns * rows, middle: Vector2 = [paper.width / 2, paper.height / 2], warm = "#c05a2a";
const spots = Array.from({ length: count }, (_, i): Vector2 => [15 + pitch * (i % columns), 10 + pitch * Math.floor(i / columns)]);

function arrows(force: Pushing, square: number): Pushed {
  const { from } = view({ ...paper, square }), reach = reachOf(program(force.push), dense(force.numbers)), all = reach === null ? spots : [...spots, middle];
  const position = Float32Array.from(all.flatMap(spot => [...from(spot), 0])), motions = new Float32Array(5 * all.length);
  if (reach !== null) motions[5 * count] = square;
  const made = pushed(position, motions, [force], count, 1, true), motion = isColumn(made) ? made.read() : made;
  return { ways: spots.map((_, i): Vector2 => [motion[5 * i], -motion[5 * i + 1]]), reach };
}

function drawn(p: Tools, { ways, reach }: Pushed, square: number) {
  const { hypot, min, max, sqrt } = Math, most = max(...ways.map(([u, v]) => hypot(u, v)), 1e-9), ink = "#2b6a5e";
  if (reach !== null) {
    const [x, y] = middle;
    p.draw.circle(x, y, min(1000, max(0, reach) * view({ ...paper, square }).scale), { stroke: warm + "80", strokeWidth: 1.2 });
    ["", "80", "50", "30", "18"].forEach((share, i) => p.draw.circle(x - 7 * i, y, 4 - 0.5 * i, { fill: warm + share }));
  }
  spots.forEach(([x, y], i) => {
    const [u, v] = ways[i], long = hypot(u, v), size = 11 * sqrt(long / most), h = min(4.5, size);
    if (reach !== null) p.draw.circle(x, y, 2.6, { fill: size < 1 ? ink + "50" : ink });
    if (size < 1) return reach === null && p.draw.rect(x - 1, y - 1, 2, 2, { fill: ink });
    const c = u / long, d = v / long, back = reach === null ? size : 0, on = reach === null ? size : 5 + size, [a, b] = [x + c * on, y + d * on];
    p.path(`M${x - c * back} ${y - d * back}L${a} ${b}M${a - h * (c + 0.6 * d)} ${b - h * (d - 0.6 * c)}L${a} ${b}L${a - h * (c - 0.6 * d)} ${b - h * (d + 0.6 * c)}`, ink, 1.5);
  });
}

export default node({
  name: ({ source }) => program(source).title ?? "Force",
  description: "Push particles with WGSL code: gravity, wind, a swirl. Its input lines become ports and controls",
  tags: ["curl", "particles", "pop", "gravity", "acceleration", "fall", "wind", "vortex", "attractor", "turbulence", "noise", "drag", "wgsl"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5.5C5 2.5 8 8 13 4.6M10.6 3.6l2.6.8-.9 2.5M4.6 13c3-3 6 2.5 11-.9M13.2 11.1l2.6.8-.9 2.5"/>
  </svg>`,
  settings: {
    source: setting(string({ language: "wgsl" }), initial, "", { check: async (text: string) => judge(text, pushing) }),
    square: setting(number(), 100, "", { check: squareRule }),
  },
  inputs: ({ source }) => program(source).ports,
  outputs: { force: output(forceShape, "The push, for Particles or Rigid Bodies.") },
  execute(given) {
    const { source } = given, made = program(source);
    if (made.fault !== null) throw made.fault;
    const fed = feed(made, arrived(made, given));
    if (!fed) return null;
    return { force: {
      push: source, numbers: fed.numbers,
      images: fed.images.map(picture => picture ? { picture } : {}), lists: fed.lists.map(numbers => ({ numbers: Array.from(numbers) })),
    }, pushes: ({ square }, { force }) => force && arrows(force, square) };
  },
  display(context, { pushes }) {
    const { config: { source, square }, error } = context;
    return [
      ui.ports(board({ ...paper, square, note: pushes && !error ? null : "—" }, p => pushes && drawn(p, pushes, square)), { output: "force" }),
      page(),
      ...program(source).inputs.map(field => ui.ports(row(context, field), { input: field.name })),
    ];
  },
});
