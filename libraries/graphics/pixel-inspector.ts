import { glance, toScreen, type Picture, type Vector2, type Range } from "@gemma/core";
import { clamp, diagram } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, row } from "@gemma/ui";
import { lab } from "./matrices.ts";
import { alike } from "./pass.ts";
import { foreseePass, pass, shaded } from "./shading.ts";
import { extent } from "./size.ts";

const width = 512, height = 300, limits = { min: 0, max: 1 };
const code = `input image: texture;
input other: texture;
input start: vec2f;
input zoom: f32;
input line: f32;
input clipped: bool;
fn draw(at: vec2f) -> vec4f {
  let p = vec2i(floor((at - start) / zoom));
  if (any(p < vec2i(0)) || any(p >= vec2i(textureDimensions(image)))) { return vec4f(0.013, 0.017, 0.02, 1); }
  var c = textureLoad(image, p, 0);
  if (at.x < line) { c = textureLoad(other, p, 0); }
  if (clipped && c.a > 0) {
    if (any(c.rgb > vec3f(c.a))) { return vec4f(1, 0, 0, 1); }
    if (any(c.rgb <= vec3f(0))) { return vec4f(0, 0.08, 1, 1); }
  }
  return c;
}`;
const probe = `input image: texture;
input point: vec2f;
fn draw(at: vec2f) -> vec4f { return vec4f(textureLoad(image, vec2i(point), 0)[i32(at.x)], 0, 0, 1); }`;
const single = { format: "r32f" } as const;

function reading(pixel: Picture) {
  const seen = glance(pixel);
  if (!seen) return;
  const [r, g, b, a] = seen.data;
  if (!a) return "Transparent";
  const [red, green, blue] = [r, g, b].map(c => Math.round(255 * clamp(toScreen(c / a))));
  const [l, u, v] = lab([r / a, g / a, b / a]).map(n => (Math.round(n * 10) / 10).toFixed(1));
  return `R ${red}   G ${green}   B ${blue}       L* ${l}   a* ${u}   b* ${v}`;
}

function framing(image: Picture, place: Vector2, zoom: string) {
  const by = parseInt(zoom) / 100;
  const counts = [image.width - 1, image.height - 1];
  const point: Vector2 = [Math.round(counts[0] * place[0]), Math.round(counts[1] * place[1])];
  const start = [width, height].map((n, i) => n / 2 - point[i] * by - Math.floor(by / 2));
  return { by, point, start, counts };
}

interface Seen { readonly view: Picture; readonly pixel: Picture }

type Row = {
  /** The picture to inspect. */
  image: Picture;
  /** Another picture of the same size, on the left of the line. */
  other?: Picture;
};

export default class PixelInspector {
  static meta = {
    name: "Pixel Inspector", accent: "#b7c4ff",
    description: "Inspect pixels at actual size. Drag to pan, or slide the line to compare two pictures",
    tags: ["zoom", "loupe", "1:1", "viewer", "focus", "compare", "before and after", "clipping", "Lab", "safe areas"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <circle cx="7.5" cy="7.5" r="5.5" fill="currentColor" fill-opacity=".25"/><path d="m11.5 11.5 4.5 4.5M5.4 7.5h4.2M7.5 5.4v4.2"/>
    </svg>`,
  };
  zoom: "100%" | "200%" | "400%" = "100%";
  place: readonly [Range<0, 1>, Range<0, 1>] = Object.freeze([0.5, 0.5]);
  split: Range<0, 1> = 0.5;
  clipped = false;
  safe = false;

  execute({ image, other }: Row) {
    foreseePass(() => [code]);
    foreseePass(() => [probe], single);
    if (other && !alike(image, other)) throw `The pictures must be the same size. They are ${extent(image)} and ${extent(other)}`;
    const { by, point, start } = framing(image, this.place, this.zoom), line = other ? Math.round(width * this.split) : 0;
    diagram({
      view: pass(code, { image, other: other ?? image, start, zoom: by, line, clipped: this.clipped, size: [width, height] }).image,
      pixel: shaded(probe, { image: other && line > width / 2 ? other : image, point, size: [4, 1] }, single).image,
    } satisfies Seen);
  }

  display({ image, other }: Partial<Row>) {
    const { zoom, place, split, safe } = this;
    const frame = image && (!other || alike(image, other)) && framing(image, place, zoom);
    const seen = frame ? diagram<Seen>() : undefined;
    const picture = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!seen || !image || !frame) return;
      p.show(seen.view, 0, 0, width, height);
      const { by, counts, start } = frame;
      p.rect(0, 0, width, height, { cursor: "grab", onDrag: ({ dx, dy }) => {
        const shift = (axis: 0 | 1, byPixels: number) => counts[axis] ? clamp(place[axis] - byPixels / (counts[axis] * by)) : place[axis];
        this.place = [shift(0, dx), shift(1, dy)];
      } });
      if (safe) for (const margin of [0.05, 0.1]) {
        const w = image.width * by, h = image.height * by;
        p.rect(start[0] + margin * w, start[1] + margin * h, (1 - 2 * margin) * w, (1 - 2 * margin) * h, { stroke: "#ffffff99", width: 1 });
      }
      for (const [stroke, weight] of [["#000000ad", 3], ["#ffffffdd", 1]] as const)
        p.circle(width / 2 + 0.5, height / 2 + 0.5, 6, { stroke, width: weight });
      if (other) {
        const x = Math.round(width * split), grip = clamp(x, 10, width - 10);
        p.rect(x - 1, 0, 3, height, "#00000066");
        p.rect(x, 0, 1, height, "bright");
        p.rect(grip - 10, 6, 20, 14, { radius: 6, fill: "glass", stroke: "bright", width: 1 });
        p.path(`M${grip - 3} 10l-3 3 3 3M${grip + 3} 10l3 3-3 3`, { stroke: "bright", width: 1.4 });
        p.rect(grip - 11, 0, 22, height, { cursor: "ew-resize", onDrag: ({ dx }) => { this.split = moved(split, dx, 1 / width, limits); } });
      }
      if (place.some(at => at !== 0.5)) p.show("Center", width - 76, height - 38, 68, 30, { fill: "key", onPress: () => { this.place = [0.5, 0.5]; } });
    }).overflowHidden().ports({ input: "image" });
    const meter = canvas(width, 26, p => {
      p.rect(0, 0, width, 26, "glass");
      const words = seen && reading(seen.pixel);
      if (words) p.show(words, 8, 0, width - 16, 26, { size: 14, color: "cable" });
    }).ports({ input: "other" });
    return plate(picture, meter, row(field("zoom", { label: "" }).width(185), field("clipped").width(148), field("safe", { label: "Safe areas" }).width(165)));
  }
}
