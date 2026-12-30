import { internal } from "@gemma/core/internal.ts";
import { all, dense, type Several, type Text, type Vector2, type Range } from "@gemma/core";
import { field, plate, roundUp, type Pen } from "@gemma/ui";
import { plot, view } from "@gemma/graphics/board.ts";
import { isColumn, type Data } from "@gemma/graphics/pass.ts";
import { bindings, controls, feed, withParameters } from "@gemma/graphics/program.ts";
import { diagnose, running, moved, rows as parametersOf, sourceOptions, program, pushed, pushing, reachOf, type Pushing } from "./pushes.ts";
import type { Force as Push } from "./shapes.ts";

interface Pushed { readonly ways: readonly Vector2[]; readonly tracks: readonly (readonly Vector2[])[] }
const initial = `name Gravity;
input amount: vec3f = 0, -980, 0, "How strongly and which way they are pulled.";

fn push(p: Particle) -> vec3f {
  return amount;
}`;
const paper = { width: 264, height: 150 }, pitch = 26, columns = 10, rows = 6, ink = "#2b6a5e", warm = "#c05a2a";
const spots = Array.from({ length: columns * rows }, (_, i): Vector2 => [15 + pitch * (i % columns), 10 + pitch * Math.floor(i / columns)]);
const crowd = 24, steps = 10, turn = Math.PI * (3 - Math.sqrt(5));
const flock = Array.from({ length: crowd }, (_, i): Vector2 => {
  const far = 12 * Math.sqrt(i + 0.5);
  return [paper.width / 2 - 45 + far * Math.cos(turn * i), paper.height / 2 + far * Math.sin(turn * i)];
});
const groups = [[34, 38], [112, 30], [196, 46], [228, 112], [150, 108], [66, 106]].flatMap(([x, y], group) => [0, 1, 2, 3].map((k): Vector2 => {
  const angle = group + Math.PI / 2 * k;
  return [x + 7 * Math.cos(angle), y + 7 * Math.sin(angle)];
}));
const numbersOf = (data: Data) => isColumn(data) ? data.read() : data;

const begun = new WeakMap<Pushing, { readonly square: number; readonly places: readonly Data[]; readonly starts: readonly Vector2[] | null }>();

function begin(force: Pushing, square: number) {
  const { from } = view({ ...paper, square }), made = program(force.push), met = reachOf(made, dense(force.numbers)) !== null;
  const lay = (places: readonly Vector2[]) => Float32Array.from(places.flatMap(place => [...from(place), 0]));
  if (!met) return { square, places: [pushed(lay(spots), new Float32Array(5 * spots.length), [force], spots.length, 1)], starts: null };
  const flying = made.bare.includes("velocity"), seconds = (flying ? 0.2 : 0.25) / steps, speed = flying ? 8 * square : 0;
  const starts = flying ? flock : groups;
  let now: { readonly position: Data; readonly motion: Data } = {
    position: lay(starts), motion: Float32Array.from(starts.flatMap((_, i) => [speed * Math.cos(Math.sin(5 * i)), speed * Math.sin(Math.sin(5 * i)), 0, 0, 0])),
  };
  const places = [now.position];
  for (let i = 0; i < steps; i++) {
    now = moved({ ...now, motion: pushed(now.position, now.motion, [force], crowd, seconds) }, [], new Float32Array(0), crowd, seconds);
    places.push(now.position);
  }
  return { square, places, starts };
}

function arrows(force: Pushing, square: number): Pushed {
  const { at } = view({ ...paper, square }), old = begun.get(force), run = old?.square === square ? old : begin(force, square);
  begun.set(force, run);
  for (const data of run.places) if (isColumn(data)) data.order();
  const read = run.places.map(numbersOf);
  if (!run.starts) return { ways: spots.map((_, i): Vector2 => [read[0][5 * i], -read[0][5 * i + 1]]), tracks: [] };
  return { ways: [], tracks: run.starts.map((_, i) => read.map(now => at([now[3 * i], now[3 * i + 1]]))) };
}

function drawn(p: Pen, { ways, tracks }: Pushed) {
  const { hypot, min, max, sqrt } = Math, most = max(...ways.map(([u, v]) => hypot(u, v)), 1e-9);
  ways.forEach(([u, v], i) => {
    const [x, y] = spots[i], long = hypot(u, v), size = 9 * sqrt(long / most), h = min(4.5, size);
    if (size < 1) return p.rect(x - 1, y - 1, 2, 2, { fill: ink });
    const c = u / long, d = v / long, [a, b] = [x + c * size, y + d * size];
    p.path(`M${x - c * size} ${y - d * size}L${a} ${b}M${a - h * (c + 0.6 * d)} ${b - h * (d - 0.6 * c)}L${a} ${b}L${a - h * (c - 0.6 * d)} ${b - h * (d + 0.6 * c)}`, { stroke: ink, width: 1.5 });
  });
  for (const track of tracks) p.path(track, { stroke: ink + "70", width: 1.5 });
  for (const [start] of tracks) p.circle(...start, 2, { fill: ink + "70" });
  for (const track of tracks) p.circle(...track[steps], 4, { fill: warm });
}

type Row = {
  /** Values in the order of the input lines in the code. */
  parameters: Several<unknown>;
};
type Result = {
  /** The push, for Particles or Rigid Bodies. */
  force: Push | null;
};

export default class Force {
  static meta = {
    name: "Force",
    description: "Push particles with WGSL code: gravity, wind, a swirl. Its input lines become ports and controls",
    tags: ["curl", "particles", "pop", "gravity", "acceleration", "fall", "wind", "vortex", "attractor", "turbulence", "noise", "drag", "wgsl"],
    accent: "#8fd0ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 5.5C5 2.5 8 8 13 4.6M10.6 3.6l2.6.8-.9 2.5M4.6 13c3-3 6 2.5 11-.9M13.2 11.1l2.6.8-.9 2.5"/>
    </svg>`,
  };
  static [internal] = {
    compileWGSL: (text: string) => diagnose(text, pushing),
    rows: parametersOf,
  };
  source: Text<"wgsl"> = initial;
  square?: Range<0.000001>;

  execute(rows: readonly Row[]): Result[] {
    const { source } = this, made = running(source, pushing);
    return rows.map(({ parameters }, index) => {
      const fed = withParameters(made, parameters, index, values => feed(made, values));
      return { force: fed ? { push: source, ...bindings(fed) } : null };
    });
  }

  display() {
    const { source } = this, { outputs, index } = all<Force>(), force = outputs[index]?.force;
    const made = program(source), reach = force && reachOf(made, dense(force.numbers));
    const square = this.square ?? (reach && reach > 0 ? roundUp(reach / 3) : 100);
    const pushes = force && arrows(force, square);
    return plate(
      plot({ ...paper, square, zoomTo: next => { this.square = next; } }, p => {
        if (pushes) drawn(p, pushes);
        else p.show(null, 0, 0, paper.width, paper.height);
      }).ports({ output: "force" }),
      field("source", sourceOptions), ...controls(made.inputs, undefined, made.key),
    );
  }
}
