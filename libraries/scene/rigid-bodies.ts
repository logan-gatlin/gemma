import { array, boolean, input, instruments, node, number, output, points, ui, type Bounds, type Port, type Table, type Vector3, optional, typeOf, delta, type Vector2 } from "@gemma/core";
import { clamp, memo, plural, record, recorded as worldOf } from "@gemma/core/internal.ts";
import { asleep, gathered, onCard, placed, places, tally, unmoved, wide, type Gathered } from "./bodies.ts";
import { posesAt, recalled, runOf, worked, write, type Fall, type Fallen } from "./bodies-run.ts";
import { advance, drop, open, stood, unborn, type State } from "./bodies-steps.ts";
import { copied, reachOf } from "./copies.ts";
import { lifted, solidScreen } from "./copies-screen.ts";
import { lookAround, viewSetting } from "./orbit.ts";
import { forceRows } from "./panels.ts";
import { calmed, height, portrait } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import { foreseePushed } from "./pushes.ts";
import { forceShape, objectShape, sizesOf, thingsOf, thingsShape, type Wired } from "./shapes.ts";
import { around } from "./surface.ts";
import type { Objects } from "./things.ts";

type Group = Table<Wired[number]>;
interface Report { readonly obstacles: readonly number[]; readonly frame: Bounds | null; readonly count?: number; readonly objects?: readonly number[]; readonly moving?: number; readonly driven?: number; readonly share?: number }
const { max, min, round } = Math, span = 254, deepest = 8, restless = 60, pace = 60, slowest = 0.05, earth: Vector3 = [0, -980, 0], weightless: Vector3 = [0, 0, 0];

const filled = (rows: Group = {}) => Object.values(rows).some(row => !!row) ? rows : null;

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
function pictured({ object, obstacle, floor, view }: { readonly object: Group; readonly obstacle: Group; readonly floor: number | null; readonly view: Vector2 }, { objects, told }: { readonly objects?: Objects | null; readonly told?: Report | null }) {
  const around = Object.values(obstacle);
  if (isFree(Object.values(object)) && isFree(around)) return floor === null ? null : portrait([sample(floor)], view);
  return told && portrait([...objects ?? [], ...unmoved(thingsOf(around))].filter(thing => thing !== null), view, { box: told.frame });
}
const nothing = { objects: null, places: null, told: null, still: false, picture: pictured }, ports = ["object", "obstacle", "force", "floor", "bounce", "friction", "reset", "progress", "duration"] as const;

