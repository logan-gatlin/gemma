import RAPIER from "@dimforge/rapier3d-simd-compat";

const { abs, cbrt, cos, hypot, max, min, PI, sin, sqrt } = Math, { ColliderDesc, HalfSpace, RigidBodyDesc, RigidBodyType, ShapeType, TriMeshFlags, World } = RAPIER;
const wide = 14, asleep = 13, unit = 100, density = 1e-6, thin = 0.002, most = 64, near = 1e-6, slight = 1, rolling = 1, [DONE, LOST] = [1, 2];
const ready = RAPIER.init(), worlds = new Map(), remembered = 1000;

const ways = [0, 1, 2].flatMap(axis => [1, -1].map(side => [0, 0, 0].with(axis, side)));
for (let i = 0; i < most - 6; i++) {
  const y = 1 - (2 * i + 1) / (most - 6), level = sqrt(1 - y * y), turn = i * PI * (3 - sqrt(5));
  ways.push([level * cos(turn), y, level * sin(turn)]);
}

function outermost(position) {
  const own = new Map();
  for (let i = 0; i < position.length && own.size <= most; i += 3) {
    const point = [position[i], position[i + 1], position[i + 2]];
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
  }))].map(at => [position[at], position[at + 1], position[at + 2]]);
}

function measured({ position, ends }) {
  const low = [Infinity, Infinity, Infinity], high = low.map(n => -n);
  for (let i = 0; i < position.length; i++) low[i % 3] = min(low[i % 3], position[i]), high[i % 3] = max(high[i % 3], position[i]);
  const center = low.map((n, k) => (n + high[k]) / 2), half = low.map((n, k) => (high[k] - n) / 2), slack = near * max(...half);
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
function solidOf(form, solids) {
  if (!solids.has(form.form)) solids.set(form.form, measured(form));
  if (solids.size > remembered) solids.delete(solids.keys().next().value);
  return solids.get(form.form);
}

const through = (d, [x, y, z]) => [0, 1, 2].map(k => d[k] * x + d[3 + k] * y + d[6 + k] * z);
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], minus = (a, b) => a.map((n, k) => n - b[k]);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unitOf = v => { const long = hypot(...v); return v.map(n => n / long); };
const farthest = list => list.reduce((best, v) => dot(v, v) > dot(best, best) ? v : best);

