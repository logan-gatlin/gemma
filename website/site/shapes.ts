export interface Letter { rings: number[][]; cuts: number[] }
export interface Shape { spots: Float32Array<ArrayBuffer>; ways: Float32Array<ArrayBuffer> }
const { sin, cos, PI, hypot, sign, sqrt } = Math;
const packed = (spots: number[], ways: number[]): Shape => ({ spots: new Float32Array(spots), ways: new Float32Array(ways) });

export function box(fine = 4) {
  const spots: number[] = [], ways: number[] = [], side = [...Array.from({ length: fine + 1 }, (_, i) => [-1, i / fine - 1]), ...Array.from({ length: fine + 1 }, (_, i) => [1, i / fine])];
  for (let axis = 0; axis < 3; axis++) for (const face of [1, -1]) {
    const corner = ([u, a]: number[], [v, b]: number[]) => {
      const spot = [], way = [], [x, y] = [a, b].map(n => Math.tan(n * PI / 4)), far = hypot(x, y, 1);
      spot[axis] = face / 2; spot[(axis + 1) % 3] = u * face / 2; spot[(axis + 2) % 3] = v / 2;
      way[axis] = face / far; way[(axis + 1) % 3] = x * face / far; way[(axis + 2) % 3] = y / far;
      spots.push(...spot); ways.push(...way);
    };
    for (let i = 0; i + 1 < side.length; i++) for (let j = 0; j + 1 < side.length; j++) for (const [a, b] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) corner(side[i + a], side[j + b]);
  }
  return { ...packed(spots, ways), round: true };
}

export function turned(line: number[][], turns: number) {
  const spots: number[] = [], ways: number[] = [], way = line.map((_, i) => {
    const [a, b] = [line[Math.max(0, i - 1)], line[Math.min(line.length - 1, i + 1)]], x = b[1] - a[1], y = a[0] - b[0], far = hypot(x, y) || 1;
    return [-x / far, -y / far];
  });
  const put = (i: number, j: number) => { const b = 2 * PI * j / turns; spots.push(line[i][0] * cos(b), line[i][1], line[i][0] * sin(b)); ways.push(way[i][0] * cos(b), way[i][1], way[i][0] * sin(b)); };
  for (let i = 0; i + 1 < line.length; i++) for (let j = 0; j < turns; j++) for (const [a, b] of [[0, 0], [1, 1], [1, 0], [0, 0], [0, 1], [1, 1]]) put(i + a, j + b);
  return packed(spots, ways);
}
export const ball = (rows = 30, turns = 48) => {
  const made = turned(Array.from({ length: rows + 1 }, (_, i) => [sin(PI * i / rows) / 2, cos(PI * i / rows) / 2]), turns);
  return { ...made, ways: made.spots.map(n => n * 2) };
};

