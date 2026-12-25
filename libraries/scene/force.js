import { instruments, ui } from "@gemma/core";
import { board, squareRule, view } from "@gemma/graphics/board.js";
import { pack } from "@gemma/graphics/pass.js";
import { feed, row } from "@gemma/graphics/program.js";
import { judge, page, program, pushed, pushing, reachOf } from "./pushes.js";
import { forceShape } from "./shapes.js";

const initial = `input amount: vec3f = 0, -980, 0, "How strongly and which way they are pulled.";

fn push(p: Particle) -> vec3f {
  return amount;
}`;
const paper = { width: 264, height: 150 }, pitch = 26, columns = 10, rows = 6, count = columns * rows, middle = [paper.width / 2, paper.height / 2], warm = "#c05a2a";
const spots = Array.from({ length: count }, (_, i) => [15 + pitch * (i % columns), 10 + pitch * Math.floor(i / columns)]);

function arrows(force, square) {
  const { from } = view({ ...paper, square, pitch }), reach = reachOf(program(force.source), force.numbers), all = reach === null ? spots : [...spots, middle];
  const position = Float32Array.from(all.flatMap(spot => [...from(spot), 0])), motions = new Float32Array(5 * all.length);
  if (reach !== null) motions[5 * count] = square;
  const motion = pushed(position, motions, [force], count, 1, true).read();
  return { ways: spots.map((_, i) => [motion[5 * i], -motion[5 * i + 1]]), reach };
}

function drawn(p, { ways, reach }, square) {
  const { hypot, min, max, sqrt } = Math, most = max(...ways.map(([u, v]) => hypot(u, v)), 1e-9), ink = "#2b6a5e";
  if (reach !== null) {
    const [x, y] = middle;
    p.draw.circle(x, y, min(1000, max(0, reach) * pitch / square), { stroke: warm + "80", strokeWidth: 1.2 });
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

export default {
  name: "Force",
  description: "Push particles with WGSL code: gravity, wind, a swirl. Its input lines become ports and controls",
  tags: ["particles", "pop", "gravity", "wind", "vortex", "attractor", "turbulence", "noise", "curl", "drag", "wgsl"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5.5C5 2.5 8 8 13 4.6M10.6 3.6l2.6.8-.9 2.5M4.6 13c3-3 6 2.5 11-.9M13.2 11.1l2.6.8-.9 2.5"/>
  </svg>`,
  config: { source: initial, square: 100 },
  validate: { square: squareRule },
  inputs: ({ config }) => program(config.source).ports,
  outputs: { force: [forceShape, "The push, for Particles or Rigid Bodies."] },
  labels: ({ config }) => ({ title: program(config.source).title }),
  pixels: false,
  check: { source: text => judge(text, pushing) },
  execute({ config: { source, square }, inputs, report }) {
    const made = program(source);
    if (made.fault) throw made.fault;
    const given = feed(made, inputs);
    if (!given) return null;
    const force = {
      source, numbers: Array.from(pack(given.settings).numbers),
      images: given.images.map(picture => picture ? { picture } : {}), lists: given.lists.map(numbers => ({ numbers: Array.from(numbers) })),
    };
    report(() => arrows(force, square));
    return { force };
  },
  display(context) {
    const { config: { source, square }, report, error } = context, fault = p => instruments.complain(p, error, paper.width, paper.height);
    return [
      ui.ports(board({ ...paper, square, note: report || error ? null : "—" }, p => error ? fault(p) : drawn(p, report, square)), { output: "force" }),
      page(),
      ...program(source).inputs.map(field => ui.ports(row(context, field), { input: field.name })),
    ];
  },
};
