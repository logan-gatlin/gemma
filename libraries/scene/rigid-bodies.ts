import { Button } from "@gemma/motion/transport.ts";
import { all, type Bounds, type Percent, type Seconds, type Several, type Span, type Vector2, type Vector3 } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { clamp, internal, simulated, memo, plural, record, rowKeys, recorded as worldOf } from "@gemma/core/internal.ts";
import { asleep, gathered, onCard, placed, tally, unmoved, wide, type Gathered, type Placed } from "./bodies.ts";
import { posesAt, recalled, runOf, worked, write, type Fall, type Fallen } from "./bodies-run.ts";
import { advance, drop, open, stood, unborn, type State } from "./bodies-steps.ts";
import { copied, reachOf } from "./copies.ts";
import { preview } from "./copies-screen.ts";
import { home } from "./orbit.ts";
import { forceRows, resetRow } from "./panels.ts";
import { calmed, portrait, width } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import { foreseePushed } from "./pushes.ts";
import { sizesOf, thingsOf, type Force, type Thing, type Things, type Wired } from "./shapes.ts";
import { around } from "./surface.ts";
import type { Objects } from "./things.ts";

interface Report { readonly obstacles: readonly number[]; readonly frame: Bounds | null; readonly count?: number; readonly objects?: readonly number[]; readonly moving?: number; readonly driven?: number; readonly share?: number }
interface World {
  readonly run?: Fallen;
  readonly inputs: Row;
  readonly state: State;
  readonly still: boolean;
  readonly told: Report | null;
  readonly result: Result;
}
const { max, min, round } = Math, deepest = 8, restless = 60, pace = 60, earth: Vector3 = [0, -980, 0], weightless: Vector3 = [0, 0, 0];

const filled = (rows?: Wired) => rows?.some(row => !!row) ? rows : null;

const boxOf = (things: Objects) => {
  const box = reachOf(things.filter(thing => thing !== null));
  return box && box[0][0] < Infinity ? box : null;
};
const boxesOf = memo(({ things }: Gathered) => unmoved(things).map(thing => boxOf([thing])).filter(box => box !== null));
function framed(things: Objects, standing: readonly Bounds[], floor: number, last: Bounds | null = null, seconds = 0) {
  const own = boxOf(things);
  if (!own) return last;
  const size = max(...own.map(([low, high]) => high - low)), room = own.map(([low, high], k) => [low - size * (k === 1 ? deepest : 1), high + size]);
  const near = standing.filter(box => box.every(([low, high], k) => low >= room[k][0] && high <= room[k][1]));
  const box = around([own, ...near]) ?? own, [low, high] = box[1];
  const wide = ([low, high]: Bounds[0]): Bounds[0] => [low - size / 8, high + size / 8];
  return calmed([wide(box[0]), [min(low, max(floor, room[1][0])), high], wide(box[2])], last, seconds);
}

const fallen: readonly (readonly [Vector3, Vector3])[] = [[[-70, 50, 10], [0, 20, 0]], [[62, 50, -30], [0, -35, 0]], [[-8, 150, -8], [0, 48, 0]], [[104, 212, 26], [24, 10, -38]], [[-96, 290, -20], [-30, 40, 62]]];
const sample = (level: number) => copied(previewBox(), fallen.map(([[x, y, z], rotation]) => ({ position: [x, y + level, z] as const, rotation })), "Origin").copies;
const isFree = (rows: Wired) => rows.every(things => things === undefined);
function pictured({ object, obstacle, floor, view }: { readonly object: Wired; readonly obstacle: Wired; readonly floor: number | null; readonly view: Vector2 }, { objects, told }: { readonly objects?: Objects | null; readonly told?: Report | null }) {
  if (isFree(object) && isFree(obstacle)) return floor === null ? null : portrait([sample(floor)], view);
  return told && portrait([...objects ?? [], ...unmoved(thingsOf(obstacle))].filter(thing => thing !== null), view, { box: told.frame });
}
const nothing = { run: undefined, objects: null, places: null, told: null, still: false }, ports = ["object", "obstacle", "force", "floor", "bounce", "friction", "reset", "progress", "duration"] as const;

