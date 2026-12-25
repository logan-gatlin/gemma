import { array, boolean, gp, input, instruments, literal, number, optional, role, string, struct, ui, union } from "@gemma/core";
import { solidScreen } from "./copies-screen.js";
import { reachOf } from "./copies.js";
import { angles, home, lookAround } from "./orbit.js";
import { height, portrait, width } from "./portrait.js";
import { pose, posed, rigShape } from "./rig.js";
import { objectShape } from "./shapes.js";

const { max, min, round } = Math;
const rows = 4, pitch = 24, rim = 12, glass = 8 + rows * pitch, lane = 14, bar = [152, 84];
const thing = struct({ ...objectShape.fields, rig: optional(rigShape) }, "object");

const now = () => performance.now() / 1000;

function animationsOf(objects) {
  const found = new Map();
  for (const object of objects) for (const { name, seconds } of object?.rig?.animations ?? []) found.set(name, max(seconds, found.get(name) ?? 0));
  return found;
}

function played(objects, name, at, loop) {
  const poses = new Map();
  return objects.map(object => {
    if (!object) return null;
    const { rig, ...rest } = object;
    const index = rig ? rig.animations.findIndex(animation => animation.name === name) : -1;
    if (index < 0) return rest;
    if (!poses.has(rig.tracks)) poses.set(rig.tracks, pose(rig, index, instruments.around(at, rig.animations[index].seconds, loop)));
    return { ...rest, ...posed({ ...rest, rig }, poses.get(rig.tracks)) };
  });
}

const nameOf = (objects, animation) => animation || animationsOf(objects).keys().next().value;
const boxOf = (objects, name) => objects.filter(Boolean).map(thing => thing.rig?.animations.find(animation => animation.name === name)?.box ?? reachOf([thing]))
  .filter(Boolean).reduce((all, box) => all ? all.map(([low, high], axis) => [min(low, box[axis][0]), max(high, box[axis][1])]) : box, null);

export default {
  name: "Animation",
  description: "Play an animation of a 3D file, characters with bones included",
  tags: ["3d", "clip", "play", "movement", "motion", "character", "bones", "skeleton", "rig", "armature", "skin", "action", "keyframes", "shape keys",
    "morph", "walk", "loop", "glb", "gltf", "model", "fbx", "mixamo"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round">
    <circle cx="10.4" cy="3.4" r="1.7"/><path d="M9.6 6.6 7.4 10.4l3 2 .4 3.6M7.6 10.8 5 13.4 2.6 13M9.4 6.8 6 7 4.4 9M9.8 7l2 2.4 2.8-.2"/>
  </svg>`,
  inputs: {
    objects: [array(union(thing, literal(null))), "The objects of a 3D file, from Model."],
    animation: input(string(), "", "The name of the animation to play."),
    time: [role("optional", number()), "The moment to play, in seconds, instead of running by itself."],
    loop: input(boolean(), true, "Whether it starts again after the end."),
  },
  config: { view: home, top: 0 },
  view: ["view", "top"],
  validate: { view: angles, top: value => Number.isInteger(value) && value >= 0 },
  outputs: ({ shapes }) => ({
    objects: [shapes.objects, "The objects as they stand at this moment."],
    duration: [number(), "How long it lasts, in seconds."],
  }),
  pixels: [],
  execute({ inputs: { objects, animation, time, loop }, connected }) {
    const at = connected.includes("time") ? time : now();
    if (!objects || [animation, at, loop].includes(null)) return null;
    const name = nameOf(objects, animation);
    return { objects: played(objects, name, at, loop), duration: animationsOf(objects).get(name) ?? null };
  },
  preview: ({ inputs: { objects: given, animation }, outputs: { objects }, config: { view } }) =>
    objects && portrait(objects.filter(Boolean), view, { box: boxOf(given, nameOf(given, animation)) }),
  actions: {
    look: lookAround,
    scroll: ({ start, dy, data: most }) => ({ top: max(0, min(most, round(start.top + dy * (most + rows) / glass))) }),
  },
  display(context) {
    const { config, ports, preview, error } = context, { mint, low, ivory, amber } = instruments;
    const objects = ports.objects.value, found = [...objects ? animationsOf(objects) : []], wanted = instruments.sample(context, "animation"), wired = ports.animation.connected;
    const loop = instruments.sample(context, "loop"), time = ports.time.connected ? ports.time.value : now(), longest = max(...found.map(([, seconds]) => seconds));
    const chosen = wanted || (wanted === null ? undefined : found[0]?.[0]), missing = found.length > 0 && wanted && !found.some(([name]) => name === wanted);
    const all = missing ? [[wanted], ...found] : found, most = max(0, all.length - rows), top = min(config.top, most), seen = all.slice(top, top + rows), right = width - (most ? lane + 8 : 4);
    const paper = instruments.face(width, glass, p => {
      p.well(0, 0, width, glass);
      if (!all.length) p.note(objects ? "No animations" : "—");
      seen.forEach(([name, seconds], i) => {
        const y = 4 + i * pitch, on = name === chosen, [x, wide] = bar, long = longest > 0 ? max(2, wide * seconds / longest) : 2;
        if (on) p.draw.rect(4, y, right - 4, pitch, { radius: 4, fill: "#ffb45c26" });
        if (seconds === undefined) return p.text(rim, y + 16, `There is no “${name}”`, amber, 13, "start", right - rim - 8);
        p.text(rim, y + 16, name, on ? ivory : low, 13, "start", x - rim - 8);
        p.draw.rect(x, y + 9, long, 6, { radius: 2, fill: "#2c4a48" });
        const share = on && time !== null && seconds > 0 ? max(0, min(1, instruments.around(time, seconds, loop) / seconds)) : 0;
        if (share) p.draw.rect(x, y + 9, long * share, 6, { radius: 2, fill: loop ? amber : mint });
        p.text(right - 8, y + 16, seconds.toFixed(2) + " s", on ? mint : low, 11, "end");
      });
      if (most) p.rail(width - lane - 2, 6, 8, glass - 12, rows / all.length, top / most);
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
    if (!wired) seen.forEach(([name], i) => face.child(gp.div().absolute().left(4).top(4 + i * pitch).size(right - 4, pitch).rounded(4)
      .hover({ bg: "#ffffff10" }).onPress(ui.set("animation", name))));
    if (most) face.child(gp.div().absolute().left(width - lane - 6).top(0).size(lane + 6, glass).cursor("ns-resize").onDrag(ui.action("scroll", most), { follows: true }));
    return [ui.column([
      instruments.mount(solidScreen(preview, { error }), { objects: height / 2 }, { objects: height / 2 }),
      instruments.mount(ui.fixed(width, glass, face), { animation: glass / 2 - 23, time: glass / 2 + 23 }, { duration: glass / 2 }),
      ui.select("loop", { labels: ["Once", "Loop"], width }),
    ])];
  },
};
