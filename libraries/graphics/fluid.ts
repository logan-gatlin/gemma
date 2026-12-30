import { all, gp, type Glance, type Percent, type Picture, type Seconds, type Size, type Span, type Vector2, type Vector4 } from "@gemma/core";
import { clamp, plugged, simulated } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { advanced, foreseeCurrents, gathered, gridFor, motionOf, opened } from "./currents.ts";
import { levels, sampled } from "./monitor.ts";
import { isPicture } from "./pass.ts";
import { pixels, type Dimensions } from "./size.ts";

interface State {
  readonly whole: Size; readonly flow: Picture | null; readonly push: Picture | null; readonly drawn: Picture | null; readonly walls: Picture | null; readonly open: Picture | null;
  readonly still: boolean; readonly age: number; readonly span: number; readonly quiet: number; readonly rest: number;
}
interface Memory { readonly motionMap?: Picture | null; readonly stir?: Vector2 | null; readonly state?: State }

const { floor, hypot, max, min, round } = Math;
const step = 1 / 60, longest = 4, patience = 0.2, near = 1e-6, calm = 9;
const width = 266, height = 154, gap = 14, life = 1, tail = 0.17, bends = 5, usual = 70;
const shades = [0.22, 0.4, 0.62, 0.9];

const sizeOf = ([width, height]: Vector2): Size => ({ width, height });
const fits = (a: Size, b: Size) => a.width === b.width && a.height === b.height;
const atRest = (whole: Size): State => ({ whole, flow: null, push: null, drawn: null, walls: null, open: null, still: false, age: 0, span: 0, quiet: 0, rest: 0 });
const isEmpty = (drawn: Picture | null) => !!drawn && Array.prototype.every.call(drawn.data, n => !n);

function streaks({ width, height, data }: Glance, [left, top, w, h]: Vector4, now: number) {
  const columns = max(1, floor(w / gap)), rows = max(1, floor(h / gap)), paths = shades.map(() => "");
  function speed(x: number, y: number): Vector2 {
    const column = min(width - 1, floor(x / w * width)), row = min(height - 1, floor(y / h * height)), at = 2 * (row * width + column);
    const across = 0.5 * (data[at] + (column + 1 < width ? data[at + 2] : 0)) * w / width, down = 0.5 * (data[at + 1] + (row + 1 < height ? data[at + 2 * width + 1] : 0)) * h / height;
    const much = (usual / max(near, hypot(across, down))) ** 0.4;
    return [much * across, much * down];
  }
  for (let i = 0; i < columns * rows; i++) {
    const [a, b, c] = [0.7549, 0.5698, 0.618].map(part => part * (i + 1) % 1), age = (now / life + c) % 1, line: Vector2[] = [];
    let x = (i % columns + 0.1 + 0.8 * a) * w / columns, y = (floor(i / columns) + 0.1 + 0.8 * b) * h / rows, rest = age * life, long = 0;
    for (;;) {
      if (rest <= tail + near) line.push([left + x, top + y]);
      if (rest <= near) break;
      const part = rest > tail ? min(0.06, rest - tail) : min(tail / bends, rest), [across, down] = speed(x, y);
      if (rest <= tail + near) long += part * hypot(across, down);
      x = clamp(x + part * across, 0, w - near);
      y = clamp(y + part * down, 0, h - near);
      rest -= part;
    }
    const [end] = line;
    if (line.length === 1 || long < 0.05) line.splice(0, line.length, end, [end[0] + 0.05, end[1]]);
    paths[floor((shades.length - 0.01) * min(1, long / 5) * min(1, 5 * age, 5 * (1 - age)))] += gp.trail(line);
  }
  return paths;
}

type Row = {
  /** What stirs the fluid: a motion map, from Find Motion or Motion Map. */
  push?: Picture | null;
  /** White where nothing flows. */
  walls?: Picture | null;
  /** The width and height of the fluid, in pixels, or a picture to take them from. */
  size: Dimensions | Picture | null;
  /** How much it curls, from 0 to 1. */
  swirl: Percent & Span<0, 1> | null;
  /** How long the flow takes to calm down, in seconds. */
  fade: Seconds<0> | null;
};

type Result = {
  /** How far and which way each pixel moved. */
  motionMap: Picture | null;
};

