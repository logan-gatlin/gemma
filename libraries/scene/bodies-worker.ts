import type { Door, Vector3 } from "@gemma/core";
import RAPIER, { type Collider, type ColliderDesc as Shape, type RigidBody as Body, type World as Space } from "@dimforge/rapier3d-simd-compat";
import type { Form } from "./bodies.ts";
import type { Bodies, Message, Order, Walls } from "./bodies-steps.ts";

type Line = ArrayLike<number>;
type Shell = Exclude<Form, { readonly dot: number }>;
type Solid = ReturnType<typeof measured>;
type Solids = Map<number, Solid>;
interface Wall { readonly name: number; readonly d: Float32Array; seat: Float32Array; readonly body: Body }
interface Own { body: Body | null; readonly pose: Float32Array; felt: Vector3; asleep: boolean }
type Desk = Door<never, Order | { readonly port: Desk }>;
declare const self: Desk;
const { abs, cbrt, cos, hypot, max, min, PI, sin, sqrt } = Math, { ColliderDesc, HalfSpace, RigidBodyDesc, RigidBodyType, ShapeType, TriMeshFlags, World } = RAPIER;
const wide = 14, asleep = 13, unit = 100, density = 1e-6, thin = 0.002, most = 64, near = 1e-6, slight = 1, rolling = 1, [DONE, LOST] = [1, 2];
const three = <T>(make: (k: number) => T): [T, T, T] => [make(0), make(1), make(2)];
const ready = RAPIER.init(), worlds = new Map<string, Room>(), remembered = 1000;

const ways = [0, 1, 2].flatMap(axis => [1, -1].map(side => three(k => k === axis ? side : 0)));
for (let i = 0; i < most - 6; i++) {
  const y = 1 - (2 * i + 1) / (most - 6), level = sqrt(1 - y * y), turn = i * PI * (3 - sqrt(5));
  ways.push([level * cos(turn), y, level * sin(turn)]);
}

function outermost(position: Float32Array): Vector3[] {
  const own = new Map<string, Vector3>();
  for (let i = 0; i < position.length && own.size <= most; i += 3) {
    const point: Vector3 = [position[i], position[i + 1], position[i + 2]];
    own.set(point.join(), point);
  }
  if (own.size <= most) return [...own.values()];
  return [...new Set(ways.map(([a, b, c]) => {
    let best = -Infinity, at = 0;
    for (let i = 0; i < position.length; i += 3) {
      const far = a * position[i] + b * position[i + 1] + c * position[i + 2];
      if (far > best) best = far, at = i;
    }
    return at;
  }))].map((at): Vector3 => [position[at], position[at + 1], position[at + 2]]);
}

function measured({ position, ends }: Shell) {
  const low = [Infinity, Infinity, Infinity], high = low.map(n => -n);
  for (let i = 0; i < position.length; i++) low[i % 3] = min(low[i % 3], position[i]), high[i % 3] = max(high[i % 3], position[i]);
  const center = three(k => (low[k] + high[k]) / 2), half = three(k => (high[k] - low[k]) / 2), slack = near * max(...half);
  let corners = 0, inner = Infinity, outer = 0;
  for (let i = 0; i < position.length; i += 3) {
    const p = [0, 1, 2].map(k => position[i + k] - center[k]), long = hypot(...p);
    inner = min(inner, long), outer = max(outer, long);
    for (let c = 0; c < 8; c++) if (p.every((n, k) => abs(n - (c >> k & 1 ? half[k] : -half[k])) <= slack)) corners |= 1 << c;
    if (!ends && i % 9 === 0) inner = min(inner, hypot(...[0, 1, 2].map(k => (position[i + k] + position[i + 3 + k] + position[i + 6 + k]) / 3 - center[k])) / 0.95);
  }
  const box = corners === 255;
  return { center, half: box ? half : null, radius: inner >= 0.98 * outer ? outer : 0, points: box ? null : outermost(position) };
}
function solidOf(form: Shell, solids: Solids) {
  const known = solids.get(form.form), made = known ?? measured(form), [oldest] = solids.keys();
  if (!known) solids.set(form.form, made);
  if (solids.size > remembered) solids.delete(oldest);
  return made;
}

