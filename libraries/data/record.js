import { any, gp, instruments, one, role, ui } from "@gemma/core";
import { blockOf, columnsOf, valueOf } from "./formats.js";

const width = 280, gutter = 26, names = 104, pitch = instruments.jack, last = 28, most = 32;
const words = width - gutter - names, rule = "#d3cdb8", touched = "#292e3212", pale = "#7b8584", odd = "#b04e00";

const key = ({ id }) => "field" + id;
const freeIn = fields => Math.max(-1, ...fields.map(({ id }) => id)) + 1;
function roomy(fields) {
  if (fields.length > most) throw `A record has room for ${most} values. Use Table for more.`;
  return fields;
}
const titlesOf = fields => columnsOf(fields.map(({ name }) => name), "Value");
const known = new WeakMap();
function typed(fields) {
  if (!known.has(fields)) {
    const titles = titlesOf(fields);
    known.set(fields, fields.map((field, i) => ({ port: key(field), title: titles[i], value: valueOf(field.text) })));
  }
  return known.get(fields);
}

export default {
  name: "Record",
  config: { fields: [{ id: 0, name: "Name", text: "" }, { id: 1, name: "Value", text: "" }] },
  validate({ config: { fields } }) {
    if (!Array.isArray(fields) || !fields.every(({ id, name, text }) => Number.isInteger(id) && id >= 0 && typeof name === "string" && typeof text === "string")) throw "A record needs names with texts.";
    if (new Set(fields.map(key)).size < fields.length) throw "Two values of the record have the same port.";
  },
  inputs: ({ config }) => Object.fromEntries(config.fields.map(field => [key(field), role("optional", one())])),
  outputs: { record: any() },
  labels({ config: { fields } }) {
    const titles = titlesOf(fields);
    return { inputs: Object.fromEntries(fields.map((field, i) => [key(field), titles[i]])) };
  },
  execute({ config: { fields }, inputs, connected }) {
    const record = {};
    for (const { port, title, value } of typed(fields)) record[title] = connected.includes(port) ? inputs[port] : value;
    return { record };
  },
  actions: {
    fill({ config, path: [from, part], text, gesture }) {
      if (gesture === "go") return {};
      const fields = [...config.fields], block = blockOf(text), next = freeIn(fields);
      if (from === fields.length && block.every(cells => cells.every(cell => !cell))) return {};
      block.forEach((cells, i) => {
        const old = fields[from + i] ?? { id: next + i, name: "", text: "" }, [name, text] = part === "name" ? cells : [old.name, ...cells];
        fields[from + i] = { ...old, name, text: text ?? old.text };
      });
      return { fields: roomy(fields) };
    },
    row({ config: { fields }, data }) {
      if (data < fields.length) return { fields: fields.toSpliced(data, 1) };
      return { fields: roomy([...fields, { id: freeIn(fields), name: "", text: "" }]) };
    },
  },
  display({ config: { fields }, ports }) {
    const { ink, legend, paper } = instruments, titles = titlesOf(fields), count = fields.length, height = count * pitch + last, split = gutter + names;
    const values = fields.map(field => ports[key(field)]);
    const sheet = instruments.face(width, height, p => {
      p.slip(0, 0, width, height, 6);
      p.draw.rect(gutter, 2, names, height - 4, { fill: paper });
      for (let i = 1; i <= count; i++) p.line(2, i * pitch, width - 2, i * pitch, rule, 1);
      for (const x of [gutter, split]) p.line(x, 2, x, height - 2, rule, 1);
      fields.forEach((field, i) => {
        const { connected, value, shape } = values[i], y = (i + 0.5) * pitch;
        p.path(`M10 ${y - 3}l6 6M16 ${y - 3}l-6 6`, legend, 1.6);
        if (!connected) return;
        p.well(split + 3, i * pitch + 3, words - 6, pitch - 6, 5);
        p.value(value, { key: key(field), x: split + 12, y, width: words - 24, size: 14, shape });
      });
      p.path(`M8 ${height - last / 2}h10M13 ${height - last / 2 - 5}v10`, ink, 1.8);
    });
    const face = gp.div().sizeFull().relative().child(sheet.absolute().inset(0));
    const spot = (element, x, y, w, h) => face.child(element.absolute().left(x).top(y).size(w, h));
    const press = (y, h, action) => spot(gp.div().rounded(3).hover({ bg: touched }).cursor("pointer").onPress(action), 4, y, gutter - 6, h);
    const cell = (text, path, below, x, y, w, h, color, side) => spot(gp.text(text).paddingX(7).rounded(3).fontSize(14).color(color).truncate()
      .style({ text: { line_height: h + "px", ...(side && { text_align: side }) } }).hover({ bg: touched }).edit("fields", { path, below, action: "fill" }), x, y, w, h);
    const under = i => values[i]?.connected ? under(i + 1) : i;
    for (let i = 0; i <= count; i++) {
      const y = i * pitch + 2, h = (i < count ? pitch : last) - 4, { name, text } = fields[i] ?? { name: "", text: "" };
      press(y, h, ui.action("row", i));
      cell(name || titles[i] || "", [i, "name"], [i + 1, "name"], gutter + 1, y, names - 2, h, !name ? pale : name === titles[i] ? ink : odd);
      if (!values[i]?.connected) cell(text, [i, "text"], [under(i + 1), "text"], split + 1, y, words - 3, h, ink, "Right");
    }
    return [instruments.mount(ui.fixed(width, height, face), Object.fromEntries(fields.map((field, i) => [key(field), (i + 0.5) * pitch])), { record: height / 2 })];
  },

  description: "Named values, typed or wired, as one record",
  tags: ["object", "names", "values", "fields", "keys", "dictionary", "constant", "json", "combine", "join", "columns", "data"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2.4C3.6 2.4 5.4 9 2.4 9c3 0 1.2 6.6 4 6.6M11.6 2.4c2.8 0 1 6.6 4 6.6-3 0-1.2 6.6-4 6.6M7.2 9h3.6"/>
  </svg>`,
  accent: "#9bd3a6",
};
