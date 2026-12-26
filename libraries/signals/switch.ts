import { any, boolean, gp, input, instruments, literal, node, number, output, ui, union, type Kind, type Port, type Tools, setting, optional, array, string, typeOf } from "@gemma/core";
import { forward } from "@gemma/core/internal.ts";

type Index = number | boolean | null;
function selected(cases: readonly unknown[], names: readonly string[], latched: string | null, index?: Index) {
  if (index === undefined) return latched !== null && names.includes(latched) ? names.indexOf(latched) : cases.findIndex(value => value != null);
  const n = typeof index === "boolean" ? Number(index) : index;
  return n !== null && Number.isSafeInteger(n) && n >= 0 && n < names.length ? n : -1;
}

const pitch = instruments.jack, window = 96, track = 52, rod = 32, row = (i: number) => (i + 1.5) * pitch;

function post({ draw }: Pick<Tools, "draw">, x: number, y: number, r: number) {
  draw.circle(x, y, r + 1, { fill: "#34332f", shadow: { y: 1.4, blur: 2, color: "#11111170" } });
  draw.circle(x, y, r, { fill: gp.linear("#ffe4a9", "#a06a2e") });
  draw.circle(x, y, r * 0.55, { fill: gp.linear("#87542b", "#edc280") });
}

function blade(p: Tools, y: number) {
  p.line(rod, y + 2, 10, y + 2, "#171c2060", 9);
  p.line(rod, y, 10, y, "#464e50", 9);
  p.line(rod, y - 0.7, 10, y - 0.7, "#a0a7a9", 7);
  p.line(rod, y - 2, 10, y - 2, "#f3f6f0", 2.5);
  post(p, 10, y, 3.5);
  post(p, rod, y, 6.5);
}

const pane = (height: number, y: number, value: unknown, shape?: Kind, chosen = false) => ui.fixed(window, height, instruments.face(window, height, p => {
  p.well(0, y - 16, window, 32);
  p.value(value, { x: 8, y, width: window - 16, size: 15, shape });
  if (chosen) p.line(9, y + 11, window - 9, y + 11, instruments.amber, 1.6);
}));

const header = ({ connected, value }: Port<number | boolean>, position: number) => ui.fixed(window, pitch, instruments.face(window, pitch, p => {
  const number = connected ? value === null ? null : Number(value) : position < 0 ? null : position;
  p.well(0, pitch / 2 - 15, window, 30);
  p.number(number, { x: 8, width: window - 16, size: 15 });
}));

const rail = (count: number, position: number, locked: boolean, latched: boolean) => instruments.face(track, (count + 1) * pitch, p => {
  const bottom = row(count - 1), tap = row((count - 1) / 2), paint = "#626c6f", auto = !locked && !latched;
  (locked ? ["By", "Index"] : ["First", "filled"]).forEach((word, i) => p.text(word, rod, 9 + 11 * i, locked ? "#167863" : auto ? instruments.ink : paint, 11));
  if (auto) p.line(rod - 13, 24, rod + 13, 24, instruments.amber, 2);
  p.line(rod, tap, track, tap, paint, 3);
  p.line(rod, pitch, rod, bottom, "#edf0ed", 8);
  p.line(rod, pitch - 1, rod, bottom - 1, "#515a5e", 7);
  p.line(rod, pitch, rod, bottom, "#252d2e", 4);
  for (let i = 0; i < count; i++) {
    p.line(0, row(i), 10, row(i), paint, 2.6);
    post(p, 10, row(i), 4);
  }
  const y = Math.min(bottom, instruments.travel("contact", position < 0 ? pitch : row(position)));
  if (y > pitch) blade(p, y);
  if (locked) p.handle(rod - 11, y - 9, 22, 18, 5, true);
  else {
    p.draw.rect(rod - 11, y - 9, 22, 19, { radius: 5, fill: "#303739", shadow: { y: 2, blur: 3, color: "#11111170" } });
    p.draw.rect(rod - 10, y - 8, 20, 15, { radius: 4, fill: latched ? gp.linear("#ffd796", "#da8f37") : gp.linear("#fcfcf6", "#aeb6b7") });
  }
  for (const dy of [-4, -1, 2]) {
    if (!locked) p.line(rod - 6, y + dy + 1, rod + 6, y + dy + 1, "#ffffffa0", 1);
    p.line(rod - 6, y + dy, rod + 6, y + dy, locked ? instruments.mint : "#33373885", 1);
  }
});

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
  actions: {
    slide({ names, y }) {
      return { chosen: names.case[Math.min(names.case.length, Math.floor(y / pitch)) - 1] ?? null };
    },
  },
  display(context) {
    const { config: { chosen }, ports } = context, cases = ports.case, names = cases.map(({ name }) => name), locked = ports.index.connected;
    const position = selected(cases.map(({ value }) => value), names, chosen, locked ? ports.index.value : undefined);
    const slider = rail(cases.length, position, locked, chosen !== null && names.includes(chosen));
    return [
      ui.row([
        ui.column([
          ui.ports(header(ports.index, position), { input: "index" }),
          ...cases.map(({ name, value, shape }, i) => ui.ports(pane(pitch, pitch / 2, value, shape, i === position), { input: name })),
        ], { gap: "joined" }),
        ui.fixed(track, (cases.length + 1) * pitch, slider.cursor("ns-resize").onDrag(!locked && ui.action("slide"))),
        ui.ports(pane(2 * pitch, 1.5 * pitch, context.outputs.selected, cases[position]?.shape), { output: "selected", at: 0.75 }),
      ], { gap: "joined", align: "center" }),
      instruments.addInput("case"),
    ];
  },
});