const through = (d: Line, [x, y, z]: Vector3) => three(k => d[k] * x + d[3 + k] * y + d[6 + k] * z);
const dot = (a: Vector3, b: Vector3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], minus = (a: Vector3, b: Vector3) => three(k => a[k] - b[k]);
const cross = (a: Vector3, b: Vector3): Vector3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unitOf = (v: Vector3) => { const long = hypot(...v); return three(k => v[k] / long); };
const farthest = (list: readonly Vector3[]) => list.reduce((best, v) => dot(v, v) > dot(best, best) ? v : best);

function thick(points: readonly Vector3[], least: number) {
  const from = points[0], along = farthest(points.map(p => minus(p, from))), long = hypot(...along);
  if (!long) return null;
  const x = unitOf(along), aside = farthest(points.map(p => minus(p, from)).map(p => { const far = dot(p, x); return minus(p, three(k => x[k] * far)); }));
  const y = unitOf(hypot(...aside) > near * long ? aside : cross(x, abs(x[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]));
  return [y, cross(x, y)].reduce<readonly Vector3[]>((points, way) => {
    const spans = points.map(p => dot(p, way)), room = max(least, thin * long);
    return max(...spans) - min(...spans) >= room ? points : points.flatMap(p => [1, -1].map(side => three(k => p[k] + side * way[k] * room / 2)));
  }, points);
}

const sizesOf = (d: Line) => three(k => hypot(d[3 * k], d[3 * k + 1], d[3 * k + 2]));
const isStraight = (d: Line, sizes: Vector3) => abs(d[3]) + abs(d[6]) + abs(d[7]) <= near * max(...sizes);
const ballOf = (dot: number, d: Line) => ColliderDesc.ball(dot * sqrt(abs(d[0] * d[4])));

function bodyShape(form: Form, d: Line, solids: Solids) {
  if (form.dot !== undefined) return ballOf(form.dot, d);
  const { center, half, radius, points } = solidOf(form, solids), sizes = sizesOf(d), straight = isStraight(d, sizes), middle = through(d, center);
  if (straight && radius && max(...sizes) - min(...sizes) <= near * max(...sizes)) return ColliderDesc.ball(radius * sizes[0]).setTranslation(...middle);
  if (straight && half) {
    const sides = three(k => half[k] * sizes[k]), least = thin * max(...sides);
    return ColliderDesc.cuboid(...three(k => max(sides[k], least))).setTranslation(...middle);
  }
  const corners = points ?? Array.from({ length: 8 }, (_, c) => three(k => center[k] + (half?.[k] ?? 0) * (c >> k & 1 ? 1 : -1)));
  const solid = thick(corners.map(point => through(d, point)), form.width ?? 0);
  return solid && ColliderDesc.convexHull(Float32Array.from(solid.flat()));
}

function wallShape(form: Form, d: Line) {
  if (form.dot !== undefined) return ballOf(form.dot, d);
  const { position, ends, width = 0 } = form, vertices = new Float32Array(position.length);
  for (let i = 0; i < position.length; i += 3) for (let k = 0; k < 3; k++) vertices[i + k] = d[k] * position[i] + d[3 + k] * position[i + 1] + d[6 + k] * position[i + 2];
  if (!ends) return ColliderDesc.trimesh(vertices, Uint32Array.from({ length: position.length / 3 }, (_, i) => i), TriMeshFlags.FIX_INTERNAL_EDGES_TWO_SIDED | TriMeshFlags.DELETE_DEGENERATE_TRIANGLES);
  const count = position.length / 3, links: number[] = [];
  for (let i = 0; i < ends[0].length; i++) if (ends.every(list => list[i] >= 0 && list[i] < count) && ends[0][i] !== ends[1][i]) links.push(ends[0][i], ends[1][i]);
  return links.length ? ColliderDesc.polyline(vertices, Uint32Array.from(links)).setContactSkin(max(0, width) / 2 * cbrt(sizesOf(d).reduce((a, b) => a * b))) : null;
}

const point = (list: Line, at: number) => ({ x: list[at], y: list[at + 1], z: list[at + 2] });
const turnAt = (list: Line, at: number) => ({ x: list[at], y: list[at + 1], z: list[at + 2], w: list[at + 3] });
const same = (a: Float32Array, b: Line) => a.every((n, k) => n === b[k]);
const isReal = (d: Float32Array) => d.every(Number.isFinite) && max(...sizesOf(d)) > 0;

class Room {
  readonly solids: Solids;
  bodies: Own[] = [];
  readonly walls: Wall[] = [];
  moving = new Set<Wall>();
  readonly world: Space;
  readonly floor: Collider;
  level = NaN;
  bounce = NaN;
  friction = NaN;
  pushed = false;
  constructor(solids: Solids) {
    this.solids = solids;
    this.world = new World({ x: 0, y: 0, z: 0 });
    this.world.lengthUnit = unit;
    this.floor = this.world.createCollider(new ColliderDesc(new HalfSpace({ x: 0, y: 1, z: 0 })));
  }

  settle({ gravity, floor, bounce, friction, wake }: Message) {
    this.world.gravity = point(gravity, 0);
    if (floor !== this.level) this.floor.setTranslation({ x: 0, y: this.level = floor, z: 0 });
    if (bounce !== this.bounce || friction !== this.friction) this.world.forEachCollider(collider => {
      collider.setRestitution(bounce);
      collider.setFriction(friction);
    });
    Object.assign(this, { bounce, friction });
    if (wake) for (const { body } of this.bodies) body?.wakeUp();
  }

  dress(body: Body, make: (form: Form, d: Float32Array, solids: Solids) => Shape | null, form: Form | undefined, d: Float32Array) {
    while (body.numColliders()) this.world.removeCollider(body.collider(0), true);
    const shape = form && isReal(d) ? make(form, d, this.solids) : null;
    if (shape) this.world.createCollider(shape.setDensity(density).setRestitution(this.bounce).setFriction(this.friction), body);
    body.setAngularDamping(shape?.shape?.type === ShapeType.Ball ? rolling : 0);
    return !!shape;
  }

  build({ start, stretch, form, known }: Walls) {
    const forms = new Map(known.map(own => [own.form, own]));
    for (const wall of this.walls.splice(form.length)) this.world.removeRigidBody(wall.body);
    form.forEach((name, i) => {
      const d = stretch.subarray(9 * i, 9 * i + 9), seat = start.subarray(7 * i, 7 * i + 7), old = this.walls[i], place = point(seat, 0), turn = turnAt(seat, 3);
      if (old && old.name === name && same(old.d, d)) {
        if (same(old.seat, seat)) return;
        old.seat = seat;
        old.body.setBodyType(RigidBodyType.KinematicPositionBased, true);
        old.body.setNextKinematicTranslation(place);
        old.body.setNextKinematicRotation(turn);
        this.moving.add(old);
        return;
      }
      if (old) this.world.removeRigidBody(old.body);
      const real = Number.isFinite(place.x + place.y + place.z), desc = RigidBodyDesc.fixed();
      const body = this.world.createRigidBody(real ? desc.setTranslation(place.x, place.y, place.z).setRotation(turn) : desc);
      if (real && name >= 0) this.dress(body, wallShape, forms.get(name), d);
      this.walls[i] = { name, d, seat, body };
    });
  }

  carry(walls: Walls | null) {
    const before = this.moving;
    this.moving = new Set();
    if (walls) this.build(walls);
    for (const wall of before) if (!this.moving.has(wall) && wall.body.isValid()) wall.body.setBodyType(RigidBodyType.Fixed, false);
  }

  gather({ from, fresh, states, stretch, form, known }: Bodies) {
    const forms = new Map(known.map(own => [own.form, own])), old = this.bodies, left = new Set(old);
    this.bodies = Array.from(from, k => {
      left.delete(old[k]);
      return old[k];
    });
    for (const { body } of left) if (body) this.world.removeRigidBody(body);
    for (let i = 0; i < from.length; i++) if (!fresh || fresh[i]) {
      const own = this.bodies[i] ??= { body: null, pose: states.slice(wide * i, wide * i + asleep), felt: [0, 0, 0], asleep: false }, d = stretch.subarray(9 * i, 9 * i + 9);
      own.body ??= this.world.createRigidBody(this.start(own.pose));
      if (form[i] >= 0 && own.pose.every(Number.isFinite) && this.dress(own.body, bodyShape, forms.get(form[i]), d)) continue;
      this.world.removeRigidBody(own.body);
      own.body = null;
    }
  }

  start(pose: Float32Array) {
    const desc = RigidBodyDesc.dynamic().setCcdEnabled(true);
    if (!pose.every(Number.isFinite)) return desc;
    return desc.setTranslation(pose[0], pose[1], pose[2]).setRotation(turnAt(pose, 3)).setLinvel(pose[7], pose[8], pose[9]).setAngvel(point(pose, 10));
  }

  push(ways: Float32Array | null) {
    if (!ways && !this.pushed) return;
    this.pushed = !!ways;
    this.bodies.forEach((own, i) => {
      const { body, felt } = own, way: Vector3 = ways ? [ways[3 * i], ways[3 * i + 1], ways[3 * i + 2]] : [0, 0, 0];
      if (!body) return;
      if (body.isSleeping()) {
        if (hypot(...minus(way, felt)) <= slight) return;
        body.wakeUp();
      }
      own.felt = way;
      const mass = body.mass();
      body.resetForces(false);
      body.addForce({ x: mass * way[0], y: mass * way[1], z: mass * way[2] }, false);
    });
  }

  isFree(body: Body) {
    const own = body.collider(0), others: (typeof own)[] = [];
    let free = true;
    this.world.contactPairsWith(own, other => others.push(other));
    for (const other of others) this.world.contactPair(own, other, contact => { free &&= !contact.numContacts(); });
    return free;
  }

  read(rows: Float32Array) {
    this.bodies.forEach((own, i) => {
      const { body, pose } = own;
      let rests = !body || body.isSleeping();
      if (body && rests && !own.asleep && this.isFree(body)) {
        body.wakeUp();
        body.setLinvel(point(pose, 7), true);
        body.setAngvel(point(pose, 10), true);
        rests = false;
      }
      if (body && !(rests && own.asleep)) {
        const place = body.translation(), turn = body.rotation(), speed = body.linvel(), spin = body.angvel();
        pose.set([place.x, place.y, place.z, turn.x, turn.y, turn.z, turn.w, speed.x, speed.y, speed.z, spin.x, spin.y, spin.z]);
      }
      own.asleep = rests;
      rows.set(pose, wide * i);
      rows[wide * i + asleep] = Number(rests);
    });
  }
}

function step(job: Message & { readonly world: string; readonly rows: Float32Array }, solids: Solids) {
  const { world, rows, walls, bodies, ways } = job, room = worlds.get(world) ?? new Room(solids);
  worlds.set(world, room);
  room.settle(job);
  room.carry(walls);
  if (bodies) room.gather(bodies);
  room.push(ways);
  const count = Math.ceil(job.seconds * 60);
  room.world.timestep = job.seconds / count;
  for (let left = count; left > 0; left--) {
    if (count > 1) for (const { body, seat } of room.moving) {
      const p = body.translation(), q = body.rotation(), t = 1 / left;
      body.setNextKinematicTranslation({ x: p.x + (seat[0] - p.x) * t, y: p.y + (seat[1] - p.y) * t, z: p.z + (seat[2] - p.z) * t });
      const dot = seat[3] * q.x + seat[4] * q.y + seat[5] * q.z + seat[6] * q.w, sign = dot < 0 ? -1 : 1;
      const angle = Math.acos(min(1, abs(dot))), weight = (v: number) => angle < near ? v : sin(v * angle) / sin(angle), a = weight(1 - t), b = sign * weight(t);
      body.setNextKinematicRotation({ x: q.x * a + seat[3] * b, y: q.y * a + seat[4] * b, z: q.z * a + seat[5] * b, w: q.w * a + seat[6] * b });
    }
    room.world.step();
  }
  room.read(rows);
}

function leave(world: string) {
  worlds.get(world)?.world.free();
  worlds.delete(world);
}

async function take(data: Order, solids: Solids) {
  await ready;
  if (data.drop) return leave(data.world);
  const { cells, note, ...job } = data;
  let result = DONE;
  try {
    step(job, solids);
  } catch (error) {
    result = LOST;
    note.fill(0);
    new TextEncoder().encodeInto(String((error as Partial<Error> | null)?.message ?? error), note);
  }
  Atomics.store(cells, 0, result);
  Atomics.notify(cells, 0);
  if (result === LOST) process.exit();
}
function listen(port: Desk) {
  const solids: Solids = new Map();
  port.onmessage = ({ data }) => "port" in data ? listen(data.port) : take(data, solids);
}
listen(self);
