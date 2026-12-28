import { any, boolean, input, node, number, output, union, type Kind, setting, optional, array, string, typeOf } from "@gemma/core";
import { forward, literal, loose } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";
import { reading } from "./reading.ts";

type Index = number | boolean | null;
function selected(cases: readonly unknown[], names: readonly string[], latched: string | null, index?: Index) {
  if (index === undefined) return latched !== null && names.includes(latched) ? names.indexOf(latched) : cases.findIndex(value => value != null);
  const n = typeof index === "boolean" ? Number(index) : index;
  return n !== null && Number.isSafeInteger(n) && n >= 0 && n < names.length ? n : -1;
}

const pitch = 47, pane = 96, rail = 64, axis = pane + rail / 2, row = (i: number) => (i + 1.5) * pitch;

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 4h10M2 14h4M12 4v10M12 9h4"/><circle cx="6" cy="14" r="1.3"/>
  </svg>`,
  accent: "#c5acff",
  name: "Switch", description: "Pass on one of several values, by its number or the first that is not empty",
  tags: ["if", "condition", "branch", "select", "choice", "index", "coalesce", "fallback", "choose", "multiplexer", "mux", "seed"],
  settings: {
    chosen: setting(string(), null, "", { check(name) { if (!/^case(0|[1-9][0-9]*)$/.test(name)) throw "This is not a row of the switch"; } }),
  },
  inputs: {
    index: input(optional(union(boolean(), number())), null, "Which value passes, counted from 0 at the top."),
    case: i => input(i < 2 ? union(any(), array(any())) : optional(union(any(), array(any()))), null, "A picture, number or anything else that the switch can let through.", { label: String(i) }),
  },
  outputs() {
    const cases: readonly Kind[] = Object.values(typeOf("case") ?? {}).filter(type => type !== undefined);
    return { selected: output(cases.length > 1 ? union(...cases) : cases[0] ?? literal(null), "The value that was chosen.") };
  },
  execute({ index, case: cases, chosen }) {
    const names = Object.keys(cases), at = selected(Object.values(cases), names, chosen, index);
    return at < 0 ? null : { selected: forward(names[at]) };
  },
  display({ chosen, index, case: cases }, { selected: result }) {
    const names = Object.keys(cases), values = Object.values(cases), count = names.length, height = pitch * (count + 1), tap = row((count - 1) / 2);
    const position = selected(values, names, chosen, index), locked = index !== undefined, auto = !locked && !names.includes(chosen ?? "");
    const slider = canvas(2 * pane + rail, height, p => {
      const box = (value: unknown, x: number, y: number) => {
        p.rect(x, y - 17, pane, 34, "glass");
        reading(p, value, x + 8, y, pane - 16, 26, 16);
      };
      box(locked ? index == null ? null : Number(index) : position < 0 ? null : position, 0, pitch / 2);
      box(result, pane + rail, tap);
      p.show("Auto", pane + 7, 6, rail - 14, 30, { fill: auto ? "down" : "key", onPress: !locked && { chosen: null } });
      p.path([[axis, tap], [pane + rail, tap]], { stroke: "steel", width: 4 });
      p.rect(axis - 4, pitch - 4, 8, row(count - 1) - pitch + 8, "hole");
      names.forEach((name, i) => {
        const y = row(i);
        box(values[i], 0, y);
        if (position === i) p.rect(9, y + 12, pane - 18, 1.5, "hand");
        p.path([[pane, y], [pane + 10, y]], { stroke: "steel", width: 3 });
        p.circle(pane + 10, y, 4.5, "brass");
        if (!locked) p.rect(0, y - pitch / 2, pane, pitch, { onPress: { chosen: name } });
      });
      const y = Math.min(row(count - 1), travel("contact", position < 0 ? pitch : row(position)));
      if (y > pitch) p.path([[pane + 10, y], [axis, y]], { stroke: "steel", width: 8 });
      const free = loose("index");
      if (free < 1) p.circle(axis, y, 4, { fill: "cable", stroke: "#101415", opacity: 1 - free });
      p.rect(axis - 12, y - 10, 24, 20, { fill: auto ? "steel" : "brass", radius: 5, lift: 1, opacity: free });
      for (const offset of [-4, 0, 4]) p.rect(axis - 7, y + offset, 14, 1.2, { fill: "quiet", opacity: free });
      if (!locked) p.rect(pane, 36, rail, height - 36, { cursor: "ns-resize", onDrag: {
        chosen: ({ y }) => names[Math.min(count, Math.floor(y / pitch)) - 1] ?? null,
      } });
    }).ports({ input: "index", at: pitch / 2 / height }).ports({ output: "selected", at: tap / height }).ports({ input: "case", at: 1 });
    names.forEach((input, i) => slider.ports({ input, at: row(i) / height }));
    return plate(slider);
  },
});
