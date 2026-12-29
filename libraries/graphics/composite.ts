import { array, choice, gp, input, node, number, optional, output, setting, string, texture, typeOf, union, type Picture, type Pull, type Sets } from "@gemma/core";
import { canvas, column, field, moved, plate, row, travel, type Pen } from "@gemma/ui";
import { keysOf, mustMatch, plugged } from "@gemma/core/internal.ts";
import { laid } from "./pixels.ts";
import { extent } from "./size.ts";
import { foreseePass, pass } from "./shading.ts";

const painted = (name: string) => `front.a * back.a * ${name}(front.rgb / max(front.a, 1e-5), back.rgb / max(back.a, 1e-5))`;
const blends = {
  Over: "f", Add: "f + b", Subtract: "b - f", Difference: "abs(f - b)",
  Multiply: "front.rgb * back.rgb",
  Screen: "f + b - min(front.rgb, vec3f(front.a)) * min(back.rgb, vec3f(back.a))",
  Overlay: painted("overlay"), Hue: painted("hue"),
  Darken: "min(f, b)", Lighten: "max(f, b)", "Soft Light": painted("softLight"), Color: painted("tint"),
  "Color Burn": painted("burn"), "Color Dodge": painted("dodge"), "Hard Light": painted("hardLight"), Luminosity: painted("luminosity"),
};
const modes = keysOf(blends);
const most = 14;
const names = Array.from({ length: most }, (_, i) => "picture" + i);
const code = (count: number) => `input background: texture;
${names.slice(0, count).map(name => `input ${name}: texture;`).join("\n")}
input layers: array<vec2f>;
${laid}
fn overlay(f: vec3f, b: vec3f) -> vec3f {
  let below = displayRGB(b);
  return linearRGB(below + (2 * displayRGB(f) - 1) * max(min(below, 1 - below), vec3f(0)));
}
fn hardLight(f: vec3f, b: vec3f) -> vec3f {
  let s = saturate(displayRGB(f));
  let d = displayRGB(b);
  return linearRGB(select(1 - 2 * (1 - s) * (1 - d), 2 * s * d, s <= vec3f(0.5)));
}
fn softLight(f: vec3f, b: vec3f) -> vec3f {
  let s = saturate(displayRGB(f));
  let d = displayRGB(b);
  let bright = select(sqrt(d), ((16 * d - 12) * d + 4) * d, d <= vec3f(0.25));
  return linearRGB(select(d + (2 * s - 1) * (bright - d), d - (1 - 2 * s) * d * (1 - d), s <= vec3f(0.5)));
}
fn dodge(f: vec3f, b: vec3f) -> vec3f {
  let d = displayRGB(b);
  return linearRGB(max(d, min(vec3f(1), d / max(1 - displayRGB(f), vec3f(1e-6)))));
}
fn burn(f: vec3f, b: vec3f) -> vec3f {
  let d = displayRGB(b);
  return linearRGB(select(1 - min(vec3f(1), (1 - d) / max(displayRGB(f), vec3f(1e-6))), d, d > vec3f(0.998)));
}
fn light(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.59, 0.11)); }
fn vivid(c: vec3f) -> f32 { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
fn lit(c: vec3f, level: f32) -> vec3f {
  let away = c - light(c);
  let least = min(away.r, min(away.g, away.b));
  let most = max(away.r, max(away.g, away.b));
  let low = select(1.0, level / max(-least, 1e-6), level + least < 0);
  let high = select(1.0, max(0.0, 1 - level) / max(most, 1e-6), level + most > 1);
  return level + away * min(low, high);
}
fn strong(c: vec3f, amount: f32) -> vec3f {
  let range = vivid(c);
  return select((c - min(c.r, min(c.g, c.b))) * amount / max(range, 1e-6), vec3f(0), range < 1e-6);
}
fn hue(f: vec3f, b: vec3f) -> vec3f { let d = displayRGB(b); return linearRGB(lit(strong(displayRGB(f), vivid(d)), light(d))); }
fn tint(f: vec3f, b: vec3f) -> vec3f { return linearRGB(lit(displayRGB(f), light(displayRGB(b)))); }
fn luminosity(f: vec3f, b: vec3f) -> vec3f { return linearRGB(lit(displayRGB(b), light(displayRGB(f)))); }
fn picture(i: i32, at: vec2f) -> vec4f {
  switch i {
${names.slice(0, count).map((name, i) => `    case ${i}: { return laid(${name}, at); }`).join("\n")}
    default: { return vec4f(0); }
  }
}
fn blend(way: i32, front: vec4f, back: vec4f) -> vec3f {
  let f = front.rgb * back.a;
  let b = back.rgb * front.a;
  switch way {
${Object.values(blends).map((mixed, i) => `    case ${i}: { return ${mixed}; }`).join("\n")}
    default: { return f; }
  }
}
fn draw(at: vec2f) -> vec4f {
  var back = laid(background, at);
  for (var i = 0; i < layersCount; i++) {
    let layer = layers[i];
    let way = i32(layer.y);
    let front = picture(i, at) * layer.x;
    let apart = front.rgb * (1 - back.a) + back.rgb * (1 - front.a);
    let alpha = select(front.a + back.a - front.a * back.a, min(1, front.a + back.a), way == ${modes.indexOf("Add")});
    back = vec4f(apart + blend(way, front, back), saturate(alpha));
  }
  return back;
}`;

