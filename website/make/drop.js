import { createRequire } from "node:module";
import { plain, written } from "./cut.js";
import { at } from "./kinds.js";

const RAPIER = (await import(createRequire(at("libraries/scene/package.json")).resolve("@dimforge/rapier3d-simd-compat"))).default;
await RAPIER.init();
const out = process.argv[2] ?? at("website/site/art"), DEPTH = 1.5, RATE = 30, STEPS = 4, FIRST = 4, LAST = 8.6, PLACE = 500, TURN = 1024;
const { width, letters } = written("Gemma", 4.2);
const world = new RAPIER.World({ x: 0, y: -15, z: 0 });
world.timestep = 1 / RATE / STEPS;
for (const { cuts } of letters) for (const cut of cuts) {
  const hull = RAPIER.ColliderDesc.convexHull(new Float32Array(cut.flatMap(([x, y]) => [DEPTH / 2, -DEPTH / 2].flatMap(z => [x, y, z]))));
  if (hull) world.createCollider(hull.setFriction(0.5).setRestitution(0.35));
}
await Bun.write(`${out}/letters.json`, JSON.stringify({ width: +width.toFixed(3), letters: letters.map(plain) }));

world.createCollider(RAPIER.ColliderDesc.cuboid(60, 1, 60).setTranslation(0, -1, 0).setFriction(0.6).setRestitution(0.35));
for (const [x, z, turn] of [[0, 5.6, 0], [0, -6.4, 0], [21, 0, 1], [-21, 0, 1]]) world.createCollider(RAPIER.ColliderDesc.cuboid(turn ? 0.5 : 60, 40, turn ? 60 : 0.5).setTranslation(x + Math.sign(x) * 0.5, 40, z + Math.sign(z) * 0.5).setFriction(0.3).setRestitution(0.2));

let seed = 42;
const chance = () => { seed = seed + 0x6d2b79f5 | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
const kinds = [[0, 1.9], [0, 1.56], [0, 1.2], [0, 0.78], [1, 1.5], [1, 1.06]], pattern = [0, 4, 2, 5, 3, 1, 4, 2, 3, 5, 0, 3, 1, 5, 2, 4, 1, 3], frames = Math.round(LAST * RATE), opening = 96, later = 44;
const bodies = Array.from({ length: opening + later }, (_, i) => {
  const early = i < opening, near = i % 9 === 8, wing = !near && chance() < 0.24, kind = near ? [3, 5, 3, 2][i % 4] : pattern[i % pattern.length];
  const x = near ? (chance() - 0.5) * 21 : wing ? Math.sign(chance() - 0.5) * (9 + chance() * 2.4) : (chance() + chance() - 1) * 13.5, z = near ? 1.9 + chance() * 2.2 : wing ? -4.6 + chance() * 6.2 : -2.1 - chance() * 3.1;
  return { kind, x, y: early ? 8 + (i / opening) * 24 + chance() * 3 : 11, z, spin: [chance() - 0.5, chance() - 0.5, chance() - 0.5, chance() - 0.5], roll: [chance() * 5 - 2.5, chance() * 5 - 2.5, chance() * 5 - 2.5], from: early ? 0 : Math.round(RATE * (FIRST + (i - opening) / later * (LAST - FIRST - 2.6))) };
}).sort((a, b) => kinds[a.kind][0] - kinds[b.kind][0] || a.kind - b.kind || a.from - b.from);
const tracks = bodies.map(({ kind }) => Array.from({ length: kinds[kind][0] ? 7 : 3 }, () => []));
for (let frame = 0; frame < frames; frame++) {
  for (const [i, one] of bodies.entries()) {
    const [box, size] = kinds[one.kind];
    if (frame === one.from) {
      const far = Math.hypot(...one.spin), [x, y, z, w] = one.spin.map(n => n / far);
      one.body = world.createRigidBody(RAPIER.RigidBodyDesc.dynamic().setCcdEnabled(true).setTranslation(one.x, one.y, one.z).setRotation({ x, y, z, w }).setAngvel({ x: one.roll[0], y: one.roll[1], z: one.roll[2] }).setLinvel(0, one.from ? -7 : 0, 0));
      world.createCollider((box ? RAPIER.ColliderDesc.roundCuboid(size / 2 - 0.06, size / 2 - 0.06, size / 2 - 0.06, 0.06) : RAPIER.ColliderDesc.ball(size / 2)).setFriction(0.55).setRestitution(0.42).setDensity(1), one.body);
      one.body.setLinearDamping(0.16); one.body.setAngularDamping(box ? 0.5 : 3.4);
    }
    const { x, y, z } = one.body?.translation() ?? one, q = one.body?.rotation() ?? { x: 0, y: 0, z: 0, w: 1 };
    for (const [n, value] of [x, y, z].entries()) tracks[i][n].push(Math.round(value * PLACE));
    if (box) {
      const old = tracks[i].slice(3).map(track => track.at(-1) ?? 0), now = [q.x, q.y, q.z, q.w].map(value => Math.round(value * TURN)), way = old.reduce((sum, n, k) => sum + n * now[k], 0) < 0 ? -1 : 1;
      for (const [n, value] of now.entries()) tracks[i][n + 3].push(value * way);
    }
  }
  for (let i = 0; i < STEPS; i++) world.step();
}
const changes = values => values.map((value, i) => i ? value - values[i - 1] : value), bends = tracks.flat().flatMap(track => changes(changes(track))), far = bends.filter(value => Math.abs(value) > 127);
if (far.length % 2) far.push(0);
const head = new Int32Array([frames, RATE, Math.round(FIRST * RATE), bodies.length, far.length, ...bodies.flatMap(({ kind, from }) => [kinds[kind][0], Math.round(kinds[kind][1] * 1000), kind, from])]);
const body = Buffer.concat([head, new Int16Array(far), new Int8Array(bends.map(value => Math.abs(value) > 127 ? -128 : value))].map(({ buffer }) => Buffer.from(buffer)));
await Bun.write(`${out}/fall.bin`, body);
const rest = moment => Math.max(...tracks.map((track, i) => bodies[i].from > moment ? 0 : Math.hypot(...[0, 1, 2].map(n => track[n][moment] - track[n][moment - 1])))) / PLACE * RATE;
console.log({ width, frames, bodies: bodies.length, size: body.length, opening: rest(Math.round(FIRST * RATE) - 1).toFixed(2), end: rest(frames - 1).toFixed(2) });
