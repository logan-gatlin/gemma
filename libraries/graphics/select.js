import { array, choice, gp, input, instruments, number, ui, union, vector } from "@gemma/core";
import { board, clip, grip, hairline, paper, picture, pin, proof, rescale, settle, squareRule, strip, view } from "./board.js";
import { bounds, drawing } from "./drawing.js";
import { assemble, cut, pieces, pose, silhouette } from "./pieces.js";
import { typeset } from "./typeset.js";

let specimen;
const example = () => specimen ??= cut(typeset({
  text: "Aa Bb\nCc Dd", size: 168, weight: "Medium", align: "Center", position: [0, 0], tracking: 0, leading: 1.25,
}), "Characters", [0.12, 0.16, 0.16, 1]);

const { floor, max, min } = Math;
const sheet = { width: 308, height: 176 }, accent = "#ffd84a";
const kinds = ["All", "Characters", "Words", "Lines"], motions = ["Arrive", "Leave"];

const eases = {
  Linear: away => away,
  Smooth: away => away * away * (3 - 2 * away),
  Settle: away => away ** 3,
  Overshoot: away => away * away * (2.70158 * away - 1.70158),
};

function plan(elements, { progress, first, count }, { by, motion, ease }) {
  const from = floor(first), to = from + floor(count) - 1;
  const picked = elements.map(({ [by.toLowerCase()]: range }) => by === "All" || to >= from && range[0] <= to && range[1] >= from);
  const total = picked.filter(Boolean).length, list = Array.isArray(progress);
  const own = list && progress.length === total && total < elements.length;
  let turn = 0;
  const share = picked.map((on, i) => !on ? null : list ? progress[own ? turn++ : i] ?? null : progress);
  const away = share.map(n => {
    if (n === null) return 0;
    const rest = motion === "Arrive" ? 1 - n : n;
    return rest > 0 && rest < 1 ? eases[ease](rest) : rest;
  });
  return { picked, share, away, expected: own ? total : elements.length };
}

const missing = (values, { by }) => Object.keys(values).some(key => values[key] === null && (by !== "All" || key !== "first" && key !== "count"));

function boxes(elements) {
  const rows = new Map(), all = elements.map(({ position: [x, y], drawing, lines: [line] }) => {
    const [left, bottom, right, top] = bounds(drawing) ?? [0, 0, 0, 0];
    if (!rows.has(line)) rows.set(line, { bottom: Infinity, top: -Infinity });
    const row = rows.get(line);
    row.bottom = min(row.bottom, y + bottom);
    row.top = max(row.top, y + top);
    return { row, left: x + left, right: x + right };
  });
  return all.map(({ row, ...box }) => ({ ...box, ...row, row }));
}

function nearest(all, [x, y]) {
  const outside = (n, low, high) => max(low - n, n - high, 0);
  const far = all.map(box => [outside(y, box.bottom, box.top), outside(x, box.left, box.right)]);
  return far.reduce((best, [dy, dx], i) => dy < far[best][0] || dy === far[best][0] && dx < far[best][1] ? i : best, 0);
}

const marked = (places, { picked, share }, at) => p => {
  const box = (x0, y0, x1, y1) => {
    const [l, r] = [x0, x1].map(x => max(1, min(sheet.width - 1, x)).toFixed(2)), [t, b] = [y0, y1].map(y => max(1, min(sheet.height, y)).toFixed(2));
    return `M${l} ${t}H${r}V${b}H${l}Z`;
  };
  let marker = "", tracks = "", bars = "";
  for (const line of Map.groupBy(places.filter((_, i) => picked[i]), place => place.row).values()) {
    const [x0, y0] = at.at([min(...line.map(place => place.left)), line[0].top]), [x1, y1] = at.at([max(...line.map(place => place.right)), line[0].bottom]);
    marker += box(x0 - 2, y0 - 2, x1 + 2, y1 + 2);
  }
  places.forEach(({ left, right, bottom }, i) => {
    if (share[i] === null) return;
    const [x0, y] = at.at([left, bottom]), [x1] = at.at([right, 0]);
    tracks += box(x0, y + 4, x1, y + 6.6);
    bars += box(x0, y + 4, x0 + (x1 - x0) * max(0, min(1, share[i])), y + 6.6);
  });
  if (marker) p.draw.path(marker, { fill: "#ffd84ac0" });
  if (tracks) p.draw.path(tracks, { fill: "#6cc9a750" });
  if (bars) p.draw.path(bars, { fill: "#3fae88" });
};

