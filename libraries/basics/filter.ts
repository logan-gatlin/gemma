import { any, array, boolean, input, node, output, optional, typeOf, type Kind } from "@gemma/core";
import { diagram, indexed, itemOf, mask, mustMatch } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";
import { chip } from "./lists.ts";

const width = 212, height = 132, edge = 8, belt = 42, few = 6, rows = { list: 23, keep: 23 + 47, pit: 101 };

type Keep = readonly (boolean | null)[] | null | undefined;
const kept = (list: readonly unknown[], keep: Keep) => (i: number) => list[i] !== null && (!keep || keep[i] === true);
interface Diagram { readonly count: number; readonly kept: number; readonly shares: readonly number[] }

function portions(count: number, passes: (i: number) => boolean, rows?: Uint32Array): Diagram {
  const columns = Math.min(98, count), shares = [];
  let kept = 0;
  for (let k = 0, first = 0; k < columns; k++) {
    const last = Math.floor((k + 1) * count / columns), before = kept;
    for (let i = first; i < last; i++) if (passes(i)) {
      if (rows) rows[kept] = i;
      kept++;
    }
    shares.push((kept - before) / (last - first));
    first = last;
  }
  return { count, kept, shares };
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
    keep: input(optional(array(boolean())), null, "For each item, whether it stays."),
  },
  outputs: () => ({ kept: output(array(itemOf(typeOf("list"))), "The items that stay.") }),
  execute(given) {
    const source = indexed("list");
    if (source) {
      const keep = mask("keep") ?? given.keep;
      if (keep === null) return null;
      if (keep) mustMatch(["List", "Keep"], source, keep);
      const { length, gaps } = source, rows = new Uint32Array(length);
      const view = portions(length, i => (!keep || keep[i] === true) && (!gaps || !Number.isNaN(gaps.data[i * gaps.width])), rows);
      diagram(view);
      return { kept: source.take(rows.subarray(0, view.kept)) };
    }
    const { list, keep } = given;
    if (!list || keep === null) return null;
    if (keep) mustMatch(["List", "Keep"], list, keep);
    const passes = kept(list, keep);
    return { kept: list.filter((_, i) => passes(i)) };
  },
  display(given, last) {
    const { list, keep } = given, result = last.kept, view = diagram<Diagram>();
    const type = typeOf<Kind>("list"), preview = !type && keep === undefined, values = preview ? [3, null, 2] : list, count = view?.count ?? values?.length ?? 0;
    const passes = values && (preview || result) ? kept(values, keep) : null;
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.path([[5, belt], [width - 5, belt]], { stroke: "steel", width: 4.5 });
      if (!count) return p.show(null, 0, 5, width, 32);
      if (count <= few && values) {
        const pitch = Math.min(66, (width - 2 * edge) / count), half = pitch / 2 - 2, kind = itemOf(type);
        values.forEach((value, i) => {
          const x = width / 2 + (i + 0.5 - count / 2) * pitch, drop = travel("fall:" + i, passes && !passes(i) ? 1 : 0);
          if (drop) {
            p.rect(x - half, belt - 3, 2 * half, 7, "#132325");
            const turn = drop * 1.35, reach = Math.min(0.8 * half, 14);
            for (const side of [-1, 1]) p.path([[x + side * half, belt], [x + side * (half - reach * Math.cos(turn)), belt + reach * Math.sin(turn)]], { stroke: "steel", width: 3.4 });
          }
          if (keep) p.show(keep[i], x - half, rows.keep - 8, 2 * half, 16);
          chip(p, value, x, rows.list + (rows.pit - rows.list) * drop ** 2, pitch - 5, 27, kind, (preview ? 0.55 : 1) * (1 - 0.48 * drop));
        });
      } else if (view || passes) {
        const { kept, shares } = view ?? portions(count, passes!), step = (width - 2 * edge) / shares.length, w = step - Math.min(1, 0.25 * step);
        shares.forEach((share, k) => {
          const x = edge + k * step;
          if (share) p.rect(x, belt - 4 - 28 * share, w, 28 * share, "cable");
          if (share < 1) p.rect(x, belt + 31, w, 28 * (1 - share), "quiet");
        });
        p.show(kept + " / " + count, 0, height - 23, width, 18, { size: 12, color: "quiet" });
      }
    }).ports({ input: "list", output: "kept", at: rows.list / height }).ports({ input: "keep", at: rows.keep / height }));
  },
});
