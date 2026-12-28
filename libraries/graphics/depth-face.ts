import { gp, type Picture, type Vector2 } from "@gemma/core";
import { busy } from "@gemma/core/internal.ts";
import { canvas, moved, plate } from "@gemma/ui";
import { depth, farthest, nearest, type Eye, type Seen } from "./depth.ts";
import { work, type Working } from "./model-card.ts";
import { shaded } from "./shading.ts";

interface Given { readonly image: Picture | null; readonly view: Vector2 }
const width = 300, height = 216, sharp = 2;
export const home: Vector2 = [-28, 16];
const code = `input map: texture;
input picture: texture;
input right: vec3f;
input up: vec3f;
input toward: vec3f;
input half: vec2f;
input deep: f32;
input scale: f32;
fn near(p: vec2f) -> f32 {
  let part = vec2f(0.5 + 0.5 * p.x / half.x, 0.5 - 0.5 * p.y / half.y);
  let room = vec2i(textureDimensions(map));
  let far = textureLoad(map, clamp(vec2i(part * vec2f(room)), vec2i(0), room - 1), 0).r;
  return deep * saturate((1.0 / far - 1.0 / ${farthest}.0) / (1.0 / ${nearest}.0 - 1.0 / ${farthest}.0));
}
fn seen(at: vec2f) -> vec4f {
  let away = (at - 0.5 * size) / scale;
  let eye = right * away.x - up * away.y + vec3f(0, 0, 0.5 * deep) + 4.0 * toward;
  let least = (vec3f(-half, 0.0) - eye) / -toward;
  let most = (vec3f(half, deep * 1.001) - eye) / -toward;
  let enter = min(least, most);
  let leave = max(least, most);
  let start = max(max(enter.x, enter.y), enter.z);
  let end = min(min(leave.x, leave.y), leave.z);
  if (end <= start) { return vec4f(0); }
  let step = (end - start) / 64.0;
  var long = start;
  var under = false;
  for (var i = 0; i < 64; i++) {
    let p = eye - toward * long;
    if (p.z <= near(p.xy)) { under = true; break; }
    long += step;
  }
  if (!under && end < leave.z) { return vec4f(0); }
  var low = max(start, long - step);
  for (var i = 0; i < 7 && under; i++) {
    let middle = 0.5 * (low + long);
    let p = eye - toward * middle;
    if (p.z <= near(p.xy)) { long = middle; } else { low = middle; }
  }
  let p = eye - toward * long;
  let cliff = smoothstep(0.02, 0.12, (near(p.xy) - p.z) / deep);
  let c = textureSampleLevel(picture, smoothly, vec2f(0.5 + 0.5 * p.x / half.x, 0.5 - 0.5 * p.y / half.y), 0.0);
  let tint = mix(linearRGB(vec3f(0.07, 0.13, 0.14)), c.rgb, mix(0.22, 1.0, smoothstep(0.0, 0.6, p.z / deep)));
  return vec4f(tint * mix(1.0, 0.25, cliff), 1);
}
fn draw(at: vec2f) -> vec4f { return 0.5 * (seen(at + vec2f(0.25, -0.25)) + seen(at - vec2f(0.25, -0.25))); }
`;

function relief(view: Vector2, { depthMap, state }: Seen) {
  if (!depthMap || !state?.shown) return null;
  const [around, above] = view.map(n => n * Math.PI / 180), [c, s, u, v] = [Math.cos(around), Math.sin(around), Math.cos(above), Math.sin(above)];
  const long = Math.max(depthMap.width, depthMap.height), half = [depthMap.width / long, depthMap.height / long], deep = 0.8;
  const right = [c, 0, -s], up = [-s * v, u, -c * v], toward = [s * u, v, c * u];
  const reach = (way: readonly number[]) => Math.abs(way[0]) * half[0] + Math.abs(way[1]) * half[1] + Math.abs(way[2]) * deep / 2;
  const scale = sharp * Math.min((width / 2 - 12) / reach(right), (height / 2 - 12) / reach(up));
  return shaded(code, { size: [sharp * width, sharp * height], map: depthMap, picture: state.shown, right, up, toward, half, deep, scale }).image;
}

export async function looked({ image, view }: Given, last: Seen & { readonly view?: Vector2 }, eye: Eye) {
  const made = await depth({ image }, last, eye);
  if (!made || !made.depthMap && made.state && `${view}` === `${last.view}`) return made;
  return { ...made, relief: relief(view, { ...last, ...made }) };
}

export function face({ image, view }: Given, last: Seen & Working & { readonly relief?: Picture | null }, eye: Eye) {
  const files = eye.missing(), turning = (n: number, by: number, i: 0 | 1, most: number) => moved(n, by, 0.4, { min: -most, max: most, stops: [home[i]] });
  const { relief } = last, working = files.length || last.error || image && !last.depthMap && busy();
  const layer = (paint: Parameters<typeof canvas>[2]) => canvas(width, height, paint).absolute().inset(0);
  const glass = working ? work(width, height, eye, files, last) : gp.div().relative().size(width, height).overflowHidden().children([
    layer(p => {
      p.rect(0, 0, width, height, "glass");
      if (!image) p.show(null, 5, 5, width - 10, height - 10);
      else if (!relief) p.show("Starting", 5, 5, width - 10, height - 10, { color: "hand", size: 13 });
    }),
    ...image && relief ? [gp.canvas(({ draw }) => draw.image(relief, 0, 0, width, height), { width, height }).absolute().inset(0)] : [],
    layer(p => { p.rect(0, 0, width, height, { cursor: "grab", onDrag: { view: ({ dx, dy }) => [turning(view[0], dx, 0, 60), turning(view[1], dy, 1, 50)] } }); }),
  ]);
  return plate(glass.ports({ input: "image" }).ports({ output: "image", at: 0.3 }).ports({ output: "depthMap", at: 0.7 }));
}