type Row = {
  /** A mesh, dots, lines or a list of objects that fall and bump. */
  object: Several<Things | null | undefined>;
  /** A mesh, dots, lines or a list of objects they bump into, which don't move by themselves. */
  obstacle: Several<Things | null | undefined>;
  /** What pushes them, from Force; with nothing connected, they fall as on earth. */
  force: Several<readonly (Force | null)[] | null | undefined>;
  /** How high the invisible floor lies. @label Floor height */
  floor: number | null;
  /** How high they jump back after a hit, from 0 to 1. */
  bounce: Percent<0> & Span<0, 1> | null;
  /** How much they grip when they slide, from 0 to 1. */
  friction: Percent<0> & Span<0, 1> | null;
  /** Puts the objects back to where they started while this is on. */
  reset?: boolean | null;
  /** How far the fall has come, from 0 to 1, forward and backward, instead of running by itself. */
  progress?: number | null;
  /** How many seconds of falling Progress runs through. */
  duration: Seconds | null;
};

type Result = {
  /** The objects where they are now. */
  objects: readonly (Thing | null)[] | null;
  /** Where each object is now; an empty object keeps an empty place. */
  places: Placed | null;
};

export default class RigidBodies {
  static meta = {
    name: "Rigid Bodies",
    description: "Let objects fall, bump into each other, tumble and come to rest",
    tags: ["physics", "rigid body", "collision", "collide", "gravity", "fall", "falling", "drop", "bounce", "bullet", "simulation", "dynamics", "pile", "stack", "tumble", "3d", "solver"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
      <path d="M1.5 16.2h15"/><path d="M2.6 10.4h5.8v5.8H2.6Z" fill="currentColor"/><path d="m9.5 5.6 4.9-2.5 2.5 4.9-4.9 2.5Z"/><path d="M4.2 2.4v3.4M7 1.6v2.6"/>
    </svg>`,
  };
  static [internal] = { ahead: "progress" };
  view = home;
  floor = -200;
  bounce: Percent<0> & Span<0, 1> = 0.3;
  friction: Percent<0> & Span<0, 1> = 0.5;
  reset = false;
  private button = new Button();
  duration: Seconds = 5;

  private worlds: World[] = [];

  execute(given: readonly Row[]): Result[] {
    const held = this.button.read() || this.button.down;
    for (let i = given.length; i < this.worlds.length; i++) drop(this.worlds[i]?.state.world ?? null);
    this.worlds.length = given.length;
    const results = given.map((row, i) => {
      const inputs = held ? { ...row, reset: true } : row, old = this.worlds[i];
      const same = !!old && ports.every(key => {
        const previous = old.inputs[key], next = inputs[key];
        if (next === previous) return true;
        if (key !== "object" && key !== "obstacle" && key !== "force") return false;
        const a = inputs[key], b = old.inputs[key];
        return a.length === b.length && a.every((value, i) => value === b[i]);
      });
      if (same && old.still) return old.result;
      const { state, still, told, objects, places, run } = this.simulate(i, inputs, old?.state ?? unborn, old?.inputs, same);
      const result = { objects, places };
      this.worlds[i] = { inputs, state, still, told, result, run };
      return result;
    });
    if (this.worlds.some(world => world.run)) record(() => write(this.worlds));
    return results;
  }

  private simulate(index: number, given: Row, state: State, previous: Row | undefined, same: boolean) {
    const { object, obstacle: obstacles, force: pushes, floor, bounce, friction, reset, progress, duration } = given;
    const seconds = simulated(), named = rowKeys("object");
    if (isFree(object)) {
      const standing = thingsOf(obstacles), late = onCard(standing), told = !late && floor !== null && standing.some(thing => !!thing);
      drop(state.world);
      open();
      return { ...nothing, state: unborn, still: !late, told: told ? { obstacles: tally(obstacles, gathered(standing)), frame: framed(unmoved(standing), [], floor) } : null };
    }
    const forces = pushes.flat().filter(push => !!push), held = { ...nothing, state: { ...state, named } };
    foreseePushed(forces);
    if (!object.some(things => !!things) || floor === null || bounce === null || friction === null || obstacles.includes(null)) return held;
    const [own, solid] = (["object", "obstacle"] as const).map(name => onCard(thingsOf(given[name])) ? filled(previous?.[name]) : given[name]);
    if (!own || !solid) return { ...held, objects: unmoved(thingsOf(object)) };
    const list = gathered(thingsOf(own)), walls = gathered(thingsOf(solid));
    const rows = { names: own === object ? named : state.named ?? named, sizes: sizesOf(own) };
    const settings = {
      gravity: pushes.some(push => push !== undefined) ? weightless : earth, forces, floor, bounce, friction, seconds,
    };
    const recorded = worldOf();
    if (recorded && !list.count) return held;
    const about = { count: list.count, objects: tally(own, list), obstacles: tally(solid, walls), moving: 0, driven: 0 };
    if (progress !== undefined) {
      drop(state.world);
      if (progress === null || duration === null) return held;
      const steps = max(1, round(duration * pace)), ahead: { readonly run: Fallen; readonly fresh?: boolean; readonly share: number; readonly falls?: readonly Fall[] } = recorded instanceof Uint8Array ? { run: recalled(recorded, index), share: 1 }
        : worked(list, walls, rows, { ...settings, seconds: 1 / pace }, steps, state.falls);
      const { run, fresh, share, falls = [] } = ahead, turns = fresh ? (state.turns ?? 0) + 1 : 0, old = runOf(state.shown), at = reset ? 0 : clamp(progress) * steps;
      if (turns > restless) throw "Something at the inputs keeps moving. Progress needs objects, obstacles and forces that hold still.";
      if (recorded && run.count !== list.count) throw `The recorded fall has ${plural(run.count ?? 0, "object")}, but ${list.count.toLocaleString("en")} came in.`;
      const late = share < 1 && at > run.step - 1 && old?.list.count === list.count ? old : null, shown = late ? state.shown : falls[0] ?? null;
      const moved = placed(list, posesAt(late ?? run, list.count, at), Float64Array.from({ length: list.count }, (_, i) => i));
      const frame = framed(moved.objects, boxesOf(walls), floor, state.frame, seconds);
      return { ...nothing, ...moved, run: recorded ? undefined : run, state: { ...unborn, named, frame, turns, falls, shown }, still: share === 1 && same, told: { ...about, frame, share } };
    }
    if (reset) drop(state.world);
    const next = reset ? stood(list, state.serial) : advance(state, list, walls, rows, settings), moved = placed(list, next.body, next.id);
    const frame = framed(moved.objects, boxesOf(walls), floor, state.frame, seconds);
    let calm = 0;
    for (let at = asleep; at < next.body.length; at += wide) calm += next.body[at];
    const rests = calm === list.count && same;
    if (rests) drop(next.state.world);
    return {
      ...nothing, ...moved, state: { ...next.state, rows, named, ...rests && { world: null }, frame }, still: rests || !!reset,
      told: { ...about, frame, moving: list.count - calm, driven: next.driven },
    };
  }

  display({ object, obstacle, force, floor, reset, progress }: Row) {
    const { outputs, index } = all<RigidBodies>(), told = this.worlds[index]?.told;
    const picture = outputs[index] && pictured({ object, obstacle, floor, view: this.view }, { objects: outputs[index].objects, told });
    const rows = (group: Wired, counts: readonly number[] | undefined, noun: string) => group.map((value, i) =>
      readout(value && counts && counts[i] >= 0 ? plural(counts[i], noun) : null, { color: "cable" }).ports({ input: noun + i }));
    const veiled = isFree(object) && isFree(obstacle), ahead = progress !== undefined;
    const { count, driven, moving, share } = told ?? {};
    const status = share !== undefined && share < 1 ? Math.floor(100 * share) + " % worked out" : !count ? null
      : driven ? driven.toLocaleString("en") + " held by the input" : moving ? moving.toLocaleString("en") + " moving" : ahead ? plural(count, "object") : "At rest";
    const gravity = force.every(item => item === undefined);
    const card = plate(
      preview(this, picture, veiled, { floor }).ports({ input: "object", output: "objects", at: 0.2 })
        .ports({ input: "obstacle", output: "places", at: 0.5 }).ports({ input: "force", at: 0.8 }),
      readout([gravity && "Gravity", status].filter(Boolean).join(" · ") || null, { color: "cable" }),
      ...rows(object, told?.objects, "object"), ...rows(obstacle, told?.obstacles, "obstacle"), ...forceRows(force),
      field("floor", { step: 1 }), field("bounce", { max: 1 }), field("friction", { max: 1 }),
      resetRow(width, this.button, reset), readout(progress, { unit: "%" }).ports({ input: "progress" }),
      ahead && field("duration", { min: 0.1 }),
    );
    return ahead ? card : card.hide("duration");
  }
}
