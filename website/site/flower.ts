const NS = "http://www.w3.org/2000/svg", { PI, sin, cos, hypot, max, min } = Math;
export const paper = { red: "#ff5638", orange: "#ff932e", yellow: "#ffc52e", green: "#12a06b", sky: "#8bd7f3", royal: "#2b5cf0", pink: "#ffb0c6", violet: "#8a5ff2", cream: "#f7edd8", ink: "#14161b" };
const cuts = [[142, 92, 48, 42, 72], [144, 94, 70, 46, 72], [146, 95, 88, 38, 64], [150, 97, 98, 32, 56], [154, 101, 106, 28, 50], [162, 108, 114, 26, 43], [170, 115, 122, 24, 37]];
const heart = 47, hair = 1.6, root = 24, rim = 4, drop = 8, words = 12.5, picture = 0.36;
export interface Petal {
  id: string; color: keyof typeof paper; art?: keyof typeof arts; word: string; more: string;
  href: string; says: string; pick(event: MouseEvent): void;
}
export const looks = { basics: ["cream", "knob"], data: ["sky", "folder"], math: ["yellow", "signs"], signals: ["pink", "pulse"], motion: ["violet", "pendulum"], devices: ["green", "keys"], graphics: ["orange", "picture"], scene: ["royal", "cube"], sound: ["red", "speaker"] } as const;
export const bud = (ids: (keyof typeof looks)[]) => ids.map((id, i) => `<ellipse rx="4.600" ry="7.500" cy="-10.500" transform="rotate(${360 * i / ids.length})" fill="${paper[looks[id][0]]}" stroke="${paper.ink}" stroke-width="1.200"/>`).join("") + `<circle r="4.500" fill="${paper.ink}"/>`;
export const wording = (color: string) => ["red", "royal", "green", "violet"].includes(color) ? paper.cream : paper.ink;
const { red, yellow, green, sky, royal, cream, ink } = paper;
const bar = (color: string, x: number, y: number, w: number, h: number, r = 3) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${color}"/>`;
const disc = (color: string, x: number, y: number, r: number) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${color}"/>`;
const cut = (color: string, ...points: string[]) => `<path d="M${points.join("L")}Z" fill="${color}"/>`;
const swing = (degrees: number, x: number, y: number, inside: string) => `<g class="sways" style="transform-origin:${x}px ${y}px;--sway:${degrees}deg">${inside}</g>`;
const hop = (x: number, y: number, inside: string) => `<g class="hops" style="--x:${x}px;--y:${y}px">${inside}</g>`;
const arts = {
  picture: () => bar(cream, 13, 15, 74, 58, 4) + bar(royal, 19, 21, 62, 46, 0) + hop(0, -6, disc(yellow, 64, 34, 8)) + cut(green, "19 67", "19 58", "38 36", "58 67") + cut(sky, "44 67", "62 47", "81 62", "81 67"),
  cube: () => cut(cream, "50 9", "83 27", "50 45", "17 27") + cut(red, "17 27", "50 45", "50 82", "17 64") + cut(ink, "83 27", "83 64", "50 82", "50 45") + hop(6, -6, disc(yellow, 50, 27, 8)),
  pendulum: () => bar(ink, 26, 8, 48, 9, 2) + swing(-46, 50, 12, bar(ink, 47.5, 12, 5, 46, 0) + disc(red, 50, 62, 14) + disc(cream, 50, 62, 5)),
  speaker: () => bar(ink, 24, 8, 52, 72, 6) + disc(red, 50, 54, 20) + disc(cream, 50, 54, 8) + disc(yellow, 50, 21, 7),
  knob: () => disc(ink, 50, 45, 34) + disc(cream, 50, 45, 26) + swing(110, 50, 45, bar(red, 46.5, 17, 7, 24, 2)),
  keys: () => bar(ink, 11, 18, 78, 52, 4) + [0, 1, 2, 3].map(i => i === 1 ? hop(0, 5, bar(yellow, 15 + 18 * i, 22, 16, 44, 2)) : bar(cream, 15 + 18 * i, 22, 16, 44, 2)).join("") + bar(ink, 27, 22, 10, 25, 0) + bar(ink, 63, 22, 10, 25, 0),
  folder: () => bar(ink, 14, 16, 34, 20, 4) + bar(ink, 14, 24, 70, 48, 4) + hop(0, -9, bar(cream, 24, 22, 48, 34, 2) + bar(ink, 30, 29, 26, 4, 0) + bar(ink, 30, 37, 34, 4, 0)) + cut(red, "8 40", "78 40", "88 74", "18 74"),
  signs: () => disc(ink, 32, 32, 22) + bar(yellow, 20, 28.5, 24, 7, 0) + bar(yellow, 28.5, 20, 7, 24, 0) + swing(90, 67, 59, disc(red, 67, 59, 21) + bar(cream, 56, 55.5, 22, 7, 0)),
  pulse: () => bar(ink, 8, 60, 26, 10, 0) + bar(ink, 26, 24, 10, 46, 0) + bar(ink, 26, 24, 46, 10, 0) + bar(ink, 64, 24, 10, 46, 0) + bar(ink, 64, 60, 28, 10, 0) + hop(14, 0, disc(red, 42, 29, 12)),
};
function petal([tip, , side, bend, broad]: number[], count: number, out = 0) {
  const half = PI / max(2, count), s = sin(half), c = cos(half), at = (far: number) => [far * c + hair * s, far * s - hair * c], from = at(side), over = at(side + bend), edge = [at(root)];
  for (let n = 0; n <= 20; n++) {
    const t = n / 20, u = 1 - t;
    edge.push([0, 1].map(i => u * u * (u * from[i] + 3 * t * over[i]) + t * t * (3 * u * [tip, broad][i] + t * [tip, 0][i])));
  }
  const all = [...edge, ...edge.slice(0, -1).reverse().map(([x, y]) => [x, -y])];
  if (!out) return all;
  return all.map(([x, y], n) => {
    const a = all[max(0, n - 1)], b = all[min(all.length - 1, n + 1)], dx = b[0] - a[0], dy = b[1] - a[1], far = max(0.01, hypot(dx, dy));
    return [x - out * dy / far, y + out * dx / far];
  });
}
const trail = (points: number[][]) => "M" + points.map(([x, y]) => x.toFixed(2) + " " + y.toFixed(2)).join("L") + "Z";
const make = <K extends keyof SVGElementTagNameMap>(name: K, given: Record<string, string | number> = {}, into?: SVGElement, inside?: string) => { const at = document.createElementNS(NS, name); for (const [key, value] of Object.entries(given)) at.setAttribute(key, String(value)); if (inside) at.innerHTML = inside; into?.append(at); return at; };
const drawn = (art: keyof typeof arts, color: string) => arts[art]().replaceAll(`"${color}"`, `"${color === cream ? yellow : cream}"`);