export default {
  name: "Select",
  description: "Pick letters, words or lines of a text and move them in or out",
  tags: ["text", "letters", "characters", "words", "lines", "range", "reveal", "kinetic", "title", "type", "typography", "stagger", "per element", "animation"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 12.4H11.6V3.4H2Z" fill="#ffd84a" stroke="none"/><path d="M4.2 10.4 6.8 5.2 9.4 10.4" stroke="#20282b"/><path d="M15 2V14M13 2H17M13 14H17" stroke="#ffd84a"/>
  </svg>`,
  inputs: {
    elements: pieces(),
    progress: input(union(number(), array(number())), 1),
    first: input(number(), 1),
    count: input(number(), 1),
    shift: input(vector(2), [0, -40]),
    rotation: input(number(), 0),
    scale: input(number(), 1),
    opacity: input(number(), 0),
  },
  outputs: { drawing: drawing(), elements: pieces() },
  config: { by: "All", motion: "Arrive", ease: "Settle", square: 100 },
  validate: { by: choice(...kinds), motion: choice(...motions), ease: choice(...Object.keys(eases)), square: squareRule },
  pixels: false,
  execute({ inputs, config }) {
    if (missing(inputs, config)) return null;
    const { away } = plan(inputs.elements, inputs, config), elements = inputs.elements.map((element, i) => pose(element, inputs, away[i]));
    return { drawing: assemble(elements), elements };
  },
  actions: {
    rescale,
    shift({ start, dx, dy, shift }) {
      const reach = 22 / view({ ...sheet, square: start.square }).scale * (shift ? 0.1 : 1), [x, y] = start.shift;
      return dx || dy ? { shift: [x + dx * reach, y - dy * reach].map(n => settle(n, start.square, shift)) } : {};
    },
    pick({ start, inputs, connected, from, dx, dy }) {
      const elements = connected.includes("elements") ? inputs.elements : example();
      const all = start.by === "All";
      if (!elements?.length || all && !dx && !dy) return {};
      const single = kinds.slice(1, 3).find(kind => elements.every(({ [kind.toLowerCase()]: [a, b] }) => a === b)) ?? "Lines";
      const by = all ? single : start.by, at = view({ ...sheet, square: start.square }), places = boxes(elements);
      const [a, b] = [[from.x, from.y], [from.x + dx, from.y + dy]]
        .map(([x, y]) => elements[nearest(places, at.from([x * sheet.width, y * sheet.height]))][by.toLowerCase()]);
      const first = min(a[0], b[0]);
      return { by, first, count: max(a[1], b[1]) - first + 1 };
    },
  },
  display(context) {
    const { config, ports } = context, { by, square } = config, at = view({ ...sheet, square }), free = !ports.shift.connected;
    const values = Object.fromEntries(Object.keys(ports).map(key => [key, instruments.sample(context, key)]));
    const preview = !ports.elements.connected;
    if (preview) values.elements = example();
    const { elements, progress, shift } = values, places = elements ? boxes(elements) : [];
    const planned = elements && !missing(values, config) && plan(elements, values, config);
    const result = preview && planned ? assemble(elements.map((piece, i) => pose(piece, values, planned.away[i]))) : context.output("drawing");
    const seen = i => at.at(elements[i].position).every((n, axis) => n > 4 && n < [sheet.width, sheet.height][axis] - 4);
    const held = planned ? places.findLastIndex((_, i) => planned.picked[i] && seen(i)) : -1;
    const from = held >= 0 ? elements[held].position : elements?.length ? null : [0, 0];
    const rod = from && shift && [from, [from[0] + shift[0], from[1] + shift[1]]].map(at.at), end = rod && rod[1];
    const reached = end && end[0] > -6 && end[0] < sheet.width + 6 && end[1] > -6 && end[1] < sheet.height + 6;
    const base = (p, size) => {
      paper(p, size);
      if (planned) marked(places, planned, at)(p);
      hairline(p, silhouette((elements ?? []).filter((_, i) => !planned || planned.away[i])), at, sheet);
    };
    const face = board({ ...sheet, square, keys: "rescale", sheet: base, picture: result && picture([result], sheet, at) }, p => {
      if (preview) proof(p);
      if (!rod) return;
      if (held >= 0) hairline(p, silhouette([pose(elements[held], values, 1)]), at, sheet, { stroke: "#1a2023a0", fill: "#1a202330" });
      for (const [a, b] of clip(rod, sheet)) p.rod(...a, ...b, 3);
      if (reached) pin(p, end, { locked: !free });
    }, [
      gp.div().absolute().left(0).top(0).size(sheet.width, sheet.height).cursor("text").onDrag(ui.action("pick")),
      ...reached && free ? [grip(end, "shift")] : [],
    ]);
    const listed = ports.progress.connected && Array.isArray(progress), numbers = listed && progress.length;
    const setting = (key, label, options) => instruments.scaleField(context, key, label, { width: 232, ...options });
    const range = (key, label, least) => ui.ports(setting(key, label, { format: "integer", min: least, inactive: by === "All" }),
      { input: key, role: by === "All" ? "optional" : "override" });
    const percent = { format: "percentage", min: 0, max: 1, span: [0, 1] };
    return [ui.row([
      ui.column([
        ui.ports(ui.labelValue("Elements", preview ? "—" : elements && String(elements.length)), { input: "elements" }),
        listed ? ui.ports(ui.labelValue("Progress", planned && numbers !== planned.expected ? `${numbers} of ${planned.expected}` : `${numbers} values`), { input: "progress" })
          : setting("progress", "Progress", percent),
        ui.column([range("first", "First", 1), range("count", "Count", 0)], { gap: "joined" }),
        ui.ports(ui.column([
          setting("shift", "Shift X", { path: [0], pitch: 10 }),
          setting("shift", "Shift Y", { path: [1], pitch: 10 }),
        ], { gap: "joined" }), { input: "shift" }),
        ui.column([
          setting("rotation", "Rotation", { unit: "°", step: 5, pitch: 5 }),
          setting("scale", "Scale", { format: "percentage", min: 0, pitch: 0.1 }),
          setting("opacity", "Opacity", percent),
        ], { gap: "joined" }),
      ]),
      ui.column([
        ui.terminals(face, { outputs: { drawing: "Drawing", elements: "Elements" } }),
        strip("Pick", "by", kinds),
        strip("Motion", "motion", motions),
        strip("Ease", "ease", Object.keys(eases)),
      ]),
    ], { gap: "section", align: "start" })];
  },
};
