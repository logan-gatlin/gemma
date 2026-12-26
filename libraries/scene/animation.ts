import { array, boolean, gp, input, instruments, literal, node, number, optional, output, string, struct, ui, union, type Bounds, type Kind, type Mesh, setting, typeOf } from "@gemma/core";
import { clamp, momentOf, wrapped } from "@gemma/core/internal.ts";
import { solidScreen } from "./copies-screen.ts";
import { reachOf } from "./copies.ts";
import { lookAround, viewSetting } from "./orbit.ts";
import { height, portrait, width } from "./portrait.ts";
import { pose, posed, rigShape, type Pose, type Rig } from "./rig.ts";
import { objectShape, type Thing } from "./shapes.ts";
import { around } from "./surface.ts";

type Actor = Thing & { readonly rig?: Rig };
type Actors = readonly (Actor | null)[];
const { max, min, round } = Math;
const rows = 4, pitch = 24, rim = 12, glass = 8 + rows * pitch, lane = 14, bar = [152, 84];
const thing = struct({ ...objectShape.fields, rig: optional(rigShape) }, "object") as Kind<Actor>;

function animationsOf(objects: Actors) {
  const found = new Map<string, number>();
  for (const object of objects) for (const { name, seconds } of object?.rig?.animations ?? []) found.set(name, max(seconds, found.get(name) ?? 0));
  return found;
}

function played(objects: Actors, name: string | undefined, at: number, loop: boolean) {
  const poses = new Map<Mesh, Pose>();
  return objects.map(object => {
    if (!object) return null;
    const { rig, ...rest } = object;
    const index = rig ? rig.animations.findIndex(animation => animation.name === name) : -1;
    if (!rig || index < 0) return rest;
    let own = poses.get(rig.tracks);
    if (!own) poses.set(rig.tracks, own = pose(rig, index, wrapped(at, rig.animations[index].seconds, loop) ?? 0));
    return { ...rest, ...posed({ geometry: rest.geometry as Mesh, rig }, own) };
  });
}

const nameOf = (objects: Actors, animation: string) => animation || animationsOf(objects).keys().next().value;
const boxOf = (objects: Actors, name: string | undefined) => around(objects.filter(thing => thing !== null).map(thing => thing.rig?.animations.find(animation => animation.name === name)?.box as Bounds | undefined ?? reachOf([thing])));

const things = array(union(thing, literal(null)));

export default node({
  name: "Animation",
  description: "Play an animation of a 3D file, characters with bones included",
  tags: ["3d", "clip", "play", "movement", "motion", "character", "bones", "skeleton", "rig", "armature", "skin", "action", "keyframes", "shape keys",
    "morph", "walk", "loop", "glb", "gltf", "model", "fbx", "mixamo"],
  accent: "#8fd0ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round">
    <circle cx="10.4" cy="3.4" r="1.7"/><path d="M9.6 6.6 7.4 10.4l3 2 .4 3.6M7.6 10.8 5 13.4 2.6 13M9.4 6.8 6 7 4.4 9M9.8 7l2 2.4 2.8-.2"/>
  </svg>`,
  settings: { view: viewSetting, top: setting(number({ min: 0, step: 1 }), 0) },
  inputs: {
    objects: input(things, null, "The objects of a 3D file, from Model."),
    animation: input(string(), "", "The name of the animation to play."),
    time: input(optional(number()), null, "The moment to play, in seconds, instead of running by itself."),
    loop: input(boolean({ names: ["Once", "Loop"] }), true, "Whether it starts again after the end."),
  },
  types: {} as { data: { scroll: number } },
  outputs: () => ({
    objects: output(typeOf<typeof things>("objects") ?? things, "The objects as they stand at this moment."),
    duration: output(number(), "How long it lasts, in seconds."),
  }),
  execute(context) {
    const { objects, animation, loop } = context.inputs;
    if (!objects || animation === null) return null;
    const name = nameOf(objects, animation), at = momentOf(context);
    return { objects: at === null || loop === null ? null : played(objects, name, at, loop), duration: name === undefined ? null : animationsOf(objects).get(name) ?? null };
  },
  preview: ({ inputs: { objects: given, animation }, outputs: { objects }, config: { view } }) =>
    objects && given && animation !== null ? portrait(objects.filter(thing => thing !== null), view, { box: boxOf(given, nameOf(given, animation)) }) : null,
  actions: {
    look: lookAround,
    scroll: ({ start, dy, data: most }) => ({ top: max(0, min(most, round(start.top + dy * (most + rows) / glass))) }),
  },
  display(context) {
    const { config, ports, preview, error } = context, { mint, low, ivory, amber } = instruments;
    const objects = ports.objects.value, found = [...objects ? animationsOf(objects) : []], wanted = instruments.sample(context, "animation"), wired = ports.animation.connected;
    const loop = instruments.sample(context, "loop"), time = objects ? momentOf(context) : null, longest = max(...found.map(([, seconds]) => seconds));
    const chosen = wanted || (wanted === null ? undefined : found[0]?.[0]), missing = found.length > 0 && wanted && !found.some(([name]) => name === wanted);
    const all: readonly (readonly [string, number?])[] = missing ? [[wanted], ...found] : found, most = max(0, all.length - rows), top = min(config.top, most), seen = all.slice(top, top + rows), right = width - (most ? lane + 8 : 4);
    const paper = instruments.face(width, glass, p => {
      p.well(0, 0, width, glass);
      if (!all.length) p.note(objects ? "No animations" : "—");
      seen.forEach(([name, seconds], i) => {
        const y = 4 + i * pitch, on = name === chosen, [x, wide] = bar, long = longest > 0 ? max(2, wide * (seconds ?? 0) / longest) : 2;
        if (on) p.draw.rect(4, y, right - 4, pitch, { radius: 4, fill: "#ffb45c26" });
        if (seconds === undefined) return p.text(`There is no “${name}”`, rim, y + 16, amber, 13, "start", right - rim - 8);
        p.text(name, rim, y + 16, on ? ivory : low, 13, "start", x - rim - 8);
        p.draw.rect(x, y + 9, long, 6, { radius: 2, fill: "#2c4a48" });
        const share = on && time !== null && seconds > 0 ? clamp((wrapped(time, seconds, loop) ?? 0) / seconds) : 0;
        if (share) p.draw.rect(x, y + 9, long * share, 6, { radius: 2, fill: loop ? amber : mint });
        p.text(seconds.toFixed(2) + " s", right - 8, y + 16, on ? mint : low, 11, "end");
      });
      if (most) p.rail(width - lane - 2, 6, 8, glass - 12, rows / all.length, top / most);
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
    if (!wired) seen.forEach(([name], i) => face.child(gp.div().absolute().left(4).top(4 + i * pitch).size(right - 4, pitch).rounded(4)
      .hover(look => look.bg("#ffffff10")).onPress(ui.set("animation", name))));
    if (most) face.child(gp.div().absolute().left(width - lane - 6).top(0).size(lane + 6, glass).cursor("ns-resize").onDrag(ui.action("scroll", most), { follows: true }));
    return [ui.column([
      instruments.mount(solidScreen(preview, { error }), { objects: height / 2 }, { objects: height / 2 }),
      instruments.mount(ui.fixed(width, glass, face), { animation: glass / 2 - 23, time: glass / 2 + 23 }, { duration: glass / 2 }),
      ui.select("loop", { width }),
    ])];
  },
});
