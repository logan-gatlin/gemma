const NS = "http://www.w3.org/2000/svg";
const random = seed => () => (seed = Math.imul(seed ^ seed >>> 15, 2246822519) + 0x9e3779b9 | 0, ((seed ^ seed >>> 13) >>> 0) / 4294967296);
const mix = (a, b, t) => "#" + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - t) + parseInt(b.slice(i, i + 2), 16) * t).toString(16).padStart(2, "0")).join("");

function rose([dark, mid, light], seed) {
  const next = random(seed), parts = [];
  const blade = (turn, long, wide, tone) => {
    const c = Math.cos(turn), s = Math.sin(turn), at = (u, v) => (100 + u * s + v * c).toFixed(1) + " " + (100 - u * c + v * s).toFixed(1);
    const a = 0.72 + 0.12 * next(), flank = (color, side) => parts.push(`<path d="M${at(6, 0)}L${at(long * 0.3, side * wide * 0.8)}L${at(long * a, side * wide)}L${at(long, side * wide * 0.42)}L${at(long, 0)}Z" fill="${color}"/>`);
    const lit = 0.5 + 0.5 * Math.cos(turn + 0.8);
    flank(mix(dark, mid, 0.25 + 0.5 * lit * tone), 1);
    flank(mix(mid, light, 0.15 + 0.75 * lit * tone), -1);
    parts.push(`<path d="M${at(long, -wide * 0.42)}L${at(long, wide * 0.42)}L${at(long * 0.93, wide * 0.36)}L${at(long * 0.93, -wide * 0.36)}Z" fill="${mix(mid, light, 0.95)}"/>`);
  };
  for (const [count, long, wide, tone] of [[11, 92, 25, 0.55], [9, 70, 21, 0.8], [7, 48, 17, 1], [5, 28, 12, 1.15]]) {
    const start = next() * 6.28, order = Array.from({ length: count }, (_, i) => i).sort(() => next() - 0.5);
    for (const i of order) blade(start + (i + 0.35 * (next() - 0.5)) * 6.283 / count, long * (0.86 + 0.16 * next()), wide * (0.85 + 0.3 * next()), tone);
  }
  return parts.join("");
}
function cubes([dark, mid, light], seed) {
  const next = random(seed), parts = [], cube = (x, y, r, t) => {
    const p = i => (x + r * Math.sin(t + i * Math.PI / 3)).toFixed(1) + " " + (y - r * Math.cos(t + i * Math.PI / 3)).toFixed(1), m = `${x} ${y}`;
    parts.push(`<path d="M${p(0)}L${p(1)}L${m}L${p(5)}Z" fill="${light}"/><path d="M${p(1)}L${p(2)}L${p(3)}L${m}Z" fill="${dark}"/><path d="M${p(3)}L${p(4)}L${p(5)}L${m}Z" fill="${mid}"/>`);
  };
  for (const [x, y, r] of [[52, 62, 30], [146, 58, 26], [100, 74, 46], [44, 118, 34], [156, 116, 36], [104, 134, 52], [66, 158, 22], [150, 162, 20]]) cube(x, y, r, 0.1 * (next() - 0.5));
  return parts.join("");
}
function points([dark, mid, light], seed) {
  const next = random(seed), parts = [];
  for (const [x, y, turn, long, wide] of [[70, 170, -0.5, 78, 13], [132, 172, 0.52, 74, 14], [54, 176, -0.86, 50, 11], [148, 178, 0.9, 46, 11], [86, 178, -0.2, 118, 17], [118, 180, 0.2, 104, 18], [102, 184, 0.02, 146, 21], [74, 186, -0.42, 56, 14], [130, 188, 0.4, 58, 15]]) {
    const c = Math.cos(turn), s = Math.sin(turn), at = (u, v) => (x + u * s + v * c).toFixed(1) + " " + (y - u * c + v * s).toFixed(1), far = long * (0.94 + 0.12 * next()), neck = far - wide * 1.5, peak = wide * (next() - 0.5) * 0.5;
    parts.push(`<path d="M${at(0, -wide)}L${at(neck, -wide)}L${at(neck - wide * 0.4, -wide * 0.2)}L${at(0, -wide * 0.2)}Z" fill="${light}"/><path d="M${at(0, -wide * 0.2)}L${at(neck - wide * 0.4, -wide * 0.2)}L${at(neck, wide)}L${at(0, wide)}Z" fill="${dark}"/><path d="M${at(neck, -wide)}L${at(far, peak)}L${at(neck - wide * 0.4, -wide * 0.2)}Z" fill="${mix(light, "#ffffff", 0.45)}"/><path d="M${at(neck, wide)}L${at(far, peak)}L${at(neck - wide * 0.4, -wide * 0.2)}Z" fill="${mid}"/>`);
  }
  return parts.join("");
}
const known = { Barium: [["#1f7a46", "#58b974", "#c9f2bd"], rose, 11], Caesium: [["#1b5f94", "#4aa3da", "#c4ecff"], cubes, 5] };
const looks = [["#8f2f16", "#ee7447", "#ffd2b0"], ["#8a5a00", "#eab02c", "#fff0b4"], ["#0d6b5c", "#3bb8a0", "#c3f5e4"], ["#92294f", "#ec7a9f", "#ffd9e4"], ["#1f7a46", "#58b974", "#c9f2bd"], ["#1b5f94", "#4aa3da", "#c4ecff"], ["#5b3f9e", "#9c80e6", "#e2d8ff"]];
export function mineral(name, host) {
  const mark = [...name].reduce((sum, letter) => Math.imul(sum, 31) + letter.charCodeAt() >>> 0, 7), [colors, draw, seed] = known[name] ?? [looks[mark % looks.length], [points, cubes, rose][(mark >>> 5) % 3], mark];
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 200 200"); svg.setAttribute("aria-hidden", "true"); svg.innerHTML = draw(colors, seed);
  host.replaceChildren(svg);
}
