import { number, node, output, type Vector2, setting } from "@gemma/core";
import { field, plate, type Pen } from "@gemma/ui";
import { dense } from "@gemma/core/internal.ts";
import { plot, squareRule, view } from "@gemma/graphics/board.ts";
import { isColumn } from "@gemma/graphics/pass.ts";
import { arrived, controls, feed } from "@gemma/graphics/program.ts";
import { judge, sourceType, program, pushed, pushing, reachOf, type Pushing } from "./pushes.ts";
import { forceShape } from "./shapes.ts";

interface Pushed { readonly ways: readonly Vector2[]; readonly reach: number | null }
const initial = `name Gravity;
input amount: vec3f = 0, -980, 0, "How strongly and which way they are pulled.";

fn push(p: Particle) -> vec3f {
  return amount;
}`;
const paper = { width: 264, height: 150 }, pitch = 26, columns = 10, rows = 6, count = columns * rows, others: readonly Vector2[] = [[67, 49], [197, 62], [119, 114]], warm = "#c05a2a";
const spots = Array.from({ length: count }, (_, i): Vector2 => [15 + pitch * (i % columns), 10 + pitch * Math.floor(i / columns)]);

function arrows(force: Pushing, square: number): Pushed {
  const { from } = view({ ...paper, square }), reach = reachOf(program(force.push), dense(force.numbers)), all = reach === null ? spots : [...spots, ...others];
  const position = Float32Array.from(all.flatMap(spot => [...from(spot), 0])), motions = new Float32Array(5 * all.length);
  if (reach !== null) others.forEach((_, i) => motions[5 * (count + i)] = square);
  const made = pushed(position, motions, [force], count, 1, true), motion = isColumn(made) ? made.read() : made;
  return { ways: spots.map((_, i): Vector2 => [motion[5 * i], -motion[5 * i + 1]]), reach };
}

function drawn(p: Pen, { ways, reach }: Pushed, square: number) {
  const { hypot, min, max, sqrt } = Math, most = max(...ways.map(([u, v]) => hypot(u, v)), 1e-9), ink = "#2b6a5e";
  if (reach !== null) {
    for (const [x, y] of others) {
      p.circle(x, y, min(1000, max(0, reach) * view({ ...paper, square }).scale), { stroke: warm + "80", width: 1.2 });
      ["", "80", "50", "30", "18"].forEach((share, i) => p.circle(x - 7 * i, y, 4 - 0.5 * i, { fill: warm + share }));
    }
  }
  spots.forEach(([x, y], i) => {
    const [u, v] = ways[i], long = hypot(u, v), size = 9 * sqrt(long / most), h = min(4.5, size);
    if (reach !== null) p.circle(x, y, 2.6, { fill: size < 1 ? ink + "50" : ink });
    if (size < 1) return reach === null && p.rect(x - 1, y - 1, 2, 2, { fill: ink });
    const c = u / long, d = v / long, back = reach === null ? size : 0, on = reach === null ? size : 5 + size, [a, b] = [x + c * on, y + d * on];
    p.path(`M${x - c * back} ${y - d * back}L${a} ${b}M${a - h * (c + 0.6 * d)} ${b - h * (d - 0.6 * c)}L${a} ${b}L${a - h * (c - 0.6 * d)} ${b - h * (d + 0.6 * c)}`, { stroke: ink, width: 1.5 });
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
    source: setting(sourceType, initial, "", { check: async (text: string) => judge(text, pushing) }),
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
  display({ source, square }, { pushes, error }) {
    return plate(
      plot({ ...paper, square }, p => {
        if (pushes && !error) drawn(p, pushes, square);
        else p.show(null, 0, 0, paper.width, paper.height);
      }).ports({ output: "force" }),
      field("source"), ...controls(program(source).inputs),
    );
  },
});