export function flower(petals: Petal[], core: Petal, { still = false, start = -PI / 2 } = {}) {
  const count = petals.length, shape = cuts[max(2, min(8, count)) - 2], [tip, word] = shape, reach = tip * 1.12 + drop;
  const svg = make("svg", { viewBox: `${-reach} ${-reach} ${2 * reach} ${2 * reach}`, class: "flower" }), shade = make("g", { transform: `translate(0 ${drop})`, opacity: 0.35 }, svg), rims = make("g", {}, svg), tops = make("g", {}, svg), marks = make("g", { "pointer-events": "none" }, svg), middle = make("g", {}, svg);
  const lay: { one: Petal; i: number; way: number; hub?: boolean }[] = [...petals.map((one, i) => ({ one, way: start + 2 * PI * i / count, i })), { one: core, way: 0, hub: true, i: count }];
  const parts = lay.map(({ one, way, hub, i }) => {
    const color = paper[one.color], a = way * 180 / PI;
    const draw = (into: SVGElement, out: number, given: Record<string, string | number>) => hub ? make("circle", { r: heart + out, ...given }, into) : make("path", { d: trail(petal(shape, count, out)), ...given }, into);
    const under = [draw(shade, rim, { fill: ink }), draw(rims, rim, { fill: ink })], link = make("a", { href: one.href, "aria-label": one.says }, hub ? middle : tops), top = draw(link, 0, { fill: color });
    const mark = draw(hub ? middle : marks, 2, { fill: "none", stroke: cream, "stroke-width": 4, "stroke-linejoin": "round", visibility: "hidden" });
    const spot = hub ? [0, 0] : [1.03 * word * cos(way), 1.03 * word * sin(way)], label = make("g", {}, link);
    if (one.art) make("g", { transform: `translate(${-50 * picture} -33) scale(${picture})` }, label, drawn(one.art, color));
    const text = (y: number, size: number, said: string) => { make("text", { y, "text-anchor": "middle", "font-size": size, fill: wording(one.color) }, label).textContent = said; };
    if (hub) { text(6, 31, one.more); text(23, 14, one.word); } else { text(16, words, one.word); text(29, words * 0.88, one.more); }
    return { one, link, label, mark, i, hub, spot, all: [...under, top, mark], base: hub ? "" : `rotate(${a})`, open: still ? 1 : 0, speed: 0, lit: 0, pace: 0 };
  });
  type Part = typeof parts[number];
  let to = still ? 1 : 0, over: Part | null = null, picked: Part | null = null, begun = 0, asked = 0, last = 0;
  const goal = (part: Part) => part === picked ? 1 : part === over ? 0.7 : 0;
  const spring = (at: number, speed: number, goal: number, [stiff, loose]: number[], by: number) => { for (let i = 0; i < 4; i++) { speed += (stiff * (goal - at) - loose * speed) * by / 4; at += speed * by / 4; } return [at, speed]; };
  function pose() {
    for (const { open, lit, hub, all, base, label, link, spot: [x, y] } of parts) {
      const long = max(0, open) * (1 + (hub ? 0.06 : 0.1) * max(0, lit)), turn = hub ? 0 : 1.4 * (open - 1) * 180 / PI, out = hub ? 1 : 1 + 0.08 * max(0, lit);
      for (const at of all) at.setAttribute("transform", `rotate(${turn}) ${base} scale(${long || 0.0001})`);
      label.setAttribute("transform", `translate(${x * out} ${y * out})`);
      label.style.opacity = String(max(0, min(1, open * 3 - 2)));
      link.style.pointerEvents = open > 0.6 ? "" : "none";
    }
    svg.classList.toggle("shut", parts.every(({ open }) => open < 0.02));
  }
  function step(now: number) {
    const by = min(0.033, (now - (last || now - 16)) / 1000); last = now;
    let rests = true;
    for (const part of parts) {
      const due = !to || now - begun >= 14 * part.i;
      if (due) [part.open, part.speed] = spring(part.open, part.speed, to, to ? [520, 32] : [700, 53], by);
      [part.lit, part.pace] = spring(part.lit, part.pace, goal(part), [620, 33], by);
      rests &&= due && Math.abs(part.open - to) + Math.abs(part.speed) * 0.02 + Math.abs(part.lit - goal(part)) + Math.abs(part.pace) * 0.02 < 0.002;
    }
    pose();
    asked = rests ? (last = 0) : requestAnimationFrame(step);
  }
  const wake = () => { if (still) { for (const part of parts) part.open = to, part.lit = goal(part); return pose(); } asked ||= requestAnimationFrame(step); };
  for (const part of parts) {
    const light = (on: boolean) => { over = on ? part : over === part ? null : over; part.link.classList.toggle("lit", on); wake(); };
    for (const [name, on] of [["pointerenter", true], ["pointerleave", false], ["focus", true], ["blur", false]] as const) part.link.addEventListener(name, () => light(on));
    part.link.addEventListener("click", event => { event.preventDefault(); part.one.pick(event); });
  }
  pose();
  return {
    el: svg, reach,
    open() { to = 1; begun = performance.now(); wake(); },
    close() { to = 0; over = null; wake(); },
    pick(id?: string) {
      picked = parts.find(({ one }) => one.id === id) ?? null;
      for (const part of parts) { part.mark.setAttribute("visibility", part === picked ? "visible" : "hidden"); part.link.toggleAttribute("aria-current", part === picked); }
      wake();
    },
  };
}