export function insets(ring: number[][], bevel: number, steps = 30) {
  const n = ring.length, ways = ring.map(([x, y], i) => { const [a, b] = ring[(i + 1) % n], far = hypot(a - x, b - y) || 1; return [(a - x) / far, (b - y) / far]; }), spots = ring.map(([x, y], i) => ({ x, y, to: i, all: [i] }));
  for (let step = 0; step < steps; step++) {
    for (const [k, one] of spots.entries()) {
      const [a, b] = ways[spots.at(k - 1)!.to], [c, d] = ways[one.to], by = bevel / steps / Math.max(0.2, 1 + a * c + b * d);
      one.x -= (b + d) * by; one.y += (a + c) * by;
    }
    for (let k = 0; k < spots.length && spots.length > 3;) {
      const one = spots[k], next = spots[(k + 1) % spots.length], [a, b] = ways[one.to];
      if ((next.x - one.x) * a + (next.y - one.y) * b > 0) { k++; continue; }
      Object.assign(one, { x: (one.x + next.x) / 2, y: (one.y + next.y) / 2, to: next.to, all: [...one.all, ...next.all] });
      spots.splice((k + 1) % spots.length, 1);
      k = Math.max(0, k - 1);
    }
  }
  const inner: number[][] = [];
  for (const { x, y, all } of spots) for (const i of all) inner[i] = [x, y];
  return inner;
}
export function word({ letters }: { letters: Letter[] }, deep: number, bevel: number, fine = 5) {
  return letters.map(({ rings, cuts }) => {
    const spots: number[] = [], ways: number[] = [], inner: number[][] = [];
    const put = (p: number[], z: number, way: number[]) => { spots.push(p[0], p[1], z); ways.push(...way); };
    const steps = Array.from({ length: fine + 1 }, (_, i) => { const a = PI / 2 * i / fine; return [bevel * (1 - cos(a)), deep / 2 - bevel + bevel * sin(a), cos(a), sin(a)]; });
    for (const flat of rings) {
      const ring = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]), n = ring.length;
      const face = (i: number) => { const a = ring[(i + n) % n], b = ring[(i + 1 + n) % n], far = hypot(b[0] - a[0], b[1] - a[1]) || 1; return [(b[1] - a[1]) / far, (a[0] - b[0]) / far]; };
      const mean = (a: number[], b: number[]) => { const x = a[0] + b[0], y = a[1] + b[1], far = hypot(x, y) || 1; return [x / far, y / far]; };
      const deepest = insets(ring, bevel), inset = ring.map((p, i) => (d: number) => [0, 1].map(k => p[k] + (deepest[i][k] - p[k]) * d / bevel));
      inner.push(...inset.map(at => at(bevel)));
      for (let i = 0; i < n; i++) {
        const j = (i + 1) % n, own = face(i), bent = (other: number[]) => own[0] * other[0] + own[1] * other[1] < 0.8 ? own : mean(own, other), from = bent(face(i - 1)), to = bent(face(i + 1));
        const wall = (one: number[], two: number[], back = false) => {
          const [a, b, c, d] = ([[i, one, from], [j, one, to], [j, two, to], [i, two, from]] as const).map(([k, [d, z, out, up], way]): Parameters<typeof put> => [inset[k](d), back ? -z : z, [way[0] * out, way[1] * out, back ? -up : up]]);
          for (const corner of back ? [a, c, b, a, d, c] : [a, b, c, a, c, d]) put(...corner);
        };
        for (let k = 0; k < fine; k++) { wall(steps[k], steps[k + 1]); if (k === 0) wall(steps[0], steps[fine], true); }
        const [a, b, z] = [ring[i], ring[j], steps[0][1]];
        for (const [p, side, way] of [[a, z, from], [a, -z, from], [b, -z, to], [a, z, from], [b, -z, to], [b, z, to]] as const) put(p, side, [...way, 0]);
      }
    }
    for (let i = 0; i < cuts.length; i += 3) for (const [z, order] of [[deep / 2, [0, 1, 2]], [-deep / 2, [0, 2, 1]]] as const) for (const k of order) put(inner[cuts[i + k]], z, [0, 0, sign(z)]);
    return packed(spots, ways);
  });
}
export const joined = (parts: Shape[]) => packed(parts.flatMap(({ spots }) => [...spots]), parts.flatMap(({ ways }) => [...ways]));

export function cord(line: number[][], wide: number, sides = 6) {
  const count = line.length, across = 3 * sides + 3, turns = Array.from({ length: sides + 1 }, (_, j) => [cos(2 * PI * j / sides), sin(2 * PI * j / sides)]);
  const ringed = [new Float32Array(count * across), new Float32Array(count * across)], [spot, way] = ringed;
  let at = 0, x = 1, y = 0, z = 0;
  for (let i = 0; i < count; i++) {
    const p = line[i], a = line[Math.max(0, i - 1)], b = line[Math.min(count - 1, i + 1)];
    let u = b[0] - a[0], v = b[1] - a[1], w = b[2] - a[2], far = sqrt(u * u + v * v + w * w) || 1;
    u /= far; v /= far; w /= far;
    far = x * u + y * v + z * w; x -= far * u; y -= far * v; z -= far * w;
    far = sqrt(x * x + y * y + z * z) || 1; x /= far; y /= far; z /= far;
    const up = [v * z - w * y, w * x - u * z, u * y - v * x];
    for (const [c, s] of turns) for (let k = 0; k < 3; k++, at++) { way[at] = (k ? k > 1 ? z : y : x) * c + up[k] * s; spot[at] = p[k] + way[at] * wide; }
  }
  const [spots, ways] = ringed.map(from => {
    const all = new Float32Array((count - 1) * sides * 18);
    for (let i = 0, at = 0; i + 1 < count; i++) for (let j = 0; j < sides; j++) {
      const p = i * across + 3 * j, q = p + across;
      for (const corner of [p, p + 3, q + 3, p, q + 3, q]) { all[at++] = from[corner]; all[at++] = from[corner + 1]; all[at++] = from[corner + 2]; }
    }
    return all;
  });
  return { spots, ways };
}
