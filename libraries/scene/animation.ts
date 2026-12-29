import { dense, array, boolean, input, node, number, optional, output, string, struct, type Bounds, type Kind, type ValueOf, setting, typeOf } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { clamp, momentOf, wrapped } from "@gemma/core/internal.ts";
import { preview } from "./copies-screen.ts";
import { reachOf } from "./copies.ts";
import { viewSetting } from "./orbit.ts";
import { portrait, width } from "./portrait.ts";
import { pose, posed, rigShape, type Pose, type Rig } from "./rig.ts";
import { type geometry, objectShape, type Thing } from "./shapes.ts";
import { around } from "./surface.ts";

type Actor = Thing & { readonly rig?: Rig };
type Actors = readonly (Actor | null)[];
const { max, min, round } = Math;
const rows = 4, pitch = 28, glass = 8 + rows * pitch;
const thing = struct({ ...objectShape.fields, rig: optional(rigShape) }, "object") as Kind<Actor>;

function animationsOf(objects: Actors) {
  const found = new Map<string, number>();
  for (const object of objects) for (const { name, seconds } of dense(object?.rig?.animations ?? [])) found.set(name, max(seconds, found.get(name) ?? 0));
  return found;
}

function played(objects: Actors, name: string | undefined, at: number, loop: boolean) {
  const poses = new Map<object, Pose>();
  return objects.map(object => {
    if (!object) return null;
    const { rig, ...rest } = object;
    const index = rig ? rig.animations.findIndex(animation => animation?.name === name) : -1;
    if (!rig || index < 0) return rest;
    let own = poses.get(rig.tracks);
    if (!own) poses.set(rig.tracks, own = pose(rig, index, wrapped(at, rig.animations[index]!.seconds, loop) ?? 0));
    return { ...rest, ...posed({ geometry: rest.geometry as ValueOf<typeof geometry>, rig }, own) };
  });
}

const nameOf = (objects: Actors, animation: string) => animation || animationsOf(objects).keys().next().value;
const boxOf = (objects: Actors, name: string | undefined) => around(objects.filter(thing => thing !== null).map(thing => thing.rig?.animations.find(animation => animation?.name === name)?.box as Bounds | undefined ?? reachOf([thing])));

const things = array(thing);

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
  outputs: () => ({
    objects: output(typeOf<typeof things>("objects") ?? things, "The objects as they stand at this moment."),
    duration: output(number(), "How long it lasts, in seconds."),
  }),
  execute(given) {
    const { objects, animation, loop } = given;
    if (!objects || animation === null) return null;
    const name = nameOf(objects, animation), at = momentOf(given);
    return {
      objects: at === null || loop === null ? null : played(objects, name, at, loop), duration: name === undefined ? null : animationsOf(objects).get(name) ?? null,
      picture: ({ objects: given, animation, view }, { objects }) =>
        objects && given && animation !== null ? portrait(objects.filter(thing => thing !== null), view, { box: boxOf(given, nameOf(given, animation)) }) : null,
    };
  },
  display({ objects, animation, loop, time, top: start }, { picture, error }) {
    const found = objects && animationsOf(objects), all: [string, number?][] = [...found ?? []], chosen = animation === "" ? all[0]?.[0] : animation;
    const at = objects && momentOf({ time }), longest = max(...found?.values() ?? []);
    if (found?.size && animation && !found.has(animation)) all.unshift([animation]);
    const most = max(0, all.length - rows), top = min(Math.floor(start), most), right = width - (most ? 28 : 4);
    const clips = canvas(width, glass, p => {
      p.rect(0, 0, width, glass, "glass");
      if (!all.length) p.show(objects ? "No animations" : null, 0, 0, width, glass, { color: "quiet" });
      all.slice(top, top + rows).forEach(([name, seconds], i) => {
        const y = 4 + i * pitch, on = name === chosen, long = seconds && longest > 0 ? max(2, 82 * seconds / longest) : 2;
        if (on) p.rect(4, y, right - 4, pitch, { radius: 4, fill: "#ffb45c26" });
        if (seconds === undefined) return p.show(`There is no “${name}”`, 12, y, right - 20, pitch, { color: "hand", size: 13, align: "start" });
        p.show(name, 12, y, right - 174, pitch, { color: on ? "bright" : "quiet", size: 14, align: "start" });
        p.rect(right - 152, y + 11, long, 6, { radius: 2, fill: "#2c4a48" });
        const share = on && at !== null && seconds > 0 ? clamp((wrapped(at, seconds, loop) ?? 0) / seconds) : 0;
        if (share) p.rect(right - 152, y + 11, long * share, 6, { radius: 2, fill: loop ? "hand" : "cable" });
        p.show(seconds.toFixed(2) + " s", right - 68, y, 60, pitch, { color: on ? "cable" : "quiet", size: 12, align: "end" });
        p.rect(4, y, right - 4, pitch, { onPress: { animation: name } });
      });
      if (most) {
        const track = glass - 54, span = max(18, track * rows / all.length);
        p.rect(right + 8, 27, 9, track, "hole");
        p.rect(right + 9, 27 + top / most * (track - span), 7, span, { radius: 3, fill: "steel" });
        p.rect(right, 27, 24, track, { cursor: "ns-resize", onDrag: { top: ({ dy }) => clamp(round(top + dy * most / (track - span)), 0, most) } });
        for (const dir of [-1, 1]) p.show(dir < 0 ? "▴" : "▾", right, dir < 0 ? 3 : glass - 27, 24, 24, { color: "quiet", size: 18, onPress: { top: clamp(top + dir, 0, most) } });
      }
    });
    return plate(
      preview(picture, false, error).ports({ input: "objects", output: "objects" }),
      clips.ports({ input: "time", output: "duration" }),
      field("animation", { hint: chosen ?? "" }), field("loop"),
    );
  },
});
