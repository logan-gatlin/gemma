import { any, array, gp, input, instruments, node, number, output, ui, withGaps, type Good, type Kind, typeOf } from "@gemma/core";
import { atMost, clamp, itemOf, lengthOf } from "@gemma/core/internal.ts";
import { example } from "./lists.ts";

const maxItems = 16 * 1024 * 1024;
const bounds = { min: 0, max: 0xffffffff };
const countOf = (copies: number) => clamp(Math.floor(copies), bounds.min, bounds.max);
const width = 212, height = 94, slit = 201, edge = 6, room = slit - edge - 9, gap = 2, apart = 6, rows = { list: 20, tape: 70 };

function outputLength(size: number | undefined, copies: number) {
  if (copies === 1 || size === undefined) return size;
  return size * copies <= maxItems ? size * copies : undefined;
}

function printer(list: readonly unknown[] | null, kind: Kind, copies: number, preview: boolean) {
  const { tray, chipWidth, mint } = instruments, { linear } = gp, count = list?.length ?? 0, places = Math.max(1, copies);
  const fitted = (room - (count - 1) * apart - count * (places - 1) * gap) / (count * places);
  const card = Math.max(18, Math.min(chipWidth(list, kind), fitted)), used = count * (places * (card + gap) - gap) + (count - 1) * apart;
  const more = used > room + 0.01, end = edge + room - (more ? 14 : 0), labels: Good[] = [];
  let x = edge + Math.max(0, (room - used) / 2), brackets = "";
  for (const value of list ?? []) {
    const shown = Math.min(places, Math.floor((end - x + gap + 0.01) / (card + gap)));
    if (shown < 1) break;
    const last = x + shown * (card + gap) - gap;
    labels.push({ value, x: (x + last) / 2, y: rows.list - 2, width: card, height: 23 });
    for (let k = 0; copies && k < shown; k++) labels.push({ value, x: x + k * (card + gap) + card / 2, y: rows.tape - 0.5, width: card, height: 26, opacity: preview ? 0.4 : 1 });
    if (copies) brackets += `M${x + 1} 32.5v3H${last - 1}` + (shown < copies ? "" : "v-3");
    x = last + apart;
  }
  return tray(width, height, labels, kind, p => {
    const { draw, line, text } = p, top = rows.tape - 17;
    p.well(0, 0, width, 2 * rows.list);
    p.opening(slit - 1, top - 7, 13, 48);
    draw.rect(3, top + 2.5, slit + 1, 33, { fill: "#0b101330" });
    draw.rect(3, top, slit + 2, 33, { fill: linear("#f3dfa6", "#e6cb84") });
    line(3.5, top + 0.5, 3.5, top + 32.5, "#a98d45", 1);
    p.note(!count && "—", { y: rows.list });
    if (brackets) p.path(brackets, mint + "90", 1.2);
    if (more) text("…", width - 10, rows.list + 3, mint, 12, "end");
    if (more && copies) text("…", slit - 11, rows.tape + 4, "#453924", 12, "end");
  }, p => {
    const { draw, line } = p, top = rows.tape - 24, end = top + 48;
    if (preview) p.veil({ height: 2 * rows.list });
    const blade = (tip: number, root: number, back: number, drop: number) => {
      let teeth = `M${back} ${top + drop}H${root}`;
      for (let at = top; at < end; at += 4) teeth += `L${tip} ${at + 2}L${root} ${Math.min(at + 4, end - drop)}`;
      return teeth + `H${back}Z`;
    };
    draw.rect(slit - 7, top + 7, 13, 33, { fill: linear("#1a140500", "#1a1405e0", 90) });
    draw.rect(slit + 5, top + 1, 6, 46, { radius: 2, fill: "#0e1416" });
    draw.rect(slit - 11, top + 7, 5, 33, { fill: linear("#1a140500", "#1a140560", 90) });
    draw.path(blade(slit - 7.6, slit - 4.6, slit + 3.4, 0), { fill: "#39454a" });
    draw.path(blade(slit - 6, slit - 3.6, slit + 2.6, 0.9), { fill: "#c3cccd" });
    line(slit - 2.8, top + 1, slit - 2.8, end - 1, "#f9fcfb", 1.3);
    for (const at of [top + 4.4, end - 4.4]) p.screw(slit - 0.2, at, 2.4);
  });
}

export default node({
  name: "Repeat",
  inputs: {
    list: input(array(any()), null, "The list whose items are repeated."),
    count: input(number({ ...bounds, step: 1 }), 2, "How many times each item appears."),
  },
  outputs: ({ count }) => ({
    repeated: output(array(itemOf(typeOf("list")), typeOf("count") ? undefined : outputLength(lengthOf(typeOf("list")), countOf(count))), "The list with every item repeated."),
  }),
  execute({ inputs: { list, count: given } }) {
    if (list === null || given === null) return null;
    const copies = countOf(given);
    if (copies === 1) return { repeated: list };
    atMost(list.length * copies, maxItems, "items");
    const repeated = new Array(list.length * copies);
    for (let i = 0; i < list.length; ++i)
      repeated.fill(list[i], i * copies, (i + 1) * copies);
    return { repeated: withGaps(repeated) };
  },
  display(context) {
    const { ports } = context, preview = !ports.list.connected;
    const list = preview ? example : ports.list.value, kind = preview ? number() : itemOf(ports.list.shape);
    const given = instruments.sample(context, "count"), copies = given === null ? 0 : countOf(given), { error } = context;
    const face = error ? instruments.screen(height, p => instruments.complain(p, error), width)
      : ui.fixed(width, height, printer(given === null ? null : list, kind, copies, preview));
    return [
      instruments.mount(face, { list: rows.list }, { repeated: rows.tape }),
      ui.number("count"),
    ];
  },

  description: "Repeat each item of a list",
  tags: ["array", "vector", "copy", "duplicate", "samples"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7">
    <path d="M6.85 6.85H3q-1.15 0-1.15 1.15v7q0 1.15 1.15 1.15h7q1.15 0 1.15-1.15v-3.85"/>
    <rect x="6.85" y="1.85" width="9.3" height="9.3" rx="1.15"/>
  </svg>`,
  accent: "#55d9c1",
});
