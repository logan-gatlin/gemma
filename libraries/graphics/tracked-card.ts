import { gp, instruments, readBuffer, ui, type Face, type Numbers, type Picture, type Points, type Size, type Table, type Vector2, type Vector3 } from "@gemma/core";
import { offer, work, workHeight, type About, type Progress } from "./model-card.ts";
import type { Part } from "./onnx-files.ts";

const { amber, dim, ink, ivory, low, mint } = instruments, dark = "#0b1013c0", rim = 5, strip = 46;
const { max, min, round } = Math;

export const wide = 266, gap = 7, glass = { width: wide, height: 154 };

export type Joints = Points<{ readonly position: Vector3 }>;
export interface Figure { readonly list: Joints; readonly lit: Numbers; readonly tag: string }
export interface Sheet {
  readonly at: readonly Vector2[]; readonly names: readonly string[]; readonly seen: boolean; readonly picked: readonly string[];
  readonly title: { readonly x: number; readonly y: number; readonly words: string; readonly name: string };
}

const spots = (list: Joints, size: Size) => {
  const place = readBuffer(list, "position"), { at } = gp.fit(size, glass, rim);
  return Array.from({ length: list.length }, (_, i) => at([place[3 * i], place[3 * i + 1]]));
};
const line = (chain: Numbers, at: readonly Vector2[]) => "M" + chain.map(i => at[i].map(n => n.toFixed(1)).join(" ")).join("L");

export function picture(image: Picture | null, figures: readonly Figure[], chains: readonly Numbers[], options: { readonly fault?: string }) {
  return instruments.picturePanel(image, { ...glass, ...options, paint({ draw, path, text }) {
    if (!image) return;
    for (const { list, lit, tag } of figures) {
      const at = spots(list, image.texture), bones = chains.map(chain => line(chain, at)).join("");
      path(bones, dark, 4);
      path(bones, mint, 1.6);
      for (const i of lit) {
        draw.circle(...at[i], 4.6, { fill: dark });
        draw.circle(...at[i], 3.4, { fill: amber });
      }
      const [x, y] = at[0], left = max(rim, min(wide - rim - 16, x - 8)), top = max(rim, min(glass.height - rim - 15, y + 3));
      draw.rect(left, top, 16, 15, { radius: 7.5, fill: mint });
      text(tag, left + 8, top + 11.5, ink, 11.5);
    }
  } });
}

export function board(height: number, figures: readonly Sheet[], chains: readonly Numbers[]) {
  const paper = instruments.face(wide, height, p => {
    p.well(0, 0, wide, height);
    for (const { at, names, title, seen, picked } of figures) {
      p.path(chains.map(chain => line(chain, at)).join(""), seen ? low : dim, 1.8);
      at.forEach(([x, y], i) => picked.includes(names[i]) ? p.lamp(true, x, y, 4.5, amber) : p.draw.circle(x, y, 3.6, { fill: "#20343a", stroke: seen ? ivory : low, strokeWidth: 1.4 }));
      const whole = picked.includes(title.name);
      p.draw.rect(title.x - 28, title.y - 14.5, 56, 20, { radius: 10, ...whole ? { fill: amber } : { stroke: dim, strokeWidth: 1.2 } });
      p.text(title.words, title.x, title.y, whole ? ink : seen ? ivory : low, 13);
    }
  });
  const sheet = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
  const key = (x: number, y: number, w: number, h: number, name: string) => sheet.child(gp.div().absolute().left(x - w / 2).top(y - h / 2).size(w, h).rounded(h / 2)
    .hover(look => look.bg("#ffffff2b")).cursor("pointer").onPress(ui.action("toggle", name)));
  for (const { at, names, title } of figures) {
    at.forEach(([x, y], i) => key(x, y, 16, 16, names[i]));
    key(title.x, title.y - 4.5, 56, 20, title.name);
  }
  return ui.fixed(wide, height, sheet);
}

const signed = (n: number) => `${round(n)}`.replace("-", "−");
const words = (value: Joints | Vector2 | null) => value === null ? "—" : "points" in value ? `${value.length} points` : value.map(signed).join(", ");

export const rack = (names: readonly string[], outputs: Table<Joints | Vector2 | null>) => names.map(name => {
  const value = outputs[name], plate = instruments.face(wide, strip - 3, p => {
    p.well(0, 0, wide, strip - 3);
    p.cross(16, strip / 2 - 1.5, low, 4);
    p.text(name, 32, 17, low, 12, "start", wide - 42);
    p.text(words(value), 32, 34.5, value === null ? dim : mint, 14, "start", wide - 42);
  });
  const row = gp.div().sizeFull().relative().child(plate.absolute().inset(0)).child(gp.div().absolute().left(4).top(3).size(24, strip - 9).rounded(3)
    .hover(look => look.bg("#ffffff17")).cursor("pointer").onPress(ui.action("toggle", name)));
  return instruments.mount(ui.fixed(wide, strip, row), {}, { [name]: (strip - 3) / 2 });
});

export const hint = (words: string) => ui.fixed(wide, 24, gp.row().sizeFull().justifyCenter().child(gp.text(words).fontSize(13).color(ink)));

export function page(height: number, context: Pick<Face, "busy" | "error"> & { readonly report: Progress | { readonly stage?: undefined } | null }, about: About, files: readonly Part[]) {
  const { busy, error } = context, report = context.report?.stage !== undefined ? context.report : null, running = busy && !!report;
  const panel = instruments.picturePanel(null, { width: wide, height: height - gap - workHeight, note: "", fault: !running && error || null, paint: p => offer(p, about) });
  return [panel, work({ report, error }, { files, idle: !running, running, width: wide })];
}
