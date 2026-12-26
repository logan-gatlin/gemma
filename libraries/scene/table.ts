import { gp, instruments, ui, type Face, type Numbers, type Tools, type Transform, type Vector2 } from "@gemma/core";

type Figure = Parameters<Tools["number"]>[1];
type Turn = keyof typeof signs;
export const tidy = (n: number) => Number(n.toPrecision(12)) || 0;
export const snap = (n: number, step: number) => tidy(Math.round(n / step) * step);
export const free = (connected: readonly string[], key: string) => !connected.includes(key);

export const needed = ({ position, pivot }: { readonly position: Numbers; readonly pivot: Numbers }, reach: Numbers) =>
  position.reduce((n, p, i) => Math.max(n, Math.abs(p + pivot[i]) / reach[i], Math.abs(pivot[i]) / 3), 0);

export const shrink = (scale: Numbers, limit: number) => Math.min(1, limit / Math.max(...scale.map(Math.abs), 1e-9));

export const windowHeight = 28;
function cells(p: Tools, left: number, y: number, parts: readonly (readonly [letter: string, value: number | null | undefined, unit?: string])[], options: Figure) {
  const cell = (p.width - left - 1) / parts.length, peers = parts.map(([, value]) => value ?? null).filter(value => value !== null);
  parts.forEach(([letter, value, unit], i) => {
    const x = left + i * cell;
    if (i) p.line(x - 7, y + 8, x - 7, y + windowHeight - 8, "#48605e");
    p.number(value ?? null, { x, y: y + windowHeight / 2, width: cell - 12, label: letter, unit, peers, ...options });
  });
}
export function coordinates(p: Tools, y: number, values: Numbers | null | undefined, count: number, { fault, note }: { readonly fault?: string | null; readonly note?: string | null } = {}) {
  p.well(0, y, p.width, windowHeight);
  if (fault || note) return p.text(fault || note || "", p.width - 10, y + 18.5, fault ? instruments.red : instruments.low, 13, "end", p.width - 21);
  cells(p, 11, y, Array.from({ length: count }, (_, i) => ["XYZ"[i], values?.[i]]), { size: 16, digits: 6 });
}

export function whole(p: Tools, y: number, held: Transform | null | undefined, solid: boolean) {
  const lengths = held && [held.x, held.y, ...(held.z ? [held.z] : [])].map(axis => Number(Math.hypot(...axis).toPrecision(6)));
  const angle = held && tidy(Math.round(Math.atan2(held.x[1], held.x[0]) * 18000 / Math.PI) / 100), at: Numbers = held?.origin ?? [];
  p.well(0, y, p.width, windowHeight);
  cells(p, 11, y, [["X", at[0]], ["Y", at[1]], solid ? ["Z", at[2]] : ["∠", angle, "°"], ["×", lengths && Math.max(...lengths)]],
    { size: 13, digits: 5 });
}

export function tag(p: Tools, [x, y]: Vector2, width: number, value: number | null, { ink, locked, size = 12, digits = 4, unit }: { readonly ink: string; readonly locked?: boolean; readonly size?: number; readonly digits?: number; readonly unit?: string }) {
  p.draw.rect(x - width / 2, y - 9, width, 18, { radius: 3, fill: locked ? "#101c20" : "#fffdf2", stroke: locked ? "#0c1517" : ink });
  p.number(value, { x: x - width / 2 + 2, y, width: width - 4, align: "middle", size, digits, unit, color: locked ? instruments.mint : ink });
}

export const setting = (key: string, i: number | undefined, width: number, height: number) => ui.number(key, {
  ...i !== undefined && { path: [i], label: "XYZ"[i] }, step: key === "scale" ? 0.01 : 1, ...key === "rotation" && { unit: "°" }, width, height,
});

type Sign = (p: Tools, x: number, y: number, ink: string) => void;
const signs: Readonly<Record<"position" | "rotation" | "scale" | "pivot", Sign>> = {
  position: ({ path }, x, y, ink) => {
    path(`M${x - 8} ${y}h16M${x} ${y - 8}v16`, ink, 1.6);
    path(`M${x - 6} ${y - 2.5}l-2.5 2.5 2.5 2.5M${x + 6} ${y - 2.5}l2.5 2.5-2.5 2.5M${x - 2.5} ${y - 6}l2.5-2.5 2.5 2.5M${x - 2.5} ${y + 6}l2.5 2.5 2.5-2.5`, ink, 1.6);
  },
  rotation: ({ path }, x, y, ink) => path(`M${x + 7} ${y + 1}A7 7 0 1 1 ${x + 3.5} ${y - 6}M${x + 0.5} ${y - 9}l3.4 3-3.6 2.8`, ink, 1.6),
  scale: ({ path }, x, y, ink) => {
    path(`M${x - 7.5} ${y - 0.5}h8v8h-8Z`, ink, 1.6);
    path(`M${x + 2} ${y - 2}l5.5-5.5M${x + 3} ${y - 7.7}h4.7v4.7`, ink, 1.6);
  },
  pivot: ({ draw, path }, x, y, ink) => {
    draw.circle(x, y, 5, { stroke: ink, strokeWidth: 1.6 });
    path(`M${x - 9} ${y}h6M${x + 3} ${y}h6M${x} ${y - 9}v6M${x} ${y + 3}v6`, ink, 1.6);
  },
};
export function header(key: Turn, width: number, height: number) {
  return ui.fixed(width, height, instruments.face(width, height, p => {
    p.draw.rect(0, 0, width, height, { fill: gp.linear("#f2f5f4", "#b2bcbc") });
    signs[key](p, 20, height / 2, instruments.ink);
    p.screw(width - 12, height / 2, 3.5);
  }));
}

export const rail = (context: Face, keys: readonly Turn[], width: number, height: number) => ui.column(keys.flatMap(key => {
  const value = context.config[key];
  if (!Array.isArray(value)) return [setting(key, undefined, width, instruments.jack)];
  return [ui.ports(header(key, width, height), { input: key }), ...value.map((_, i) => setting(key, i, width, height))];
}), { gap: "joined" });