type Mode = typeof modes[number];
type Own<K extends string, P> = { readonly [N in `${K}${number}`]: P };
const own = <K extends string>(kind: K, layer: string) => kind + layer.slice(5) as `${K}${number}`;
const layersIn = () => {
  const names = Object.keys(typeOf<object>("layer") ?? {});
  return names.length ? names : ["layer0"];
};
const each = <K extends string, P>(kind: K, port: (layer: string) => P) => Object.fromEntries(layersIn().map(layer => [own(kind, layer), port(layer)])) as Own<K, P>;
const arranged = (names: readonly string[], order?: readonly (string | null)[] | null) => {
  const place = (name: string) => order?.indexOf(name) ?? -1;
  return names.toReversed().sort((a, b) => place(a) - place(b));
};
const chosenOf = (names: readonly string[], chosen?: string | null) => chosen && names.includes(chosen) ? chosen : names[0];
const share = number({ min: 0, max: 1, span: [0, 1], unit: "%" }), strength = union(share, array(share));
type Strength = number | null | readonly (number | null)[];
const strengthOf = (strength: Strength, i: number) => (strength !== null && typeof strength === "object" ? strength[i] : strength) ?? 0;
const called = (kind: string, name: string, names: readonly string[]) => names.length > 1 ? `${kind} ${names.indexOf(name) + 1}` : kind;

const pitch = 47, wide = 168, right = 264, least = 314, inset = 6, long = wide - 2 * inset, near = wide - inset;
const { max, min, round } = Math;
const glass = { bed: "#0c1516", edge: ["#93b7b2", "#5f8783"], lit: ["#f2fbf8", "#a5cdc7"], line: "#a5cfca" } as const;

const sheet = (top: number, deep: number, lean: number, thick = 0) => `M${inset + lean} ${top}H${near - lean}L${near} ${top + deep}v${thick}H${inset}v${-thick}Z`;
function lying(picture: Picture, top: number, deep: number, lean: number) {
  const count = max(2, round(deep / 2.6)), tall = deep / count, size = { width: long, height: round(deep) };
  try {
    return Array.from({ length: count }, (_, i) => {
      const from = i * tall, away = lean * (1 - (i + 0.5) / count), across = long - 2 * away, scale = across / long;
      return gp.div().absolute().left(inset + away).top(top + from).size(across, i < count - 1 ? tall + 1 : tall).overflowHidden()
        .child(gp.image(picture, size).absolute().left(0).top(tall / 2 - (from + tall / 2) * scale).size(across, deep * scale));
    });
  } catch {
    return [canvas(long, deep, p => p.show(picture, 36, 0, long - 72, deep)).absolute().left(inset).top(top)];
  }
}
function pane(y: number, high: number, pictures: readonly (Picture | null)[], strength: Strength, face: (p: Pen, front: number) => void) {
  const open = high > pitch, front = high - (open ? 31 : 17), lean = open ? 6 : 12, step = open ? 6 : 4;
  const given = pictures.flatMap((picture, i) => picture ? { picture, i, level: strengthOf(strength, i) } : []).sort((a, b) => a.level - b.level).slice(-3);
  const thick = step * max(0, given.length - 1), deep = front - 3 - thick, places = given.map(({ i }) => i).sort((a, b) => b - a);
  const paint = (paint: (p: Pen) => void) => canvas(wide, high, paint).absolute().left(0).top(0);
  return gp.div().absolute().left(0).top(y).size(wide, high).children([
    paint(p => p.path(sheet(3, deep, lean, thick), { fill: glass.bed, opacity: given.length ? 1 : 0.6 })),
    ...given.flatMap(({ picture, i, level }) => {
      const top = 3 + step * places.indexOf(i);
      return [...lying(picture, top, deep, lean), paint(p => p.path(sheet(top, deep, lean), { fill: glass.bed, opacity: 0.85 * (1 - level) }))];
    }),
    paint(p => {
      for (let top = 3; top <= 3 + thick; top += step) p.path(sheet(top, deep, lean), { stroke: glass.line, width: 1, opacity: 0.6 });
      face(p, front);
    }),
  ]);
}