function thick(points, least) {
  const from = points[0], along = farthest(points.map(p => minus(p, from))), long = hypot(...along);
  if (!long) return null;
  const x = unitOf(along), aside = farthest(points.map(p => minus(p, from)).map(p => minus(p, x.map(n => n * dot(p, x)))));
  const y = unitOf(hypot(...aside) > near * long ? aside : cross(x, abs(x[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]));
  return [y, cross(x, y)].reduce((points, way) => {
    const spans = points.map(p => dot(p, way)), room = max(least, thin * long);
    return max(...spans) - min(...spans) >= room ? points : points.flatMap(p => [1, -1].map(side => p.map((n, k) => n + side * way[k] * room / 2)));
  }, points);
}

const sizesOf = d => [0, 3, 6].map(at => hypot(d[at], d[at + 1], d[at + 2]));
const isStraight = (d, sizes) => abs(d[3]) + abs(d[6]) + abs(d[7]) <= near * max(...sizes);
const ballOf = (form, d) => ColliderDesc.ball(form.dot * sqrt(abs(d[0] * d[4])));

function bodyShape(form, d, solids) {
  if (form.dot) return ballOf(form, d);
  const { center, half, radius, points } = solidOf(form, solids), sizes = sizesOf(d), straight = isStraight(d, sizes), middle = through(d, center);
  if (straight && radius && max(...sizes) - min(...sizes) <= near * max(...sizes)) return ColliderDesc.ball(radius * sizes[0]).setTranslation(...middle);
  if (straight && half) {
    const sides = half.map((n, k) => n * sizes[k]), least = thin * max(...sides);
    return ColliderDesc.cuboid(...sides.map(n => max(n, least))).setTranslation(...middle);
  }
  const corners = points ?? Array.from({ length: 8 }, (_, c) => center.map((n, k) => n + (c >> k & 1 ? half[k] : -half[k])));
  const solid = thick(corners.map(point => through(d, point)), form.width ?? 0);
  return solid && ColliderDesc.convexHull(Float32Array.from(solid.flat()));
}

function wallShape(form, d) {
  if (form.dot) return ballOf(form, d);
  const { position, ends, width } = form, vertices = new Float32Array(position.length);
  for (let i = 0; i < position.length; i += 3) for (let k = 0; k < 3; k++) vertices[i + k] = d[k] * position[i] + d[3 + k] * position[i + 1] + d[6 + k] * position[i + 2];
  if (!ends) return ColliderDesc.trimesh(vertices, Uint32Array.from({ length: position.length / 3 }, (_, i) => i), TriMeshFlags.FIX_INTERNAL_EDGES_TWO_SIDED | TriMeshFlags.DELETE_DEGENERATE_TRIANGLES);
  const count = position.length / 3, links = [];
  for (let i = 0; i < ends[0].length; i++) if (ends.every(list => list[i] >= 0 && list[i] < count) && ends[0][i] !== ends[1][i]) links.push(ends[0][i], ends[1][i]);
  return links.length ? ColliderDesc.polyline(vertices, Uint32Array.from(links)).setContactSkin(max(0, width) / 2 * cbrt(sizesOf(d).reduce((a, b) => a * b))) : null;
}

const point = (list, at) => ({ x: list[at], y: list[at + 1], z: list[at + 2] });
const turnAt = (list, at) => ({ x: list[at], y: list[at + 1], z: list[at + 2], w: list[at + 3] });
const same = (a, b) => a.every((n, k) => n === b[k]);
const isReal = d => d.every(Number.isFinite) && max(...sizesOf(d)) > 0;

class Room {
  constructor(solids) {
    this.solids = solids;
    this.bodies = [];
    this.walls = [];
    this.moving = new Set();
    this.world = new World({ x: 0, y: 0, z: 0 });
    this.world.lengthUnit = unit;
    this.floor = this.world.createCollider(new ColliderDesc(new HalfSpace({ x: 0, y: 1, z: 0 })));
  }

  settle({ gravity, floor, bounce, friction, seconds, wake }) {
    this.world.gravity = point(gravity, 0);
    this.world.timestep = seconds;
    if (floor !== this.level) this.floor.setTranslation({ x: 0, y: this.level = floor, z: 0 });
    if (bounce !== this.bounce || friction !== this.friction) this.world.forEachCollider(collider => {
      collider.setRestitution(bounce);
      collider.setFriction(friction);
    });
    Object.assign(this, { bounce, friction });
    if (wake) for (const { body } of this.bodies) body?.wakeUp();
  }

  dress(body, make, form, d) {
    while (body.numColliders()) this.world.removeCollider(body.collider(0), true);
    const shape = isReal(d) && make(form, d, this.solids);
    if (shape) this.world.createCollider(shape.setDensity(density).setRestitution(this.bounce).setFriction(this.friction), body);
    body.setAngularDamping(shape?.shape?.type === ShapeType.Ball ? rolling : 0);
    return !!shape;
  }

  build({ start, stretch, form, known }) {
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

  carry(walls) {
    const before = this.moving;
    this.moving = new Set();
    if (walls) this.build(walls);
    for (const wall of before) if (!this.moving.has(wall) && wall.body.isValid()) wall.body.setBodyType(RigidBodyType.Fixed, false);
  }

  gather({ from, fresh, states, stretch, form, known }) {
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

  start(pose) {
    const desc = RigidBodyDesc.dynamic().setCcdEnabled(true);
    if (!pose.every(Number.isFinite)) return desc;
    return desc.setTranslation(pose[0], pose[1], pose[2]).setRotation(turnAt(pose, 3)).setLinvel(pose[7], pose[8], pose[9]).setAngvel(point(pose, 10));
  }

  push(ways) {
    if (!ways && !this.pushed) return;
    this.pushed = !!ways;
    this.bodies.forEach((own, i) => {
      const { body, felt } = own, way = ways ? [ways[3 * i], ways[3 * i + 1], ways[3 * i + 2]] : [0, 0, 0];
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

  isFree(body) {
    const own = body.collider(0), others = [];
    let free = true;
    this.world.contactPairsWith(own, other => others.push(other));
    for (const other of others) this.world.contactPair(own, other, contact => { free &&= !contact.numContacts(); });
    return free;
  }

  read(rows) {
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
      rows[wide * i + asleep] = rests;
    });
  }
}

function step({ world, rows, walls, bodies, ways, ...settings }, solids) {
  if (!worlds.has(world)) worlds.set(world, new Room(solids));
  const room = worlds.get(world);
  room.settle(settings);
  room.carry(walls);
  if (bodies) room.gather(bodies);
  room.push(ways);
  room.world.step();
  room.read(rows);
}

function leave(world) {
  worlds.get(world)?.world.free();
  worlds.delete(world);
}

async function take(data, solids) {
  await ready;
  if (data.drop) return leave(data.world);
  const { cells, note, ...job } = data;
  let result = DONE;
  try {
    step(job, solids);
  } catch (error) {
    result = LOST;
    note.fill(0);
    new TextEncoder().encodeInto(String(error?.message ?? error), note);
  }
  Atomics.store(cells, 0, result);
  Atomics.notify(cells, 0);
  if (result === LOST) process.exit();
}
function listen(port) {
  const solids = new Map();
  port.onmessage = ({ data }) => data.port ? listen(data.port) : take(data, solids);
}
listen(self);
