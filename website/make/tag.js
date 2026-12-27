import { plain, shaped, written } from "./cut.js";
import { at } from "./kinds.js";

const { cos, hypot, PI, sin, tan, atan2 } = Math;
const corners = [[-1.8, -4.75, 0.3], [1.8, -4.75, 0.3], [1.8, -0.5, 0.45], [0.72, 0.8, 0.45], [-0.72, 0.8, 0.45], [-1.8, -0.5, 0.45]];
const edge = corners.flatMap(([x, y, r], i) => {
  const ways = [corners.at(i - 1), corners[(i + 1) % corners.length]].map(([a, b]) => { const far = hypot(a - x, b - y); return [(a - x) / far, (b - y) / far]; });
  const half = Math.acos(ways[0][0] * ways[1][0] + ways[0][1] * ways[1][1]) / 2, back = r / tan(half), middle = [0, 1].map(k => ways[0][k] + ways[1][k]), deep = r / sin(half) / hypot(...middle);
  const [cx, cy] = [x + middle[0] * deep, y + middle[1] * deep], [from, to] = ways.map(([a, b]) => atan2(y + b * back - cy, x + a * back - cx)), sweep = ((to - from + 3 * PI) % (2 * PI)) - PI;
  return Array.from({ length: 13 }, (_, k) => [cx + r * cos(from + sweep * k / 12), cy + r * sin(from + sweep * k / 12)]);
});
const hole = Array.from({ length: 40 }, (_, i) => [0.3 * cos(2 * PI * i / 40), 0.3 * sin(2 * PI * i / 40)]);
const out = process.argv[2] ?? at("website/site/art");
await Bun.write(`${out}/tag.json`, JSON.stringify({ plate: [plain(shaped([edge, hole]))], front: written("$0", 2.6, -3.42).letters.map(plain), back: written("MIT", 1.66, -3.1).letters.map(plain) }));
const lines = name => name.split("\n").map(line => { const { width, letters } = written(line, 1000, 0, { slack: 1.5 }); return { width: Math.round(width), rings: letters.flatMap(({ rings }) => rings.map(ring => ring.flatMap(point => point.map(Math.round)))) }; });
await Bun.write(`${out}/names.json`, JSON.stringify(["JSON", "JavaScript", "WGSL", "ES\nModules"].map(lines)));