export default node({
  name: "Composite", accent: "#ff9ec4",
  description: "Lay pictures on one another",
  tags: ["over", "merge", "blend", "layer", "layers", "stack", "add", "difference", "opacity", "fade", "overlay", "screen", "subtract", "lighten", "darken", "multiply", "soft light", "hard light", "color dodge", "color burn", "hue", "color", "luminosity", "tint", "blend mode", "picture", "crossfade", "dissolve", "transition", "background", "foreground", "on top", "collage", "blend pictures", "mix pictures", "weights", "average", "double exposure"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M6 5.6V2h10.2v9h-3.6"/>
    <rect x="1.8" y="5.6" width="10.8" height="10.4" rx="1" fill="currentColor" fill-opacity="0.35"/>
  </svg>`,
  settings: ({ order, chosen }: { order?: readonly (string | null)[] | null; chosen?: string | null }) => {
    const names = layersIn(), top = chosenOf(arranged(names, order), chosen);
    return {
      order: setting(array(string()), []),
      chosen: setting(string(), ""),
      ...each("mode", () => setting(choice(...modes), "Over")),
      ...Object.fromEntries(names.filter(name => name !== top && !plugged(own("opacity", name))).map(name => [own("opacity", name), setting(strength, 1)])),
    };
  },
  inputs: ({ order, chosen }) => {
    const names = layersIn(), top = chosenOf(arranged(names, order), chosen);
    return {
      layer: () => input(optional(array(texture())), null, "A picture, or a list of pictures with the first one lowest, to lay on the layers below."),
      background: input(texture(), null, "The lowest picture, which sets the size."),
      ...Object.fromEntries(names.filter(name => name === top || plugged(own("opacity", name))).map(name => [own("opacity", name),
        input(strength, 1, "How strongly the layer shows, from 0 to 1, or a number for each of its pictures.", { label: called("Opacity", name, names) })])),
    };
  },
  outputs: { image: output(texture(), "All pictures in one.") },
  execute(given) {
    const { layer, background, order } = given, levels = given as Own<"opacity", Strength>, ways = given as Own<"mode", Mode>;
    const layers = Object.keys(layer), plates = arranged(layers, order).toReversed().flatMap(name => {
      const pictures = layer[name as `layer${number}`] ?? [], strength = levels[own("opacity", name)], way = modes.indexOf(ways[own("mode", name)]);
      if (pictures.length && strength !== null && typeof strength === "object") mustMatch([called("Opacity", name, layers), called("Layer", name, layers)], strength, pictures);
      return pictures.map((picture, i) => ({ picture, level: strengthOf(strength, i), way }));
    });
    foreseePass(() => (plates.length > most ? [most, plates.length % most || most] : [plates.length || 1]).map(code));
    const lowest = background ?? plates.find(({ picture }) => picture)?.picture;
    if (!lowest) return { image: null };
    let image = background;
    for (let at = 0; at < plates.length; at += most) {
      const part = plates.slice(at, at + most);
      if (image && !part.some(({ picture, level }) => picture && level)) continue;
      image = pass(code(part.length), {
        size: [lowest.width, lowest.height], background: image, layers: part.map(({ level, way }) => [level, way]),
        ...Object.fromEntries(part.map(({ picture, level }, i) => [names[i], level ? picture : null])),
      })?.image ?? null;
    }
    return { image };
  },
  display(given, { image }) {
    const { layer, background, order, chosen } = given, levels = given as Own<"opacity", Strength>, ways = given as Own<"mode", Mode>;
    const layers = layersIn(), stack = arranged(layers, order), held = chosenOf(stack, chosen), wired = (name: string) => plugged(own("opacity", name));
    const empty = !Object.keys(layer).length, highOf = (name: string) => name === held || wired(name) ? 2 * pitch : pitch;
    const total = stack.reduce((sum, name) => sum + highOf(name), 0), tall = max(least, 2 * inset + total + (empty ? 1 : 2) * pitch), floor = tall - inset - pitch;
    const tops = Object.fromEntries(stack.map((name, i) => [name, floor - stack.slice(i).reduce((sum, name) => sum + highOf(name), 0)]));
    const at = (y: number) => stack.findLast(name => tops[name] <= y) ?? stack[0];
    const moveTo = (name: string, dy: number) => {
      const others = stack.filter(other => other !== name), goal = tops[name] + dy;
      let top = tops[stack[0]], place = 0;
      for (; place < others.length && top + highOf(others[place]) / 2 < goal; place++) top += highOf(others[place]);
      return others.toSpliced(place, 0, name);
    };
    const panes = stack.toReversed().map(name => {
      const high = highOf(name), strength = levels[own("opacity", name)], level = strength !== null && typeof strength === "object" ? max(0, ...strength.map(one => one ?? 0)) : strength ?? 0, mode = ways[own("mode", name)];
      return pane(travel("y:" + name, tops[name]), high, layer[name as `layer${number}`] ?? [], strength, (p, front) => {
        if (high > pitch) {
          p.show(strength, inset, front, long, 28, { type: own("opacity", name) });
          if (name !== held && mode !== "Over") p.show(mode, inset + 8, front - 18, long - 18, 15, { size: 11, align: "end", color: "#dcebe7" });
        } else {
          p.rect(inset, front, long, 13, { fill: glass.edge, radius: 2 });
          if (level) p.rect(inset, front, long * level, 13, { fill: glass.lit, radius: 2 });
          if (mode !== "Over") p.show(mode, inset + 9, front, long - 18, 13, { size: 11, align: level > 0.5 ? "start" : "end", color: "#101a1a" });
          const onDrag: Sets = { chosen: ({ held }: Pull) => held ? undefined : name, [own("opacity", name)]: ({ dx }: Pull) => moved(level, dx, 1 / long, { min: 0, max: 1 }) };
          p.rect(inset + max(0, min(long - 8, long * level - 4)), front - 2, 8, 17, { fill: "handle", radius: 2.5, cursor: "ew-resize", onDrag });
          p.rect(inset, front - 2, long, 18, { cursor: "ew-resize", onDrag });
        }
        if (name === held && stack.length > 1) p.rect(inset - 2, 1, long + 4, high - 2, { stroke: "hand", width: 2, radius: 5 });
      });
    });
    const rack = gp.div().relative().size(wide, tall).children([
      canvas(wide, tall, p => {
        p.rect(0, 0, wide, tall, "glass");
        for (const x of [4, wide - 4]) p.path([[x, 9], [x, tall - 9]], { stroke: "steel", width: 3 });
        if (empty) return;
        p.path(sheet(tops[stack[0]] - pitch + 3, 27, 12), { stroke: glass.line, width: 1, opacity: 0.35 });
        p.rect(inset, tops[stack[0]], long, total, { cursor: "grab", onDrag: {
          chosen: ({ from, held }) => held ? undefined : at(from.y),
          order: ({ from, dy }) => dy ? moveTo(at(from.y), dy) : undefined,
        } });
      }),
      pane(floor, pitch, [background], 1, (p, front) => p.rect(inset, front, long, 13, { fill: glass.edge, radius: 2 })),
      ...panes,
    ]).ports({ input: "background", at: (floor + pitch / 2) / tall });
    if (!empty) rack.ports({ input: "layer", at: (tops[stack[0]] - pitch / 2) / tall });
    for (const name of stack) {
      rack.ports({ input: empty ? "layer" : name, at: (tops[name] + pitch / 2) / tall });
      if (highOf(name) > pitch) rack.ports({ input: own("opacity", name), at: (tops[name] + 1.5 * pitch) / tall });
    }
    const high = min(214, tall - 180), monitor = canvas(right, high, p => {
      p.rect(0, 0, right, high, "glass");
      p.show(image, 5, 5, right - 10, high - 24);
      if (image) p.show(extent(image), 8, high - 18, right - 16, 15, { color: "quiet", align: "end", size: 12 });
    }).ports({ output: "image" });
    return plate(row(rack, column(monitor, field(own("mode", held), { label: "" })).width(right)).style({ align_items: "FlexStart" }));
  },
});
