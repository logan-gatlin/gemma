import { gp, instruments, readBuffer, ui } from "@gemma/core";
import { offer, work, workHeight } from "./model-card.js";

const { amber, dim, ink, ivory, low, mint } = instruments, dark = "#0b1013c0", rim = 5, strip = 46;
const { max, min, round } = Math;

export const wide = 266, gap = 7, glass = { width: wide, height: 154 };

const spots = (list, size) => {
  const place = readBuffer(list, "position"), { at } = gp.fit(size, glass, rim);
  return Array.from({ length: list.length }, (_, i) => at([place[3 * i], place[3 * i + 1]]));
};
const line = (chain, at) => "M" + chain.map(i => at[i].map(n => n.toFixed(1)).join(" ")).join("L");

export function picture(image, figures, chains, options) {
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

export function board(height, figures, chains) {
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
  const key = (x, y, w, h, name) => sheet.child(gp.div().absolute().left(x - w / 2).top(y - h / 2).size(w, h).rounded(h / 2)
    .hover(look => look.bg("#ffffff2b")).cursor("pointer").onPress(ui.action("toggle", name)));
  for (const { at, names, title } of figures) {
    at.forEach(([x, y], i) => key(x, y, 16, 16, names[i]));
    key(title.x, title.y - 4.5, 56, 20, title.name);
  }
  return ui.fixed(wide, height, sheet);
}

const signed = n => `${round(n)}`.replace("-", "−");
const words = value => value === null ? "—" : Array.isArray(value) ? value.map(signed).join(", ") : `${value.length} points`;

export const rack = (names, outputs) => names.map(name => {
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

export const hint = words => ui.fixed(wide, 24, gp.row().sizeFull().justifyCenter().child(gp.text(words).fontSize(13).color(ink)));

export function page(height, context, about, files) {
  const { busy, report, error } = context, running = busy && !!report?.stage;
  const panel = instruments.picturePanel(null, { width: wide, height: height - gap - workHeight, note: "", fault: !running && error || null, paint: p => offer(p, about) });
  return [panel, work(context, { files, idle: !running, running, width: wide })];
}
