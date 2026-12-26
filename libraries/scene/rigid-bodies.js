import { array, boolean, clamp, input, instruments, literal, memo, number, output, plural, points, ui, union, variadic } from "@gemma/core";
import { asleep, gathered, onCard, placed, places, tally, unmoved, wide } from "./bodies.js";
import { posesAt, recalled, runOf, worked, write } from "./bodies-run.js";
import { advance, drop, open, stood, unborn } from "./bodies-steps.js";
import { copied, reachOf } from "./copies.js";
import { lifted, solidScreen } from "./copies-screen.js";
import { angles, home, lookAround } from "./orbit.js";
import { forceRows } from "./panels.js";
import { calmed, height, portrait } from "./portrait.js";
import { previewBox } from "./primitives.js";
import { forceShape, objectShape, sizesOf, thingsOf, thingsShape } from "./shapes.js";
import { around } from "./surface.js";

const { max, min, round } = Math, span = 254, deepest = 8, restless = 60, earth = [0, -980, 0], weightless = [0, 0, 0];

const isWired = (ports, connected) => ports.some(name => connected.includes(name)), filled = rows => rows?.some(Boolean) ? rows : null;

const boxOf = things => {
  const box = reachOf(things.filter(Boolean));
  return box?.[0][0] < Infinity ? box : null;
};
const boxesOf = memo(({ things }) => unmoved(things).map(thing => boxOf([thing])).filter(Boolean));
function framed(things, standing, floor, last, seconds) {
  const own = boxOf(things);
  if (!own) return last;
  const size = max(...own.map(([low, high]) => high - low)), room = own.map(([low, high], k) => [low - size * (k === 1 ? deepest : 1), high + size]);
  const near = standing.filter(box => box.every(([low, high], k) => low >= room[k][0] && high <= room[k][1]));
  const box = around([own, ...near]), [low, high] = box[1];
  return calmed(box.map(([low, high]) => [low - size / 8, high + size / 8]).with(1, [min(low, max(floor, room[1][0])), high]), last, seconds);
}

const fallen = [[[-70, 50, 10], [0, 20, 0]], [[62, 50, -30], [0, -35, 0]], [[-8, 150, -8], [0, 48, 0]], [[104, 212, 26], [24, 10, -38]], [[-96, 290, -20], [-30, 40, 62]]];
const sample = level => copied(previewBox(), fallen.map(([[x, y, z], rotation]) => ({ position: [x, y + level, z], rotation })), "Origin").copies;

