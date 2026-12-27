import { input, gp, literal, node, output, struct, union, type Kind, type Pull, setting, array, number, string, optional, any, typeOf } from "@gemma/core";
import { cellEdit, dense, memo } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { cell } from "./sheet.ts";
import { blockOf, columnsOf, entryOf } from "./formats.ts";

const width = 280, gutter = 30, names = 104, pitch = 47, last = 32, most = 32;
const split = gutter + names, words = width - split;

interface Field { readonly id: number; readonly name: string; readonly text: string }
type Fields = readonly Field[];
const key = ({ id }: Pick<Field, "id">) => "field" + id;
const freeIn = (fields: Fields) => Math.max(-1, ...fields.map(({ id }) => id)) + 1;
function roomy(fields: Fields) {
  if (fields.length > most) throw `A record has room for ${most} values. Use Table for more.`;
  return fields;
}
const titlesOf = (fields: Fields) => columnsOf(fields.map(({ name }) => name), "Value");
const typed = memo((fields: Fields) => {
  const titles = titlesOf(fields);
  return fields.map((field, i) => ({ port: key(field), title: titles[i], ...entryOf(field.text) }));
});

const formatOf = (value: unknown) => typeof value !== "number" ? undefined : Number.isInteger(value) ? "integer" : "default";

export default node({
  name: "Record",
  settings: {
    fields: setting(array(struct({ id: number(), name: string(), text: string() })), [{ id: 0, name: "Name", text: "" }, { id: 1, name: "Value", text: "" }], "", { check(fields: Fields) {
      if (!Array.isArray(fields) || !fields.every(({ id, name, text }) => Number.isInteger(id) && id >= 0 && typeof name === "string" && typeof text === "string")) throw "A record needs names with texts";
      if (new Set(fields.map(key)).size < fields.length) throw "Two values of the record have the same port";
    } }),
  },
  inputs: ({ fields }) => Object.fromEntries(typed(fields).map(({ port, title, value }) => [port, input(optional(any()), value, "The value to keep under this name.", { label: title })])),
  outputs({ fields }) {
    const kinds = typed(fields).map(({ port, title, type }): [string, Kind] => {
      const given = typeOf(port);
      return [title, given ? union(given, literal(null)) : type];
    });
    return { record: output(struct(Object.fromEntries(kinds)), "All names and values together.") };
  },
  execute({ fields, ...given }) {
    return { record: Object.fromEntries(typed(dense(fields)).map(({ port, title, value }) => [title, given[port] === undefined ? value : given[port]])) };
  },
  display({ fields: list, ...given }) {
    const fields = dense(list), count = fields.length, height = count * pitch + last, values = typed(fields);
    const wired = (i: number) => i < count && !!typeOf(values[i].port);
    const under = (i: number): number => wired(i) ? under(i + 1) : i;
    function fill(pull: Pull) {
      const { path, text, gesture } = cellEdit(pull);
      if (gesture === "go") return;
      const from = Number(path[0]), block = blockOf(text), next = freeIn(fields), rows = [...fields];
      if (from === count && block.every(cells => cells.every(cell => !cell))) return;
      block.forEach((cells, i) => {
        const old = rows[from + i] ?? { id: next + i, name: "", text: "" }, [name, text] = path[1] === "name" ? cells : [old.name, ...cells];
        rows[from + i] = { ...old, name, text: text ?? old.text };
      });
      return roomy(rows);
    }
    const paper = canvas(width, height, p => {
      p.rect(0, 0, width, height, "paper");
      p.rect(gutter, 2, names, height - 4, "#f1ecdb");
      for (const x of [gutter, split]) p.rect(x, 2, 1, height - 4, "#d3cdb8");
      fields.forEach((field, i) => {
        const y = i * pitch;
        p.rect(2, y + pitch, width - 4, 1, "#d3cdb8");
        p.show("×", 2, y + 2, gutter - 4, pitch - 4, { color: "quiet", size: 18, onPress: { fields: () => fields.toSpliced(i, 1) } });
        if (!wired(i)) return;
        p.rect(split + 3, y + 3, words - 6, pitch - 6, "glass");
        const value = given[key(field)];
        p.show(typeof value === "string" ? value.replace(/^<svg/, "\u200b<svg") : value, split + 10, y + 8, words - 20, pitch - 16, { align: "end" });
      });
      p.show("+", 2, height - last, gutter - 4, last, { size: 21, onPress: { fields: () => roomy([...fields, { id: freeIn(fields), name: "", text: "" }]) } });
    });
    const sheet = gp.div().relative().size(width, height).child(paper).ports({ output: "record" });
    for (let i = 0; i <= count; i++) {
      const y = i * pitch + 2, h = (i < count ? pitch : last) - 4, { name, text } = fields[i] ?? { name: "", text: "" };
      if (i < count) sheet.ports({ input: key(fields[i]), at: (i + 0.5) * pitch / height });
      sheet.child(cell("fields", [gutter + 1, y, names - 2, h], name, { path: [i, "name"], below: [i + 1, "name"] }, { title: values[i]?.title }).onPress({ fields: fill }));
      if (!wired(i)) sheet.child(cell("fields", [split + 1, y, words - 3, h], text, {
        path: [i, "text"], below: [under(i + 1), "text"], format: formatOf(values[i]?.value),
      }, { side: "Right" }).onPress({ fields: fill }));
    }
    return plate(sheet);
  },

  description: "Named values, typed or wired, as one record",
  tags: ["names", "object", "values", "fields", "combine", "keys", "dictionary", "constant", "json", "join", "columns", "data", "bundle", "group", "together", "struct"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2.4C3.6 2.4 5.4 9 2.4 9c3 0 1.2 6.6 4 6.6M11.6 2.4c2.8 0 1 6.6 4 6.6-3 0-1.2 6.6-4 6.6M7.2 9h3.6"/>
  </svg>`,
  accent: "#9bd3a6",
});
