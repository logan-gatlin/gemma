import { gp, instruments, readBuffer, ui } from "@gemma/core";
import { megabytes } from "./onnx-files.js";

const { amber, dim, ink, ivory, low, mint } = instruments, dark = "#0b1013c0", rim = 5, strip = 46, press = 34;
const { max, min, round } = Math;

export const wide = 266, gap = 7, glass = { width: wide, height: 154 };

const spots = (list, { width, height }) => {
  const at = readBuffer(list, "position"), scale = min((glass.width - 2 * rim) / width, (glass.height - 2 * rim) / height);
  return Array.from({ length: list.length }, (_, i) => [glass.width / 2 + at[3 * i] * scale, glass.height / 2 - at[3 * i + 1] * scale]);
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
      text(left + 8, top + 11.5, tag, ink, 11.5);
    }
  } });
}

export function board(height, figures, chains) {
  const paper = instruments.face(wide, height, p => {
    p.well(0, 0, wide, height);
    for (const { at, names, title, seen, picked } of figures) {
      p.path(chains.map(chain => line(chain, at)).join(""), seen ? low : dim, 1.8);
      at.forEach(([x, y], i) => picked.includes(names[i]) ? p.lamp(x, y, true, 4.5, amber) : p.draw.circle(x, y, 3.6, { fill: "#20343a", stroke: seen ? ivory : low, strokeWidth: 1.4 }));
      const whole = picked.includes(title.name);
      p.draw.rect(title.x - 28, title.y - 14.5, 56, 20, { radius: 10, ...whole ? { fill: amber } : { stroke: dim, strokeWidth: 1.2 } });
      p.text(title.x, title.y, title.words, whole ? ink : seen ? ivory : low, 13);
    }
  });
  const sheet = gp.div().sizeFull().relative().child(paper.absolute().inset(0));
  const key = (x, y, w, h, name) => sheet.child(gp.div().absolute().left(x - w / 2).top(y - h / 2).size(w, h).rounded(h / 2)
    .hover({ bg: "#ffffff2b" }).cursor("pointer").onPress(ui.action("toggle", name)));
  for (const { at, names, title } of figures) {
    at.forEach(([x, y], i) => key(x, y, 16, 16, names[i]));
    key(title.x, title.y - 4.5, 56, 20, title.name);
  }
  return ui.fixed(wide, height, sheet);
}

const signed = n => `${round(n)}`.replace("-", "−");
const words = value => value === null ? "—" : Array.isArray(value) ? value.map(signed).join(", ") : `${value.length} points`;

export const rack = (names, output) => names.map(name => {
  const value = output(name), plate = instruments.face(wide, strip - 3, p => {
    p.well(0, 0, wide, strip - 3);
    p.cross(16, strip / 2 - 1.5, low, 4);
    p.text(32, 17, name, low, 12, "start", wide - 42);
    p.text(32, 34.5, words(value), value === null ? dim : mint, 14, "start", wide - 42);
  });
  const row = gp.div().sizeFull().relative().child(plate.absolute().inset(0)).child(gp.div().absolute().left(4).top(3).size(24, strip - 9).rounded(3)
    .hover({ bg: "#ffffff17" }).cursor("pointer").onPress(ui.action("toggle", name)));
  return instruments.mount(ui.fixed(wide, strip, row), {}, { [name]: (strip - 3) / 2 });
});

export const hint = words => ui.fixed(wide, 24, gp.row().sizeFull().justifyCenter().child(gp.text(words).fontSize(13).color(ink)));

function progress(p, { stage, done, total }) {
  const left = 24, long = p.width - 2 * left, y = p.height / 2 - 14;
  p.text(p.width / 2, y, stage, amber, 13);
  p.draw.rect(left, y + 12, long, 6, { fill: "#30464a", radius: 2 });
  if (!total) return;
  p.draw.rect(left, y + 12, max(3, long * min(1, done / total)), 6, { fill: amber, radius: 2 });
  p.text(p.width / 2, y + 38, `${Math.floor(done)} of ${Math.round(total)} MB`, ivory, 12);
}

export function page(height, { what, by, licence }, files, { busy, report, error }) {
  const going = busy && report?.stage ? report : null;
  const room = going ? height : height - press - gap;
  const face = instruments.face(wide, room, p => {
    p.well(0, 0, wide, room);
    if (going) return progress(p, going);
    if (error) return instruments.complain(p, error, wide, room);
    [[what, mint, 14], [`${by}, ${licence}`, low, 12.5], ["Download once, then it works offline", low, 12.5]]
      .forEach(([line, color, size], i) => p.text(wide / 2, room / 2 - 16 + 21 * i, line, color, size, "middle", wide - 20));
  });
  const label = `${error ? "Try again" : "Download"} ${Math.round(megabytes(files))} MB`;
  return { panel: ui.fixed(wide, room, face), keys: going ? [] : [instruments.springKeys([[ui.again(), label]], { width: wide, height: press })] };
}