export default node({
  name: "Rigid Bodies",
  description: "Let objects fall, bump into each other, tumble and come to rest",
  tags: ["physics", "rigid body", "collision", "collide", "gravity", "fall", "falling", "drop", "bounce", "bullet", "simulation", "dynamics", "pile", "stack", "tumble", "3d", "solver"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
    <path d="M1.5 16.2h15"/><path d="M2.6 10.4h5.8v5.8H2.6Z" fill="currentColor"/><path d="m9.5 5.6 4.9-2.5 2.5 4.9-4.9 2.5Z"/><path d="M4.2 2.4v3.4M7 1.6v2.6"/>
  </svg>`,
  types: {} as { data: { lift: { unit: number } } },
  settings: { view: viewSetting },
  ahead: "progress",
  inputs: () => ({
    object: () => input(optional(thingsShape), null, "A mesh, dots, lines or a list of objects that fall and bump."),
    obstacle: () => input(optional(thingsShape), null, "A mesh, dots, lines or a list of objects they bump into, which don't move by themselves."),
    force: () => input(optional(array(forceShape)), null, "What pushes them, from Force; with nothing connected, they fall as on earth."),
    floor: input(number(), -200, "How high the invisible floor lies."),
    bounce: input(number({ min: 0, span: [0, 1], unit: "%" }), 0.3, "How high they jump back after a hit, from 0 to 1."),
    friction: input(number({ min: 0, span: [0, 1], unit: "%" }), 0.5, "How much they grip when they slide, from 0 to 1."),
    reset: input(optional(boolean()), null, "Puts the objects back to where they started while this is on."),
    progress: input(optional(number()), null, "How far the fall has come, from 0 to 1, forward and backward, instead of running by itself."),
    ...typeOf("progress") !== undefined && { duration: input(number({ unit: "s" }), 5, "How many seconds of falling Progress runs through.") },
  }),
  outputs: {
    objects: output(array(objectShape), "The objects where they are now."),
    places: output(points(places, "place"), "Where each object is now; an empty object keeps an empty place."),
  },
  execute(given, last) {
    const { object, obstacle, force, floor, bounce, friction, reset, progress, duration = 0 } = given, state: State = last.state ?? unborn, same = ports.every(port => given[port] === last[port]);
    if (same && last.still) return;
    const seconds = min(slowest, delta()), objects = Object.values(object), obstacles = Object.values(obstacle), pushes = Object.values(force), named = Object.keys(object);
    if (isFree(objects)) {
      const standing = thingsOf(obstacles), late = onCard(standing), told = !late && floor !== null && standing.some(thing => !!thing);
      open();
      return { ...nothing, state: unborn, still: !late, told: told ? { obstacles: tally(obstacles, gathered(standing)), frame: framed(unmoved(standing), [], floor) } : null };
    }
    const forces = pushes.flat().filter(push => !!push), held = { ...nothing, state: { ...state, named } };
    foreseePushed(forces);
    if (!objects.some(things => !!things) || floor === null || bounce === null || friction === null || obstacles.includes(null)) return held;
    const [own, solid] = (["object", "obstacle"] as const).map(name => onCard(thingsOf(Object.values(given[name]))) ? filled(last[name]) : given[name]);
    if (!own || !solid) return { ...held, objects: unmoved(thingsOf(objects)) };
    const moving = Object.values(own), standing = Object.values(solid), list = gathered(thingsOf(moving)), walls = gathered(thingsOf(standing));
    const rows = { names: own === object ? named : state.named ?? named, sizes: sizesOf(moving) };
    const settings = {
      gravity: pushes.some(push => push !== undefined) ? weightless : earth, forces, floor, bounce, friction, seconds,
    };
    const recorded = worldOf();
    if (recorded && !list.count) return held;
    const about = { count: list.count, objects: tally(moving, list), obstacles: tally(standing, walls), moving: 0, driven: 0 };
    if (progress !== undefined) {
      drop(state.world);
      if (progress === null || duration === null) return held;
      const steps = max(1, round(duration * pace)), ahead: { readonly run: Fallen; readonly fresh?: boolean; readonly share: number; readonly falls?: readonly Fall[] } = recorded instanceof Uint8Array ? { run: recalled(recorded), share: 1 }
        : worked(list, walls, rows, { ...settings, seconds: 1 / pace }, steps, state.falls);
      const { run, fresh, share, falls = [] } = ahead, turns = fresh ? (state.turns ?? 0) + 1 : 0, old = runOf(state.shown), at = reset ? 0 : clamp(progress) * steps;
      if (turns > restless) throw "Something at the inputs keeps moving. Progress needs objects, obstacles and forces that hold still.";
      if (recorded && run.count !== list.count) throw `The recorded fall has ${plural(run.count ?? 0, "object")}, but ${list.count.toLocaleString("en")} came in.`;
      const late = share < 1 && at > run.step - 1 && old?.list.count === list.count ? old : null, shown = late ? state.shown : falls[0] ?? null;
      const moved = placed(list, posesAt(late ?? run, list.count, at), Float64Array.from({ length: list.count }, (_, i) => i));
      const frame = framed(moved.objects, boxesOf(walls), floor, state.frame, seconds);
      if (!recorded) record(() => write(run));
      return { ...nothing, ...moved, state: { ...unborn, named, frame, turns, falls, shown }, still: share === 1 && same, told: { ...about, frame, share } };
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
  },
  actions: { look: event => lookAround(event), lift: event => lifted(event) },
  display(context, { picture, told: report }: { readonly picture?: ReturnType<typeof pictured>; readonly told?: Report | null }) {
    const { ports: { object, obstacle, force, floor, progress }, error, keep } = context;
    const told = (input: string, text?: string | false | null) => ui.ports(ui.readout(text || null, { width: span }), { input });
    const many = (count = 0, words: string) => count > 0 && count.toLocaleString("en") + words;
    const rows = (ports: readonly Port[], counts: readonly number[] | undefined, thing: string) => ports.map(({ name, value }, i) => told(name, !!value && !!counts && counts[i] >= 0 && plural(counts[i], thing)));
    const level = instruments.sample(context, "floor"), screen = solidScreen(picture ?? null, { veiled: ![...object, ...obstacle].some(({ connected }) => connected), error, keep, floor: level === null ? undefined : { level, locked: floor.connected } });
    return [ui.row([
      ui.column([
        ...rows(object, report?.objects, "object"),
        instruments.addInput("object"),
        ...rows(obstacle, report?.obstacles, "obstacle"),
        instruments.addInput("obstacle"),
        forceRows(force, "Gravity"),
        ui.number("floor", { step: 1 }),
        ui.number("bounce", { max: 1 }),
        ui.number("friction", { max: 1 }),
        ui.readout({ input: "reset" }),
        ui.readout({ input: "progress" }, { format: "percentage" }),
        ui.number("duration", { min: 0.1 }),
      ]),
      ui.column([
        instruments.mount(screen, {}, { objects: height / 2 - 40, places: height / 2 + 40 }),
        ui.readout(report?.share !== undefined && report.share < 1 ? `${Math.floor(100 * report.share)} % worked out` : report?.count ? many(report.driven, " held by the input") || many(report.moving, " moving") || (progress.connected ? plural(report.count, "object") : "At rest") : null),
      ], { gap: "tight" }),
    ], { gap: "section", align: "start" })];
  },
});
