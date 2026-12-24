import { any, boolean, gp, instruments, literal, number, role, ui, union, variadic } from "@gemma/core";

const isCase = name => name.startsWith("case");
const rows = ports => Object.keys(ports).filter(isCase);

function selected(names, latched, wired, read) {
  if (!wired) return names.includes(latched) ? latched : names.find(name => read(name) != null);
  const index = read("index");
  const n = typeof index === "boolean" ? Number(index) : index;
  return Number.isSafeInteger(n) && n >= 0 ? names[n] : undefined;
}

const pitch = instruments.jack, window = 96, track = 52, rod = 32, row = i => (i + 1.5) * pitch;

function post({ draw }, x, y, r) {
  draw.circle(x, y, r + 1, { fill: "#34332f", shadow: { y: 1.4, blur: 2, color: "#11111170" } });
  draw.circle(x, y, r, { fill: gp.linear("#ffe4a9", "#a06a2e") });
  draw.circle(x, y, r * 0.55, { fill: gp.linear("#87542b", "#edc280") });
}

function blade(p, y) {
  p.line(rod, y + 2, 10, y + 2, "#171c2060", 9);
  p.line(rod, y, 10, y, "#464e50", 9);
  p.line(rod, y - 0.7, 10, y - 0.7, "#a0a7a9", 7);
  p.line(rod, y - 2, 10, y - 2, "#f3f6f0", 2.5);
  post(p, 10, y, 3.5);
  post(p, rod, y, 6.5);
}

const pane = (height, y, value, shape, chosen = false) => ui.fixed(window, height, instruments.face(window, height, p => {
  p.well(0, y - 16, window, 32);
  p.value(value, { x: 8, y, width: window - 16, size: 14, shape });
  if (chosen) p.line(9, y + 11, window - 9, y + 11, instruments.amber, 1.6);
}));

const header = ({ connected, value }, position) => ui.fixed(window, pitch, instruments.face(window, pitch, p => {
  const number = connected ? value === null ? null : Number(value) : position < 0 ? null : position;
  p.well(0, pitch / 2 - 15, window, 30);
  p.number(number, { x: 7, width: window - 14, format: number === null || Number.isInteger(number) ? "integer" : "default" });
}));

const rail = (names, position, locked, latched) => instruments.face(track, (names.length + 1) * pitch, p => {
  const bottom = row(names.length - 1), tap = row((names.length - 1) / 2), paint = "#626c6f", auto = !locked && !latched;
  (locked ? ["By", "Index"] : ["First", "filled"]).forEach((word, i) => p.text(rod, 9 + 11 * i, word, locked ? "#167863" : auto ? instruments.ink : paint, 11));
  if (auto) p.line(rod - 13, 24, rod + 13, 24, instruments.amber, 2);
  p.line(rod, tap, track, tap, paint, 3);
  p.line(rod, pitch, rod, bottom, "#edf0ed", 8);
  p.line(rod, pitch - 1, rod, bottom - 1, "#515a5e", 7);
  p.line(rod, pitch, rod, bottom, "#252d2e", 4);
  names.forEach((_, i) => {
    p.line(0, row(i), 10, row(i), paint, 2.6);
    post(p, 10, row(i), 4);
  });
  const y = Math.min(bottom, instruments.travel("contact", position < 0 ? pitch : row(position)));
  if (y > pitch) blade(p, y);
  p.draw.rect(rod - 11, y - 9, 22, 19, { radius: 5, fill: "#303739", shadow: { y: 2, blur: 3, color: "#11111170" } });
  p.draw.rect(rod - 10, y - 8, 20, 15, { radius: 4,
    fill: !locked && latched ? gp.linear("#ffd796", "#da8f37") : gp.linear("#fcfcf6", "#aeb6b7") });
  for (const dy of [-4, -1, 2]) {
    p.line(rod - 6, y + dy + 1, rod + 6, y + dy + 1, "#ffffffa0", 1);
    p.line(rod - 6, y + dy, rod + 6, y + dy, "#33373885", 1);
  }
});

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 4h10M2 14h4M12 4v10M12 9h4"/><circle cx="6" cy="14" r="1.3"/>
  </svg>`,
  accent: "#c5acff",
  name: "Switch", description: "Pass on one of several values, by its number or the first that is not empty",
  tags: ["select", "if", "condition", "branch", "choice", "index", "coalesce", "fallback", "seed"],
  config: { index: null, choices: [null, null] },
  validate: {
    index: value => value === null || (typeof value === "string" && /^case(0|[1-9][0-9]*)$/.test(value)),
    choices: values => Array.isArray(values) && values.length >= 2 && values.every(v => v === null),
  },
  inputs: {
    index: role("override", union(boolean(), number())),
    case: variadic(any(), { items: "choices", min: 2 }),
  },
  labels: { inputs: { case: i => String(i) }, outputs: { value: "Selected" } },
  outputs({ shapes, connected }) {
    const cases = rows(shapes).filter(key => connected.includes(key)).map(key => shapes[key]);
    return { value: cases.length > 1 ? union(...cases) : cases[0] ?? literal(null) };
  },
  execute({ config, inputs, connected, forward }) {
    const name = selected(rows(inputs), config.index, connected.includes("index"), key => inputs[key]);
    return name == null ? null : forward(name, "value");
  },
  actions: {
    slide({ config, inputNames, connected, y }) {
      if (connected.includes("index")) return {};
      const names = inputNames.filter(isCase);
      const stop = Math.min(names.length, Math.floor(y * (names.length + 1)));
      const index = names[stop - 1] ?? null;
      return config.index === index ? {} : { index };
    },
  },
  display(context) {
    const { config, ports } = context, names = rows(ports), locked = ports.index.connected;
    const active = selected(names, config.index, locked, name => ports[name].value), position = names.indexOf(active);
    const slider = rail(names, position, locked, names.includes(config.index));
    if (locked) slider.cursor("OperationNotAllowed").onPress(ui.action("slide"));
    else slider.cursor("ns-resize").onDrag(ui.action("slide"));
    return [
      ui.row([
        ui.column([
          ui.ports(header(ports.index, position), { input: "index" }),
          ...names.map(name => ui.ports(pane(pitch, pitch / 2, ports[name].value, ports[name].shape, name === active), { input: name })),
        ], { gap: "joined" }),
        ui.fixed(track, (names.length + 1) * pitch, slider),
        ui.ports(pane(2 * pitch, 1.5 * pitch, context.output("value"), ports[active]?.shape), { output: "value", at: 0.75 }),
      ], { gap: "joined", align: "center" }),
      instruments.addInput("case"),
    ];
  },
};
