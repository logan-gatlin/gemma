import { mustMatch } from "../libraries/core/internal.ts";
import type { Draft, List, Lists, Results, Step, Values, Wants, Weaver } from "./types.ts";

type Turn = readonly [at: number, count: number];
type PickRow = (i: number) => Results;
interface Surroundings extends Pick<Values, "sameValue" | "admit" | "trace"> {
  readonly lists: Lists; readonly weaver: Weaver;
}

export default (api: Surroundings) => {
  "use strict";
  const { lists: { isPacked, at, sole }, sameValue, admit, weaver } = api;
  let picks: readonly number[] = [];

  function admitList(step: Step, name: string, value: unknown) {
    return value === null || !step.unsure.has(name) || Array.isArray(value) || isPacked(value) ? value : sole(admit(step, name, value));
  }

  function mend(step: Step, name: string, value: unknown, refused?: unknown[], take = admit) {
    try {
      return take(step, name, value);
    } catch (error) {
      refused?.push(error);
      return null;
    }
  }

  function reader(list: unknown): (i: number) => unknown {
    if (!isPacked(list)) return (i: number) => (list as readonly unknown[] | null)?.[i] ?? null;
    if (!list.far && !list.holed && list.layout.bare && (list.layout.widths[0] === 0 || list.layout.widths[0] === -2) && !list.layout.loose) {
      const column = list.columns[0];
      return (i: number) => column[i] ?? null;
    }
    const rows = api.lists.open(list) as readonly unknown[];
    return (i: number) => rows[i] ?? null;
  }

  function picker(ports: readonly string[], shared: readonly string[]) {
    const names = [...ports, ...shared].map(name => JSON.stringify(name));
    const bind = ports.map((_, i) => `const c${i} = read(source[${names[i]}]);`).join(" ");
    const fields = names.map((key, i) => `${key === '"__proto__"' ? `[${key}]` : key}: ${i < ports.length ? `c${i}(i)` : `source[${key}]`}`);
    const make = weaver.weave<(read: (list: unknown) => ReturnType<typeof reader>) => (source: Results) => PickRow>(["read"], `return source => { ${bind} return i => ({${fields}}) }`);
    return make?.(list => {
      if ((list as List | null)?.length === 1) {
        const item = at(list, 0);
        return () => item;
      }
      return reader(list);
    }) ?? (source => i => rowOf(ports, source, i));
  }

  function batch(step: Step) {
    const [ports] = step.spread, shared = Object.keys(step.fixed).filter(name => !step.parts.has(name));
    const pick = picker(ports, shared), unsure = ports.filter(name => step.unsure.has(name));
    return (inputs: Results, draft: Draft) => {
      const count = sizeOf(step, ports, inputs), read = pick(inputs);
      const rows = new Array<Results>(count);
      if (!unsure.length) {
        for (let i = 0; i < count; i++) rows[i] = read(i);
        return rows;
      }
      for (let i = 0; i < count; i++) {
        const row = read(i) as Record<string, unknown>;
        for (const key of unsure) {
          try { row[key] = admit(step, key, row[key], draft.error != null); }
          catch (error) {
            row[key] = null;
            draft.error ??= (count > 1 ? "Row " + (i + 1) + ": " : "") + api.trace(error);
          }
        }
        rows[i] = row;
      }
      return rows;
    };
  }

  function sizeOf(step: Step, ports: readonly string[], inputs: Results, display = false) {
    let first: string | undefined, length: number | undefined, late: number | undefined;
    for (const name of ports) {
      const list = inputs[name] as List | null;
      if (step.late.has(name)) {
        if (list) late = Math.max(late ?? 0, list.length);
        continue;
      }
      length ??= 1;
      if (!list || list.length === 1) continue;
      if (first !== undefined) {
        if (!display) mustMatch([step.labels[first], step.labels[name]], inputs[first] as List, list);
        continue;
      }
      first = name;
      length = list.length;
    }
    return length ?? late ?? 1;
  }

  function keys(step: Step, inputs: Results) {
    const [ports] = step.spread;
    if (!ports) return null;
    const length = sizeOf(step, ports, inputs, true);
    for (const name of ports) {
      const list = inputs[name] as List | null;
      if (!list || !length || list.length !== length) continue;
      const ids = new Set<string | number>();
      for (let i = 0; i < length; i++) {
        const id = (at(list, i) as { id?: unknown } | null)?.id;
        if (!(typeof id === "string" || typeof id === "number") || ids.has(id)) break;
        ids.add(id);
      }
      if (ids.size === length) return [...ids];
    }
    return null;
  }

  function rowOf(ports: readonly string[], inputs: Results, i: number) {
    const row = { ...inputs };
    for (const name of ports) {
      const list = inputs[name] as List | null;
      row[name] = at(list, list?.length === 1 ? 0 : i);
    }
    return row;
  }

  const isShort = (item: readonly Turn[]) => item.reduce((count, [, own]) => count * own, 1) <= 12;
  function shown(step: Step, inputs: Results, value: Results | null, wants?: Wants) {
    const [ports] = step.spread, length = ports ? sizeOf(step, ports, inputs, true) : 1;
    const outputs = Object.entries(value ?? {}), count = Math.max(length, (outputs[0]?.[1] as List | null)?.length ?? 0);
    const chosen = Math.max(0, Math.min(picks[0] ?? 0, count - 1));
    let given = inputs;
    if (ports) {
      const row = rowOf(ports, inputs, chosen);
      for (const name of step.parts) row[name] = mend(step, name, row[name]);
      given = row;
    }
    const selected = value && Object.fromEntries(outputs.map(([name, list]) => [name, at(list, chosen)]));
    const columns: Record<string, List> = {};
    if (wants) for (const name of Object.keys(inputs)) {
      if (!ports) columns[name] = [inputs[name]];
      else if (step.parts.has(name)) {
        const list = inputs[name] as List | null;
        if (list?.length === length) columns[name] = list;
        else Object.defineProperty(columns, name, { enumerable: true, get: () => Array.from({ length }, (_, i) => at(list, list?.length === 1 ? 0 : i)) });
      }
      else Object.defineProperty(columns, name, { enumerable: true, get: () => Array(length).fill(inputs[name]) });
    }
    const all = wants && {
      at: chosen,
      inputs: columns,
      outputs: Object.fromEntries(outputs.map(([name, values]) => [name, values ?? []])),
    };
    return { inputs: given, value: selected, all,
      item: count > 1 ? [[chosen, count]] satisfies Turn[] : undefined };
  }

  return {
    shown, mend, admitList, isShort, batch, keys,
    get picks() { return picks; },
    pick(next: readonly number[] = []) { if (!sameValue(next, picks)) picks = next; },
  };
};
