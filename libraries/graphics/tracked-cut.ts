import type { Size } from "@gemma/core";
import { texture } from "@gemma/core/internal.ts";
import { fromRecord } from "./pass.ts";
import { foreseePass, shaded } from "./shading.ts";
import type { Spot } from "./tracked-find.ts";

export interface Cut { readonly level: Uint8Array; readonly box: Spot }
interface Seen { readonly cut: Cut; readonly left: number }
export const side = 256;

const code = `input cuts: texture;
input middles: array<vec2f>;
input ways: array<vec2f>;
input left: array<f32>;
fn draw(at: vec2f) -> vec4f {
  let room = vec2f(textureDimensions(cuts));
  var level = 0.0;
  for (var i = 0; i < middlesCount; i++) {
    let far = at - middles[i];
    let own = room.x * (vec2f(dot(far, ways[i]), dot(far, vec2f(-ways[i].y, ways[i].x))) + 0.5);
    if (any(own < vec2f(0)) || any(own > room.xx)) { continue; }
    let place = vec2f(own.x, clamp(own.y, 0.5, room.x - 0.5) + f32(i) * room.x);
    level = max(level, left[i] * smoothstep(0.0, 1.0, textureSampleLevel(cuts, smoothly, place / room, 0.0).r));
  }
  return vec4f(level, 0, 0, 1);
}`;
const format = { format: "r32f" } as const;

export function covered(seen: readonly Seen[], { width, height }: Size) {
  const cuts = seen.map(({ cut }) => cut), data = new Uint8Array(cuts.length * side * side);
  cuts.forEach(({ level }, i) => data.set(level, i * side * side));
  return shaded(code, {
    cuts: cuts.length ? fromRecord(texture(), { width: side, height: side * cuts.length, data }) : null, size: [width, height],
    left: seen.map(({ left }) => left), middles: cuts.map(({ box: { x, y } }) => [x, y]), ways: cuts.map(({ box: { size, turn = 0 } }) => [Math.cos(turn) / size, Math.sin(turn) / size]),
  }, format)?.image ?? null;
}

export const foreseen = () => foreseePass(() => [code], format);