export default class Fluid {
  static meta = {
    name: "Fluid",
    description: "Let a push flow on in swirls, like ink in water",
    tags: ["liquid", "water", "ink", "smoke", "flow", "swirl", "simulation", "stir", "navier stokes", "vortex", "motion", "optical flow", "marbling", "fluid dynamics"],
    accent: "#7fd3ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 13.2c3.2 2.4 9 2.2 11.3-1 2.2-3.1.6-7.2-3-7.4-2.9-.1-4.6 2.6-3.3 4.7 1 1.5 3.1 1.2 3.5-.4"/><path d="M12.9 2.3c1.4.6 2.5 1.7 3.1 3.1M2 9c.1-2.6 1.5-4.9 3.7-6.2" stroke-opacity=".55"/>
    </svg>`,
  };
  stir: Vector2 | null = null;
  size: Dimensions = [1280, 720];
  swirl: Percent & Span<0, 1> = 0.3;
  fade: Seconds<0> = 2;
  private history: Memory[] = [];

  execute(given: readonly Row[]): Result[] {
    this.history = given.map((row, i) => ({ ...this.advance(row, this.history[i]), stir: this.stir }));
    return this.history.map(({ motionMap }) => ({ motionMap: motionMap ?? null }));
  }

  advance({ push = null, walls = null, size, swirl, fade }: Row, { motionMap, stir: from, state: known }: Memory = {}): Memory {
    const { stir } = this;
    foreseeCurrents(plugged("walls"));
    const whole = push ? sizeOf([push.width, push.height]) : plugged("push") ? known?.whole : size && sizeOf(pixels(size));
    if (!whole || swirl === null || fade === null) return {};
    const old = known && fits(known.whole, whole) ? known : atRest(whole), held = push === old.push, grid = gridFor(whole);
    const still = !push || held && (old.still || old.age > patience && isEmpty(old.drawn));
    if (still && !stir && (!old.flow || old.quiet >= calm * fade)) {
      const calmed = !old.flow && motionMap && fits(motionMap, whole);
      return { motionMap: calmed ? motionMap : motionOf(null, whole, grid, null, 0), state: { ...atRest(whole), push, still } };
    }
    const seconds = simulated(), since = old.age + seconds, age = held ? since : 0, span = held ? old.span : old.push && since <= patience ? since : seconds;
    const drawn = still ? null : held && old.drawn || push && gathered(push, grid), open = walls && (walls === old.walls && old.open || opened(walls, grid));
    const rest = stir && from && stir[0] === from[0] && stir[1] === from[1] ? old.rest + seconds : 0, during = rest ? seconds : seconds + min(old.rest, patience);
    const count = seconds > 0 ? clamp(round(seconds / step), 1, longest) : 0, rate = 1 / (age <= patience && span || seconds);
    let { flow } = old;
    for (let i = 0; i < count; i++) flow = advanced(flow, grid, open, { seconds: seconds / count, during, fade, swirl, push: drawn, rate, stir: stir && { from: from ?? stir, to: stir } });
    return {
      motionMap: motionOf(flow, whole, grid, walls, seconds),
      state: { whole, flow, push, drawn, walls, open, still, age, span, quiet: still && !stir ? old.quiet + seconds : 0, rest },
    };
  }

  display({ push, walls, size, swirl, fade }: Row) {
    const state = this.history[all<Fluid>().index]?.state, pushing = plugged("push");
    const whole = push ?? state?.whole ?? (!pushing && size ? sizeOf(pixels(size)) : { width, height }), seen = state?.flow && sampled(state.flow, Object.values(state).filter(isPicture).length);
    const { box } = gp.fit(whole, { width, height }, 5), [left, top, w, h] = box;
    const glass = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.rect(left, top, w, h, { stroke: "faint" });
      if (walls) p.show(levels(walls, walls, { channel: "Luminance" }), ...box, { opacity: 0.35 });
      if (swirl === null || fade === null) return;
      const paths = streaks(seen || { width: 1, height: 1, data: new Float32Array(2) }, box, seen ? performance.now() / 1000 : 0);
      paths.forEach((path, i) => { if (path) p.path(path, { stroke: "bright", width: seen ? 1.3 : 1.7, opacity: shades[i] }); });
    }).cursor("grab").onDrag(({ x, y, held }) => { this.stir = held ? [clamp((x - left) / w), clamp((y - top) / h)] : null; }, { follows: true });
    if (pushing) glass.hide("size");
    return plate(
      glass.ports({ input: "push", output: "motionMap", at: 0.3 }).ports({ input: "walls", at: 0.7 }),
      field("swirl"), field("fade"), !pushing && field("size"),
    );
  }
}
