import { array, gp, input, node, number, output, points, texture, typeOf, vector, type Kind, type Picture, type Points, type Size, type Table, type ValueOf, type Vector4 } from "@gemma/core";
import { cabled, exporting, keysOf, kindsOf, light, memo } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { about, computeColumns, fromRecord, isColumn, toneOf, tonesOf, type Column, type Data } from "@gemma/graphics/pass.ts";
import { rgbaColor } from "@gemma/graphics/stops.ts";
import { canvas, plate } from "@gemma/ui";
import { breadth, columnIn, enough, floats, told, type Held } from "./dots.ts";
import { numbersOf } from "./moved.ts";
import { each, group, settings, threeOf } from "./on-card.ts";
import { foreseePaint, paint } from "./painting.ts";
import { isTable, place, placesOf, spotsShape, type Listed, type Places } from "./places.ts";
import { sized } from "./portrait.ts";
import { lights, standard } from "./shapes.ts";
import { cameras, viewOf } from "./view.ts";

const { ceil, min, sqrt } = Math, width = 266, height = 154, edge = 5, late = 2, mostListed = 100_000, mostSeen = 20_000, none = new Float32Array(1);
const painted = "paintedOf(c)", empty = "const nothing = 0x7fc00000u;\nfn empty(x: f32) -> bool { return (bitcast<u32>(x) & 0x7fffffffu) > 0x7f800000u; }";
const reading = (tone: string, names: Parameters<typeof settings>[0]) => `${light.wgsl}
${settings(names)}
@group(0) @binding(1) var smoothly: sampler;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var<storage, read> position: array<f32>;
@group(0) @binding(4) var<storage, read> tints: array<f32>;
${empty}
fn colorAt(at: vec2f) -> vec4f {
  let uv = vec2f(0.5) + vec2f(at.x, -at.y) / vec2f(textureDimensions(picture));
  if (!all(uv >= vec2f(0)) || !all(uv <= vec2f(1))) { return vec4f(0); }
  let c = textureSampleLevel(picture, smoothly, uv, 0.0);
  ${tone === painted ? "return vec4f(select(vec3f(0), saturate(displayRGB(c.rgb / max(c.a, 1e-5))), c.a > 0), saturate(c.a));" : `return vec4f(vec3f(saturate(${tone})), 1);`}
}
fn shone(c: vec3f, i: u32) -> vec3f {
  if (settings.tinted == 0) { return c; }
  let share = tints[4u * i + 3u];
  if (empty(share) || share <= 0 || empty(tints[4u * i])) { return c; }
  let own = mix(vec3f(1), ${threeOf("tints", "4u * i")}, min(1.0, share));
  return displayRGB(linearRGB(c) * linearRGB(max(vec3f(0), own)));
}`;
const coloring = (tone: string) => `${reading(tone, ["count", "fading", "tinted", "rest"])}
@group(0) @binding(5) var<storage, read> fades: array<f32>;
@group(0) @binding(6) var<storage, read_write> found: array<u32>;
@group(0) @binding(7) var<storage, read_write> color: array<u32>;
@group(0) @binding(8) var<storage, read_write> opacity: array<u32>;
${each(`  let at = ${threeOf("position", "3u * i")};
  let c = colorAt(at.xy);
  var share = c.a;
  if (settings.fading > 0 && fades[i] < 1) { share *= max(0.0, fades[i]); }
  let gap = empty(at.x);
  let read = select(bitcast<vec4u>(c), vec4u(nothing), gap);
  let tint = select(bitcast<vec4u>(vec4f(shone(c.rgb, i), ceil(c.a))), vec4u(nothing), gap);
  for (var k = 0u; k < 4u; k++) {
    found[4u * i + k] = read[k];
    color[4u * i + k] = tint[k];
  }
  opacity[i] = select(bitcast<u32>(share), nothing, gap);`)}`;
const measuring = `${light.wgsl}
${settings(["count", "b", "c", "d"])}
@group(0) @binding(1) var<storage, read> color: array<f32>;
@group(0) @binding(2) var<storage, read_write> brightness: array<u32>;
${empty}
${each(`  let c = ${threeOf("color", "4u * i")};
  let lit = saturate(displayRGB(vec3f(brightnessOf(vec4f(linearRGB(c), 1)))).r * color[4u * i + 3u]);
  brightness[i] = select(bitcast<u32>(lit), nothing, empty(c.x));`)}`;