export default {
  name: "Rigid Bodies",
  description: "Let objects fall, bump into each other, tumble and come to rest",
  tags: ["physics", "rigid body", "collision", "collide", "gravity", "fall", "drop", "bounce", "bullet", "simulation", "dynamics", "pile", "stack", "tumble", "3d", "solver"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round">
    <path d="M1.5 16.2h15"/><path d="M2.6 10.4h5.8v5.8H2.6Z" fill="currentColor"/><path d="m9.5 5.6 4.9-2.5 2.5 4.9-4.9 2.5Z"/><path d="M4.2 2.4v3.4M7 1.6v2.6"/>
  </svg>`,
  remembers: true,
  everyTick: true,
  config: { view: home },
  view: ["view"],
  ahead: "progress",
  when: { duration: ({ connected }) => connected.includes("progress") },
  validate: { view: angles },
  inputs: {
    object: variadic(thingsShape, null, "A mesh, dots, lines or a list of objects that fall and bump."),
    obstacle: variadic(thingsShape, null, "A mesh, dots, lines or a list of objects they bump into, which don't move by themselves.", { role: "optional" }),
    force: variadic(array(union(forceShape, literal(null))), null, "What pushes them, from Force; with nothing connected, they fall as on earth.", { role: "optional", min: 1 }),
    floor: input(number(), -200, "How high the invisible floor lies."),
    bounce: input(number(), 0.3, "How high they jump back after a hit, from 0 to 1."),
    friction: input(number(), 0.5, "How much they grip when they slide, from 0 to 1."),
    reset: input(boolean(), null, "Puts the objects back to where they started while this is on.", { role: "optional" }),
    progress: input(number(), null, "How far the fall has come, from 0 to 1, forward and backward, instead of running by itself.", { role: "optional" }),
    duration: input(number(), 5, "How many seconds of falling Progress runs through."),
  },
  outputs: {
    objects: output(array(union(objectShape, literal(null))), "The objects where they are now."),
    places: output(points(places, "place"), "Where each object is now; an empty object keeps an empty place."),
  },
  execute({ inputs, names, connected, previous, changed, saveState, simulationHz, report, rest, recorded, record }) {
    const { object, obstacle, force, floor, bounce, friction, reset, progress, duration } = inputs, state = previous?.state ?? unborn;
    if (!isWired(names.object, connected)) {
      const standing = thingsOf(obstacle), late = onCard(standing);
      saveState(unborn);
      open();
      if (!late) rest();
      if (!late && floor !== null && standing.some(Boolean)) report({ obstacles: tally(obstacle, gathered(standing)), frame: framed(unmoved(standing), [], floor) });
      return null;
    }
    const named = names.object;
    saveState({ ...state, named });
    if (!object.some(Boolean) || [floor, bounce, friction].includes(null) || obstacle.some((things, i) => !things && connected.includes(names.obstacle[i]))) return null;
    const [given, solid] = ["object", "obstacle"].map(name => onCard(thingsOf(inputs[name])) ? filled(previous?.inputs[name]) : inputs[name]);
    if (!given || !solid) return { objects: unmoved(thingsOf(object)), places: null };
    const list = gathered(thingsOf(given)), walls = gathered(thingsOf(solid)), seconds = 1 / simulationHz;
    const rows = { names: given === object ? named : state.named, sizes: sizesOf(given) };
    const settings = {
      gravity: isWired(names.force, connected) ? weightless : earth, forces: force.flat().filter(Boolean), floor, bounce: max(0, bounce), friction: max(0, friction), seconds,
    };
    if (recorded && !list.count) return null;
    const about = { count: list.count, objects: tally(given, list), obstacles: tally(solid, walls), moving: 0, driven: 0 };
    if (connected.includes("progress")) {
      drop(state.world);
      if (progress === null || duration === null) return null;
      const steps = max(1, round(duration * simulationHz)), ahead = recorded ? { run: recalled(recorded), share: 1 } : worked(list, walls, rows, settings, steps, state.falls);
      const { run, fresh, share, falls = [] } = ahead, turns = fresh ? (state.turns ?? 0) + 1 : 0, old = runOf(state.shown), at = reset ? 0 : clamp(progress) * steps;
      if (turns > restless) throw "Something at the inputs keeps moving. Progress needs objects, obstacles and forces that hold still.";
      if (recorded && run.count !== list.count) throw `The recorded fall has ${plural(run.count, "object")}, but ${list.count.toLocaleString("en")} came in.`;
      const late = share < 1 && at > run.step - 1 && old?.list.count === list.count, shown = late ? state.shown : falls[0] ?? null;
      const moved = placed(list, posesAt(late ? old : run, list.count, at), Float64Array.from({ length: list.count }, (_, i) => i));
      const frame = framed(moved.objects, boxesOf(walls), floor, state.frame, seconds);
      if (!recorded) record(() => write(run));
      if (share === 1 && !Object.keys(inputs).some(changed)) rest();
      saveState({ ...unborn, named, frame, turns, falls, shown });
      report({ ...about, frame, share });
      return moved;
    }
    if (reset) drop(state.world);
    const next = reset ? stood(list, state.serial) : advance(state, list, walls, rows, settings), moved = placed(list, next.body, next.id);
    const frame = framed(moved.objects, boxesOf(walls), floor, state.frame, seconds);
    let still = 0;
    for (let at = asleep; at < next.body.length; at += wide) still += next.body[at];
    const rests = still === list.count && !Object.keys(inputs).some(changed);
    if (rests) drop(next.state.world);
    if (rests || reset) rest();
    saveState({ ...next.state, rows, named, ...rests && { world: null }, frame });
    report({ ...about, frame, moving: list.count - still, driven: next.driven });
    return moved;
  },
  preview({ inputs: { obstacle, floor }, outputs: { objects }, config: { view }, names, connected, report }) {
    if (!isWired([...names.object, ...names.obstacle], connected)) return floor === null ? null : portrait([sample(floor)], view);
    return report && portrait([...objects ?? [], ...unmoved(thingsOf(obstacle))].filter(Boolean), view, { box: report.frame });
  },
  actions: { look: lookAround, lift: lifted },
  display(context) {
    const { ports: { object, obstacle, force, floor, progress }, preview, report, error, keep } = context;
    const told = (input, text) => ui.ports(ui.readout(text || null, { width: span }), { input });
    const many = (count, words) => count > 0 && count.toLocaleString("en") + words;
    const rows = (ports, counts, thing) => ports.map(({ name, value }, i) => told(name, value && counts?.[i] >= 0 && plural(counts[i], thing)));
    const screen = solidScreen(preview, { veiled: ![...object, ...obstacle].some(({ connected }) => connected), error, keep, floor: { level: instruments.sample(context, "floor"), locked: floor.connected } });
    return [ui.row([
      ui.column([
        ...rows(object, report?.objects, "object"),
        instruments.addInput("object"),
        ...rows(obstacle, report?.obstacles, "obstacle"),
        instruments.addInput("obstacle"),
        forceRows(force, "Gravity"),
        ui.number("floor", { step: 1 }),
        ui.number("bounce", { min: 0, max: 1, span: [0, 1], format: "percentage" }),
        ui.number("friction", { min: 0, max: 1, span: [0, 1], format: "percentage" }),
        ui.readout({ input: "reset" }),
        ui.readout({ input: "progress" }, { format: "percentage" }),
        ui.number("duration", { format: "duration", min: 0.1 }),
      ]),
      ui.column([
        instruments.mount(screen, {}, { objects: height / 2 - 40, places: height / 2 + 40 }),
        ui.readout(report?.share < 1 ? `${Math.floor(100 * report.share)} % worked out` : report?.count ? many(report.driven, " held by the input") || many(report.moving, " moving") || (progress.connected ? plural(report.count, "object") : "At rest") : null),
      ], { gap: "tight" }),
    ], { gap: "section", align: "start" })];
  },
};
