import { input, instruments, literal, memo, node, one, output, struct, ui, union, type Kind, type Vector4 } from "@gemma/core";
import { blockOf, columnsOf, entryOf } from "./formats.ts";

const width = 280, gutter = 26, names = 104, pitch = instruments.jack, last = 28, most = 32;
const words = width - gutter - names;

interface Field { readonly id: number; readonly name: string; readonly text: string }
type Fields = readonly Field[];
const key = ({ id }: Pick<Field, "id">) => "field" + id;
const freeIn = (fields: Fields) => Math.max(-1, ...fields.map(({ id }) => id)) + 1;
function roomy(fields: Fields) {
  if (fields.length > most) throw `A record has room for ${most} values. Use Table for more.`;
  return fields;
}
const titlesOf = (fields: Fields) => columnsOf(fields.map(({ name }) => name), "Value");
const wiredTo = memo((connected: readonly string[]) => new Set(connected));
const typed = memo((fields: Fields) => {
  const titles = titlesOf(fields);
  return fields.map((field, i) => ({ port: key(field), title: titles[i], ...entryOf(field.text) }));
});

const formatOf = (value: unknown) => typeof value !== "number" ? undefined : Number.isInteger(value) ? "integer" : "default";

export default node({
  name: "Record",
  types: {} as { data: { row: number } },
  config: { fields: [{ id: 0, name: "Name", text: "" }, { id: 1, name: "Value", text: "" }] },
  validate: {
    fields(fields: Fields) {
      if (!Array.isArray(fields) || !fields.every(({ id, name, text }) => Number.isInteger(id) && id >= 0 && typeof name === "string" && typeof text === "string")) throw "A record needs names with texts";
      if (new Set(fields.map(key)).size < fields.length) throw "Two values of the record have the same port";
    },
  },
  inputs: ({ config }) => Object.fromEntries(config.fields.map(field => [key(field), input(one(), null, "The value to keep under this name.", { role: "optional" })])),
  outputs({ config: { fields }, shapes, connected }) {
    const typeOf = ({ port, title, type }: ReturnType<typeof typed>[number]): [string, Kind] => [title, connected.includes(port) ? union(shapes[port], literal(null)) : type];
    return { record: output(struct(Object.fromEntries(typed(fields).map(typeOf))), "All names and values together.") };
  },
  labels({ config: { fields } }) {
    const titles = titlesOf(fields);
    return { inputs: Object.fromEntries(fields.map((field, i) => [key(field), titles[i]])) };
  },
  execute({ config: { fields }, inputs, connected }) {
    const record: Record<string, unknown> = {}, wired = wiredTo(connected);
    for (const { port, title, value } of typed(fields)) record[title] = wired.has(port) ? inputs[port] : value;
    return { record };
  },
  actions: {
    fill({ config, path, text, gesture }) {
      if (gesture === "go") return {};
      const from = Number(path[0]), part = path[1], fields = [...config.fields], block = blockOf(text), next = freeIn(fields);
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
    const { ink, legend } = instruments, titles = titlesOf(fields), count = fields.length, height = count * pitch + last, split = gutter + names;
    const values = fields.map(field => ports[key(field)]);
    const sheet = instruments.ledger({ binding: "fields", action: "fill" }, width, height, {
      strip: [gutter, 2, names, height - 4],
      rules: [...fields.map((_, i): Vector4 => [2, (i + 1) * pitch, width - 2, (i + 1) * pitch]), ...[gutter, split].map((x): Vector4 => [x, 2, x, height - 2])],
      paint(p) {
        fields.forEach((field, i) => {
          const { connected, value, shape } = values[i], y = (i + 0.5) * pitch;
          p.cross(gutter / 2, y, legend);
          if (!connected) return;
          p.well(split + 3, i * pitch + 3, words - 6, pitch - 6, 5);
          p.value(value, { key: key(field), x: split + 12, y, width: words - 24, size: 14, shape });
        });
        p.plus(gutter / 2, height - last / 2, ink);
      },
    });
    const under = (i: number): number => values[i]?.connected ? under(i + 1) : i;
    for (let i = 0; i <= count; i++) {
      const y = i * pitch + 2, h = (i < count ? pitch : last) - 4, { name, text } = fields[i] ?? { name: "", text: "" };
      sheet.key([4, y, gutter - 6, h], ui.action("row", i));
      sheet.name([gutter + 1, y, names - 2, h], name, titles[i] ?? "", { path: [i, "name"], below: [i + 1, "name"] });
      if (!values[i]?.connected) sheet.cell([split + 1, y, words - 3, h], text, { path: [i, "text"], below: [under(i + 1), "text"] }, { side: "Right", format: formatOf(typed(fields)[i]?.value) });
    }
    return [instruments.mount(ui.fixed(width, height, sheet.whole), Object.fromEntries(fields.map((field, i) => [key(field), (i + 0.5) * pitch])), { record: height / 2 })];
  },

  description: "Named values, typed or wired, as one record",
  tags: ["names", "object", "values", "fields", "combine", "keys", "dictionary", "constant", "json", "join", "columns", "data", "bundle", "group", "together", "struct"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2.4C3.6 2.4 5.4 9 2.4 9c3 0 1.2 6.6 4 6.6M11.6 2.4c2.8 0 1 6.6 4 6.6-3 0-1.2 6.6-4 6.6M7.2 9h3.6"/>
  </svg>`,
  accent: "#9bd3a6",
});