const showing = (tone: string) => `${reading(tone, ["count", "all", "size", "tinted"])}
@group(0) @binding(5) var<storage, read_write> places: array<f32>;
@group(0) @binding(6) var<storage, read_write> scale: array<f32>;
@group(0) @binding(7) var<storage, read_write> color: array<f32>;
${each(`  let share = f32((i * 2654435769u) >> 8u) / 16777216.0;
  let own = select(i, min(u32(share * settings.all), u32(settings.all) - 1u), settings.all > settings.count);
  let at = vec2f(position[3u * own], position[3u * own + 1u]);
  let there = all(abs(at) <= 0.5 * vec2f(textureDimensions(picture)));
  let c = colorAt(at);
  let lit = shone(c.rgb, own);
  scale[i] = select(0.0, settings.size, there);
  for (var k = 0u; k < 3u; k++) {
    places[3u * i + k] = 0.0;
    color[4u * i + k] = lit[k] * c.a;
  }
  if (there) {
    places[3u * i] = at.x;
    places[3u * i + 1u] = at.y;
  }
  color[4u * i + 3u] = 1.0;`)}`;

const colored = (type?: Kind) => {
  const [own, ...others] = kindsOf(type), kinds = !own || others.length ? null : own.type === "points" ? own.fields : own.items?.fields;
  return points({ ...place, ...kinds as Partial<typeof place>, color: rgbaColor, opacity: number() }, "place");
};
type Colored = ValueOf<ReturnType<typeof colored>>;
const sheet = { colors: rgbaColor, brightness: number() };
type Name = keyof typeof sheet;
interface Look { readonly table: Points; readonly left: number }
interface Given { readonly image: Picture | null; readonly places: Places | null }
interface State {
  readonly image: Picture | null; readonly spots: Places | null; readonly asked: readonly Name[]; readonly looks: readonly Look[];
  readonly places: Colored | null; readonly colors: readonly (Vector4 | null)[] | null; readonly brightness: readonly (number | null)[] | null;
}

const run = <C extends string>(code: string, count: number, more: readonly [number, number, number], image: Picture, tables: readonly Data[], columns: Readonly<Record<C, number>>) =>
  computeColumns({ code, groups: ceil(count / group), numbers: Float32Array.of(count, ...more), images: [image], smooth: true, tables, columns });
const positionOf = (places: Places) => floats(columnIn(places, "position")!);

function tintsOf(places: Places) {
  const color = places.length ? columnIn(places, "color") : null;
  return { tints: color ? floats(color) : none, tinted: Number(!!color) };
}

const isHoled = memo((position: Held) => !isColumn(position) && position.includes(NaN));

function recolored(image: Picture, places: Places) {
  const table: Listed = isTable(places) ? places : placesOf(places), { points: kinds, columns, length } = about(table);
  const fades = length ? columnIn(places, "opacity") : null, { tints, tinted } = tintsOf(table);
  const made = length ? run(coloring(toneOf(image, painted)), length, [Number(!!fades), tinted, 0], image, [positionOf(places), tints, fades ? floats(fades) : none], { found: 4 * length, color: 4 * length, opacity: length }) : null;
  const holed = made && isHoled(columnIn(places, "position")!), kept = (column?: Column) => !column ? [] : holed ? Float64Array.from(column.read()) : column;
  return {
    read: made?.found ?? null,
    table: fromRecord(points({ ...kinds as Table<Kind>, color: rgbaColor, opacity: number() }), { length, ...columns, color: kept(made?.color), opacity: kept(made?.opacity) }) as unknown as Colored,
  };
}
function look(colors: Column, count: number, asked: readonly Name[]): Look {
  const columns = Object.fromEntries(asked.map(name => [name, name === "colors" ? colors : computeColumns({
    code: measuring, groups: ceil(count / group), numbers: Float32Array.of(count, 0, 0, 0), tables: [colors], columns: { brightness: count },
  }).brightness]));
  for (const column of Object.values(columns)) column.order();
  return { table: fromRecord(points(Object.fromEntries(asked.map(name => [name, sheet[name]])) as Table<Kind>), { length: count, ...columns }), left: late };
}
function listed({ table }: Look, name: Name) {
  const data = numbersOf(table, name);
  if (name === "brightness") return Array.from(data, n => n === n ? n : null);
  return Array.from({ length: table.length }, (_, i): Vector4 | null => data[4 * i] === data[4 * i] ? [data[4 * i], data[4 * i + 1], data[4 * i + 2], data[4 * i + 3]] : null);
}

