import { gp, transforms, typeOf, type Pull, type Sets, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { clamp, spaces, vectors } from "@gemma/core/internal.ts";
import { canvas, moved, roundUp, steady, travel, type Pen } from "@gemma/ui";
import { three } from "@gemma/graphics/matrices.ts";
import { boxOf, isMesh, placedOf, recipeOf, type Solid } from "./copies.ts";
import { guessOf } from "./surface.ts";

const width = 284, height = 214, strip = 66, plan = width - strip - 6, wall = 92, center = plan / 2, level = height / 2, pitch = 14, most = 100, home: Vector3 = [0, 0, 1000];
const { abs, atan2, max, round } = Math;

function boxNear(geometry: ReturnType<typeof placedOf>["geometry"]) {
  if (!isMesh(geometry)) return boxOf(geometry);
  const recipe = recipeOf(geometry), guess = guessOf(recipe?.base ?? geometry, null);
  return guess && recipe ? recipe.laid.span(guess) : guess ?? boxOf(geometry);
}

export const footprints = (things: readonly (Solid | null)[], frame: Transform<3>) => things.slice(0, most).flatMap((thing): (readonly Vector2[])[] => {
  if (!thing) return [];
  const { geometry, placement } = placedOf(thing), box = boxNear(geometry);
  if (!box) return [];
  const own = spaces.solid(transforms.join(transforms.inverse(frame)!, placement)), { x, y, z } = own, [mx, , mz] = spaces.point(own, three(k => (box[k][0] + box[k][1]) / 2));
  const sides = [x, y, z].map((axis, k): Vector2 => {
    const half = (box[k][1] - box[k][0]) / 2, sign = axis[2] < 0 || !axis[2] && axis[0] < 0 ? -half : half;
    return [axis[0] * sign, axis[2] * sign];
  }).sort((a, b) => atan2(a[1], a[0]) - atan2(b[1], b[0]));
  let at: Vector2 = [mx - sides.reduce((sum, side) => sum + side[0], 0), mz - sides.reduce((sum, side) => sum + side[1], 0)];
  return [[...sides, ...sides.map(([x, z]): Vector2 => [-x, -z])].map(side => at = vectors.plus(at, side, 2))];
});

function grid(p: Pen, x: number, y: number, w: number, h: number, stroke: string) {
  let lines = "";
  for (let at = center % pitch; at < x + w; at += pitch) if (at > x) lines += `M${at} ${y + 1}v${h - 2}`;
  for (let at = wall % pitch; at < y + h; at += pitch) if (at > y) lines += `M${x + 1} ${at}h${w - 2}`;
  p.path(lines, { stroke, width: 0.8 });
}

const tidy = (place: Vector3, square: number) => three(i => Number((round(place[i] / square * 100) * square / 100).toPrecision(10)));

function pupil(p: Pen, x: number, y: number, r: number, stroke: string) {
  p.path(`M${x - r} ${y}q${r} ${-1.5 * r} ${2 * r} 0q${-r} ${1.5 * r} ${-2 * r} 0Z`, { stroke, width: 1.3 });
  p.circle(x, y, r * 0.32, stroke);
}

export function room(eye: Vector3, size: Vector2 | null, frame: Transform<3>, things: readonly (readonly Vector2[])[], fault: boolean) {
  const [x, y, z] = spaces.point(transforms.inverse(frame)!, eye), [wide, high] = size ?? [0, 0], driven = !!typeOf("eye"), ink = driven ? "cable" : "bright";
  const need = max(abs(x) / (center - 14), wide / 2 / (center - 14), z / (height - wall - 14), abs(y) / (level - 14), high / 2 / (level - 14));
  const square = steady(roundUp(max(1e-6, need * pitch))), unit = travel("square", square) / pitch;
  const at = ([x, z]: Vector2): Vector2 => [center + x / unit, wall + z / unit], half = wide / 2 / unit, tall = high / 2 / unit;
  const spot: Vector2 = [clamp(center + x / unit, 10, plan - 10), clamp(wall + z / unit, wall + 14, height - 10)], rise = clamp(level - y / unit, 10, height - 10);
  const shift = (from: number, way: number, limits?: { readonly min: number }) => moved(from, way, square / pitch, limits);
  const set = (place: (pull: Pull) => Vector3): Sets => ({ eye: pull => pull.dx || pull.dy ? tidy(spaces.point(frame, place(pull)), square) : eye });
  const over = set(({ dx, dy }) => [shift(x, dx), y, shift(z, dy, { min: square / pitch })]), up = set(({ dy }) => [x, shift(y, -dy), z]);
  const onRightPress = { eye: home };
  return canvas(width, height, p => {
    p.rect(0, 0, plan, wall, "glass");
    p.rect(3, 3, plan - 6, wall - 3, "#00000000", () => {
      if (fault) return void p.show(null, 4, 0, plan - 14, wall - 6);
      grid(p, 0, 0, plan, wall, "#2c4746");
      const far = (side: number): Vector2 => vectors.plus(spot, vectors.minus([center + side * half, wall], spot), 40);
      if (half) p.path(gp.trail([[center - half, wall], far(-1), far(1), [center + half, wall]], true), "#6ff0cd24");
      for (const thing of things) p.path(gp.trail(thing.map(at), true), { fill: "#ffb45c2e", stroke: "hand", width: 1.2 });
    });
    p.rect(0, wall, plan, height - wall, "paper", () => {
      grid(p, 0, wall, plan, height - wall, "#b9cbc6");
      if (half) p.path(gp.trail([[center - half, wall], spot, [center + half, wall]], true), { fill: "#23877330", stroke: "#237a68", width: 1.2 });
      for (const thing of things) p.path(gp.trail(thing.map(at), true), { fill: "#c26a0a22", stroke: "hand", width: 1.2 });
    });
    p.rect(0, wall - 4, plan, 8, { fill: "steel", lift: 1 });
    if (half) p.rect(center - half, wall - 4, 2 * half, 8, { fill: "hole" }, () => p.rect(center - half + 1, wall - 1.5, 2 * half - 2, 3, { fill: "cable", glow: 3 }));
    p.circle(...spot, 11, { fill: "handle", lift: 1.6, cursor: "grab", onDrag: over, onRightPress }, () => pupil(p, ...spot, 7, ink));

    const left = plan + 6, rod = left + 42;
    p.rect(left, 0, strip, height, "paper");
    for (let i = -7; i <= 7; i++) p.path(`M${width - 3} ${level + i * pitch}h${i % 5 ? -2 : -4}`, { stroke: "quiet" });
    p.path([[left + 13, 8], [left + 13, height - 8]], { stroke: "steel", width: 7 });
    if (tall) p.rect(left + 9, level - tall, 8, 2 * tall, { fill: "hole" }, () => p.rect(left + 11.5, level - tall + 1, 3, 2 * tall - 2, { fill: "cable", glow: 3 }));
    p.path([[rod, 8], [rod, height - 8]], { stroke: "steel", width: 4 });
    p.rect(rod - 15, rise - 8, 30, 16, { fill: "handle", radius: 3, lift: 1.6, cursor: "ns-resize", onDrag: up, onRightPress }, () => pupil(p, rod, rise, 6, ink));
  });
}
