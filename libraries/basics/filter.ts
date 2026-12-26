import { any, array, boolean, gp, input, instruments, itemOf, literal, mustMatch, node, number, output, ui, union, type Kind } from "@gemma/core";

const width = 212, height = 132, edge = 8, belt = 42, few = 6, rows = { list: 23, keep: 23 + instruments.jack, pit: 101 };

type List = readonly unknown[] | null;
type Keep = readonly (boolean | null)[] | null;
const kept = (list: readonly unknown[], keep: Keep) => (i: number) => list[i] !== null && (!keep || keep[i] === true);

function face(list: List, kind: Kind, keep: Keep, wired: boolean, preview: boolean) {
  const { mint, low, tray, travel } = instruments, count = list?.length ?? 0, chips = count <= few;
  const passes = list && (!wired || keep?.length === count) ? kept(list, keep) : null, flags = passes && chips ? Array.from({ length: count }, (_, i) => passes(i)) : null;
  const pitch = Math.min(66, (width - 2 * edge) / Math.max(1, count)), left = (width - count * pitch) / 2, x = (i: number) => left + (i + 0.5) * pitch;
  const falls = flags ? flags.map((on, i) => travel(`fall:${i}`, on ? 0 : 1)) : [];
  const labels = !chips || !list ? [] : list.map((value, i) => ({ value, x: x(i), width: pitch - 5, height: 27,
    y: rows.list + (rows.pit - rows.list) * (falls[i] ?? 0) ** 2, opacity: 1 - 0.55 * (falls[i] ?? 0) }));
  return tray(width, height, labels, kind, p => {
    const { draw, text } = p;
    p.opening(0, 0, width, height, { fill: "#232d31" });
    draw.rect(1, belt + 3, width - 2, height - belt - 4, { fill: gp.linear("#161e21", "#0b1012") });
    if (wired && chips) draw.rect(1, rows.keep - 9, width - 2, 18, { fill: "#2a373b" });
    p.rod(4, belt, width - 4, belt, 5);
    p.note(!count && "—", { y: rows.list });
    if (!passes) return;
    if (flags) flags.forEach((on, i) => {
      const half = pitch / 2 - 2, open = falls[i];
      if (open > 0) {
        draw.rect(x(i) - half, belt - 3.5, 2 * half, 8, { fill: "#161e21" });
        for (const side of [-1, 1]) {
          const turn = open * 1.35, reach = Math.min(0.8 * half, 14);
          p.rod(x(i) + side * half, belt, x(i) + side * (half - reach * Math.cos(turn)), belt + reach * Math.sin(turn), 3.4);
        }
      }
      if (wired && keep) text(keep[i] === null ? "—" : keep[i] ? "True" : "False", x(i), rows.keep + 4, keep[i] ? mint : low, 11);
    });
    else {
      const columns = Math.min(98, count), step = (width - 2 * edge) / columns;
      let pass = "", drop = "", total = 0;
      for (let k = 0; k < columns; k++) {
        const first = Math.floor(k * count / columns), last = Math.floor((k + 1) * count / columns);
        let on = 0;
        for (let i = first; i < last; i++) on += Number(passes(i));
        total += on;
        const share = on / (last - first), at = edge + k * step, w = step - Math.min(1, 0.25 * step);
        if (share) pass += `M${at} ${belt - 4}h${w}v${-28 * share}h${-w}Z`;
        if (share < 1) drop += `M${at} ${belt + 31}h${w}v${28 * (1 - share)}h${-w}Z`;
      }
      if (pass) draw.path(pass, { fill: mint });
      if (drop) draw.path(drop, { fill: "#75868a" });
      text(`${total} of ${count}`, width / 2, height - 9, low, 12);
    }
  }, p => {
    if (preview) p.veil();
    p.lip(0, 0, width, height);
  });
}

export default node({
  name: "Filter", accent: "#8fc7ff",
  description: "Keep the items of a list that a second list marks true, or all that are not empty",
  tags: ["keep", "remove", "empty", "where", "mask", "cull", "delete", "compact", "drop", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 3h14l-5.4 6.4v5.2l-3.2-1.8V9.4z"/>
  </svg>`,
  inputs: {
    list: input(array(any()), null, "The list to choose from."),
    keep: input(array(union(boolean(), literal(null))), null, "For each item, whether it stays.", { role: "optional" }),
  },
  outputs: ({ shapes }) => ({ kept: output(array(itemOf(shapes.list)), "The items that stay.") }),
  execute({ inputs: { list, keep }, connected }) {
    const wired = connected.includes("keep");
    if (!list || wired && !keep) return null;
    if (keep) mustMatch(["List", "Keep"], list, keep);
    const passes = kept(list, keep);
    return { kept: list.filter((_, i) => passes(i)) };
  },
  display({ ports }) {
    const { list, keep } = ports, preview = !list.connected && !keep.connected;
    const panel = face(preview ? [3, null, 2] : list.value, preview ? number() : itemOf(list.shape), keep.value, keep.connected, preview);
    return [instruments.mount(ui.fixed(width, height, panel), { list: rows.list, keep: rows.keep }, { kept: rows.list })];
  },
});