function roomOf({ width: w, height: h }: Size) {
  const scale = min((width - 2 * edge) / w, (height - 2 * edge) / h);
  return { w: w * scale, h: h * scale, scale };
}
function dotted(image: Picture, places: Places) {
  if (!places.length) return null;
  const all = places.length, count = min(all, mostSeen), { width, height } = image, { w, h, scale } = roomOf(image), { tints, tinted } = tintsOf(places);
  const across = min(8, 0.8 + 0.65 * sqrt(w * h / count)) / scale / breadth;
  const { places: position, scale: sizes, color } = run(showing(toneOf(image, painted)), count, [all, across, tinted], image, [positionOf(places), tints], { places: 3 * count, scale: count, color: 4 * count });
  told(position, { box: [[-width / 2, width / 2], [-height / 2, height / 2], [0, 0]] });
  told(sizes, { least: across, widest: across });
  const camera = viewOf(cameras.from({ position: [0, 0, 100], lens: "Orthographic", height, frame: [w, h], clip: [1, 200] }));
  return paint(camera, sized({ width: w, height: h }), [fromRecord(points({ position: vector(3), scale: number(), color: vector(4) }), { length: count, position, scale: sizes, color }) as never], [lights.from()], standard).image;
}

export default node({
  name: "Color from Picture",
  description: "Read the colors of a picture at many places, for lamps, dots and particles",
  tags: ["pixel mapping", "pixel map", "led", "leds", "led wall", "strip", "color at", "colour", "eyedropper", "lookup", "halftone", "mosaic", "dots", "sampleimage", "top to chop", "points", "projector", "slide", "multiply", "tint"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5">
    <rect x="2" y="3" width="14" height="12" rx="1.5"/><g fill="currentColor" stroke="none"><circle cx="5.6" cy="6.7" r="1.1"/><circle cx="9" cy="6.7" r="1.7"/><circle cx="12.4" cy="6.7" r="1.1"/><circle cx="5.6" cy="11.3" r="1.7"/><circle cx="9" cy="11.3" r="1.1"/><circle cx="12.4" cy="11.3" r="1.7"/></g>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to read."),
    places: input(spotsShape, null, "Where to read, in pixels from the middle of the picture."),
  },
  outputs: () => ({
    places: output(colored(typeOf("places") as Kind | undefined), "The same places, each in the color it lies on, which tints the color it had.", { label: "Colored places" }),
    colors: output(array(rgbaColor), "The color at each place, clear black outside the picture."),
    brightness: output(array(number()), "How bright the picture is at each place, from 0 to 1."),
  }),
  execute({ image, places }, last: Partial<State>) {
    foresee(() => [...tonesOf(painted).flatMap(tone => [coloring(tone), showing(tone)]), measuring]);
    foreseePaint();
    if (!image || !places) return { places: null, colors: null, brightness: null, spots: null, asked: [], looks: [], error: null, picture: null };
    const asked = keysOf(sheet).filter(name => cabled(name)), fresh = image !== last.image || places !== last.spots, more = asked.some(name => !last.asked?.includes(name)), count = places.length;
    if (!fresh && `${asked}` === `${last.asked}` && !last.looks?.length) return;
    enough(count, "places");
    const { table, read } = fresh || more ? recolored(image, places) : { table: last.places, read: null }, fits = count <= mostListed;
    let looks = (more || !fits ? [] : last.looks ?? []).map(turn => ({ ...turn, left: turn.left - 1 })), seen: Look | null = null;
    if (read && fits && asked.length) {
      looks = [...looks, look(read, count, asked)];
      if (more || last[asked[0]]?.length !== count || exporting()) [seen] = looks.splice(0).slice(-1);
    }
    if (looks.length && !looks[0].left) [seen, ...looks] = looks;
    if (looks.length) performance.now();
    const list = (name: Name) => !asked.includes(name) || !fits ? null : seen ? listed(seen, name) : count ? last[name] ?? null : [];
    return {
      places: table, colors: list("colors") as State["colors"], brightness: list("brightness") as State["brightness"], spots: places, asked, looks,
      error: asked.length && !fits ? `Colors and Brightness hold at most ${mostListed.toLocaleString("en")} places, not ${count.toLocaleString("en")}` : null,
      picture: ({ image, places }: Given) => image && places && dotted(image, places),
    };
  },
  display({ image, places }, { picture }: { picture?: Picture | null }) {
    const board = gp.div().relative().size(width, height).child(canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      const { box } = p.show(image, edge, edge, width - 2 * edge, height - 2 * edge);
      if (image && places?.length) p.rect(...box, { fill: "#0b1518", opacity: 0.72 });
    }));
    if (image && picture) {
      const { w, h } = roomOf(image);
      board.child(gp.canvas(({ draw }) => draw.image(picture, (width - w) / 2, (height - h) / 2, w, h), { width, height }).absolute().inset(0));
    }
    return plate(board.ports({ input: "image", output: "places", at: 0.13 }).ports({ input: "places", output: "colors", at: 0.54 }).ports({ output: "brightness", at: 0.87 }));
  },
});
