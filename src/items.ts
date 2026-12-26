import type { Kind, Table } from "../libraries/core/index.ts";
import type { Clock, Clocks, Config, Copied, Core, Def, Disk, Draft, Everything, Lane, Lanes, Layout, List, Lists, Loose, Memory, Packed, Pictures, Results, Run, Sample, Sounds, Span, Step, Telling, Until, Values, Wants, Weaver } from "./types.ts";

type Ids = Float64Array | readonly unknown[];
type Kept = Memory | null;
interface Reader { readonly columns: unknown; read(columns: never, i: number): unknown }
interface Held {
  readonly by: string | null; readonly ids: Ids | null; readonly count: number; readonly items: readonly Kept[] | null; readonly states: List | null; readonly stale: readonly (readonly [number, Kept])[] | null; readonly rests: readonly boolean[] | null;
  readonly passing: readonly number[]; readonly told: readonly (readonly [number, unknown])[]; readonly untils: readonly (readonly [number, Until])[]; readonly faults: readonly (readonly [number, string])[]; readonly token?: undefined; readonly window?: undefined;
}
interface Queued { readonly token: object; readonly serial: number; readonly arrived: number; readonly ticks: number; readonly pending?: Results; readonly window?: Span; readonly own: Kept }
interface Place { readonly values: Results; readonly path: readonly number[]; readonly node?: Kept }
type Turn = readonly [at: number, count: number];
type Recaller = (lists: readonly Reader[], shared: Results, outs: readonly Reader[], config: Config, states: Reader, stale: ReadonlyMap<number, Kept>) => (place: number) => Kept;
type Sweeper = (
  execute: Def["execute"], context: object, draft: Draft, lists: readonly Packed[], shared: Results, outs: readonly ReturnType<Lists["grow"]>[], from: number, count: number, before: readonly Packed[] | null, placeOf: (i: number) => number,
  again: (i: number, place: number) => Results | undefined, trail: (string | number)[], depth: number, ids: Ids | null, fault: (i: number, error: unknown) => void, told: (i: number) => void, recall: (place: number) => Kept,
  keep: (i: number, value: unknown) => void, chosen: number, past: readonly Packed[] | null, carry: (i: number, place: number) => void, rested?: readonly boolean[] | null,
) => number;
interface Surroundings extends Pick<Lists, "freezeTree">, Pick<Telling, "troubleOf">, Pick<Values, "rowsOf" | "empties" | "sameValue" | "emptyOutputs" | "admit" | "valued" | "hand"> {
  readonly lists: Lists; readonly weaver: Weaver; readonly disk: Disk; readonly clocks: Clocks; readonly mustMatch: Core["mustMatch"]; readonly hold: Pictures["hold"]; readonly spot: Sounds["spot"];
  sizeOf(value: unknown): number; ticksFor(seconds: number, hz: number): number; excuse(draft: Draft, error: unknown, clock: Clock | null, ticks?: number): string | undefined; spoiled(): never;
}

export default (api: Surroundings) => {
  "use strict";
  const { lists: { isPacked, isHoled, pack, again, gather, open, adopt, grow, layoutFor, settle, at, matches }, mustMatch, rowsOf, empties, sameValue, sizeOf, emptyOutputs, ticksFor, freezeTree, troubleOf, excuse, admit, valued, hand, spoiled, hold, spot, disk, clocks, weaver } = api;
  const crowded = { message: "There is no memory left for this delay. Use a shorter delay or smaller values.", passing: true };
  const scalars: Table<Copied | undefined> = { number: layoutFor(0), string: layoutFor(""), boolean: layoutFor(false) };
  let picks: readonly number[] = [];

  function gapIn(spec: Kind, value: unknown): number[] | null {
    if (!isHoled(value) || spec === "any") return null;
    if (spec.union) {
      const gaps = spec.union.map(member => gapIn(member, value));
      return gaps.includes(null) ? null : gaps[0];
    }
    const free = !!spec.items && empties(spec.items), deep = !isPacked(value);
    if (free && !deep) return null;
    for (let i = 0; i < (value as List).length; i++) {
      const item = at(value, i), inner = item === null ? free ? null : [] : deep ? gapIn(spec.items ?? spec, item) : null;
      if (inner) return [i, ...inner];
    }
    return null;
  }

  function fitted(step: Step, name: string, value: unknown) {
    const gap = gapIn(step.wants[name], value);
    if (gap) throw `I${gap.reduce<string>((label, i) => `item ${i} of ${label}`, step.labels[name]).slice(1)} is empty.`;
    return admit(step, name, value);
  }

  function mend(step: Step, name: string, value: unknown, refused?: unknown[]) {
    try {
      return fitted(step, name, value);
    } catch (error) {
      refused?.push(error);
      return null;
    }
  }

  function countOf(step: Step, ports: readonly string[], inputs: Results): number | undefined {
    let first: string | undefined;
    for (const port of ports) {
      if (inputs[port] === null) continue;
      first ??= port;
      mustMatch([step.labels[first], step.labels[port]], inputs[first] as List, inputs[port] as List);
    }
    return first === undefined ? undefined : (inputs[first] as List | undefined)?.length;
  }

  function idOf(item: unknown) {
    const id = item !== null && typeof item === "object" ? (item as { readonly id?: unknown }).id : undefined;
    return typeof id === "string" || typeof id === "number" ? id : undefined;
  }

  const rising = new WeakSet();
  function rises(ids: Ids) {
    for (let i = 0; i < ids.length; i++) if (typeof ids[i] !== "number" || !(i ? Number(ids[i]) > Number(ids[i - 1]) : ids[i] === ids[i])) return false;
    return !!rising.add(ids);
  }

  function idsOf(ports: readonly string[], inputs: Results, known?: Ids | null): Ids | null {
    for (const port of ports) {
      const given = inputs[port] as Exclude<List, Packed> & { readonly rows?: List } | null | undefined, list = given?.rows ?? given, ids: Ids | null = isPacked(list) ? list.column("id") : list?.length && idOf(list[0]) !== undefined ? list.map(idOf) : null;
      if (!ids) continue;
      if (known?.length === ids.length && ids.every((id, i) => id === known[i])) return known;
      if (rises(ids) || ids.every((id: unknown) => id === id && id != null) && new Set<unknown>(ids).size === ids.length) return ids;
    }
    return null;
  }

  function placesOf(ids: Ids | null, old: { readonly ids: Ids | null } | null) {
    if (!ids || !old?.ids || ids === old.ids) return null;
    if (rising.has(ids) && rising.has(old.ids)) {
      const places = new Int32Array(ids.length);
      for (let i = 0, k = 0; i < ids.length; i++) {
        while (Number(old.ids[k]) < Number(ids[i])) k++;
        places[i] = old.ids[k] === ids[i] ? k : -1;
      }
      return places;
    }
    const places = new Map(Array.from<unknown, readonly [unknown, number]>(old.ids, (id, i) => [id, i]));
    return Int32Array.from<unknown>(ids, id => places.get(id) ?? -1);
  }

  function movesOf(lists: readonly unknown[], before: readonly unknown[]) {
    const k = lists.findIndex((list, k) => typeof at(list, 0) === "string" && typeof at(before[k], 0) === "string");
    if (k < 0 || lists[k] === before[k]) return null;
    const [list, old] = [lists[k], before[k]].map(list => open(list) as readonly unknown[]), places = new Map(old.map((text, i) => [text, i]));
    return list.map((text, i) => text === old[i] ? i : places.get(text) ?? -1);
  }

  function carried(step: Step, value: Results, from: Results = {}, to: Results, depth = 0): Results {
    const ports = step.spread[depth], names = Object.keys(step.outputs), known = (names.map(name => value[name]).find(Boolean) as List | undefined)?.length;
    if (!ports || known === undefined) return value;
    const lists = ports.map(port => to[port] as List | null), before = ports.map(port => from[port]), count = lists.find(Boolean)?.length;
    if (count === undefined) return emptyOutputs(step.outputs);
    if (lists.every((list, k) => list === before[k]) || lists.some(list => list && list.length !== count)) return value;
    const ids = idsOf(ports, to), places = placesOf(ids, { ids: idsOf(ports, from) }) ?? (ids ? null : movesOf(lists, before));
    const deep = depth + 1 < step.spread.length, used = new Set(places);
    if (!deep && !places && count === known) return value;
    const items = Array.from({ length: count }, (_, i): Results | null => {
      const moved = places?.[i] ?? -1, place = moved >= 0 ? moved : used.has(i) ? -1 : i;
      if (place < 0 || place >= known) return null;
      const item: Results = Object.fromEntries(names.map(name => [name, value[name] && at(value[name], place)]));
      return deep ? carried(step, item, pickEach(ports, from, place), pickEach(ports, to, i), depth + 1) : item;
    });
    return Object.freeze(Object.fromEntries(names.map(name => [name, gather(items.map(item => item?.[name] ?? null))])));
  }

  const untilOf = ({ files, due }: Pick<Draft, "files" | "due">): Until | undefined => files || due !== undefined ? { files: [...files ?? []], due: due ?? null } : undefined;
  const over = ({ files, due }: Until, film: Draft["film"]) => due !== null && due <= (film ? film.tick : clocks.now()) || files.some(([path, stamp]) => disk.stamp(path) !== stamp);

  function follow(draft: Draft, { files, due }: Until) {
    for (const [path, stamp] of files) {
      const known = draft.files ??= new Map();
      if (!known.has(path)) known.set(path, stamp);
    }
    if (due !== null) draft.due = Math.min(draft.due ?? Infinity, due);
  }

  const all = (list: readonly string[], text: (k: number, name: string) => string) => list.map((name, k) => text(k, JSON.stringify(name))).join("\n");

  function recallerOf(ports: readonly string[], shared: readonly string[], names: readonly string[]) {
    return weaver.weave<Recaller>(["lists", "shared", "outs", "config", "states", "stale"], `
      ${all(ports, k => `const { columns: c${k}, read: read${k} } = lists[${k}];`)}
      ${all(shared, (k, name) => `const s${k} = shared[${name}];`)}
      ${all(names, k => `const { columns: o${k}, read: see${k} } = outs[${k}];`)}
      const { columns: c, read } = states;
      return i => i < 0 ? null : stale.has(i) ? stale.get(i) : {
        inputs: { ${all(ports, (k, name) => `${name}: read${k}(c${k}, i),`)} ${all(shared, (k, name) => `${name}: s${k},`)} },
        outputs: { ${all(names, (k, name) => `${name}: see${k}(o${k}, i),`)} },
        config, state: read(c, i),
      };`);
  }

  const readerOf = (list: unknown): Reader => isPacked(list) ? { columns: list.columns, read: list.layout.read } : { columns: list, read: at };

  function sweeperOf(ports: readonly string[], shared: readonly string[], names: readonly string[], groups: Table<readonly string[]>, keeps: boolean, turns: boolean) {
    const owned = new Set(Object.values(groups).flat()), own = (name: string) => `inputs[${JSON.stringify(name)}]`, row = (key: string, of: string) => `${JSON.stringify(key)}: ${of},`;
    const whole = !owned.size ? "inputs" : `{ ${[...ports, ...shared].filter(name => !owned.has(name)).map(name => row(name, own(name))).join(" ")} ${Object.entries(groups).map(([key, members]) => row(key, `[${members.map(own)}]`)).join(" ")} }`;
    return weaver.weave<Sweeper>(["execute", "context", "draft", "lists", "shared", "outs", "from", "count", "before", "placeOf", "again", "trail", "depth", "ids", "fault", "told", "recall", "keep", "chosen", "past", "carry", "rested"], `
      ${all(ports, k => `const { columns: c${k}, layout: { read: read${k}, same: same${k} } } = lists[${k}], p${k} = before?.[${k}].columns;`)}
      ${all(shared, (k, name) => `const s${k} = shared[${name}];`)}
      ${all(names, k => `const { columns: o${k}, layout: { write: write${k}, move: move${k} } } = outs[${k}], q${k} = past?.[${k}].columns;`)}
      let first = true;
      for (let i = from; i < count; i++) {
        const place = ${keeps ? "" : "before === null ? -1 : "}placeOf(i);
        let value;
        if (${keeps ? "before !== null && " : ""}place >= 0 && ${ports.map((_, k) => `same${k}(c${k}, i, p${k}, place)`).join(" && ")}) {
          if (past === null) value = again(i, place);
          else ${turns ? "if (rested[place]) " : ""}{
            ${all(names, k => `if (!move${k}(o${k}, i, q${k}, place)) outs[${k}].skip(i);`)}
            ${keeps || turns ? "carry(i, place);" : ""}
            continue;
          }
        }
        if (value === undefined) {
          trail[depth] = ids === null ? i : ids[i];
          const inputs = { ${all(ports, (k, name) => `${name}: read${k}(c${k}, i),`)} ${all(shared, (k, name) => `${name}: s${k},`)} };
          draft.inputs = inputs;
          context.inputs = ${whole};
          ${keeps ? "const last = context.previous = draft.last = recall(place); draft.state = last === null ? null : last.state;" : ""}
          ${turns ? "draft.rest = false; draft.quiet = i !== chosen;" : ""}
          try {
            value = execute(context);
            ${keeps || turns ? "keep(i, value);" : ""}
          } catch (error) { fault(i, error); value = null; }
          if (draft.told !== undefined) told(i);
        }
        if (value === null) { ${all(names, k => `outs[${k}].skip(i);`)} continue; }
        if (typeof value !== "object") return i;
        if (first) {
          let n = 0;
          for (const name in value) n++;
          if (n !== ${names.length}) return i;
          first = false;
        }
        ${all(names, (k, name) => `const x${k} = value[${name}]; if (x${k} === null) outs[${k}].skip(i); else if (!write${k}(o${k}, i, x${k})) return i;`)}
      }
      return count;`);
  }

  function level(step: Step, ports: readonly string[], depth: number, run: Run, fits: Loose): Run {
    const { def, outputs: contract, config, signature } = step;
    const shared = Object.keys(step.fixed).filter(name => !ports.includes(name));
    const names = Object.keys(contract);
    const rows = names.map(name => rowsOf(contract[name])), exact = names.map(name => valued(contract[name]));
    const plain = step.swift && rows.every((kind, k) => kind || !exact[k]) && step.swift;
    const fitFor = (k: number, item: unknown, deep: boolean): Layout | null | undefined => item === null ? null : exact[k] && typeof item !== "object" ? undefined : (deep || exact[k] ? null : layoutFor(item)) ?? rows[k] ?? undefined;
    const wanted = ports.map(port => plain && step.unsure.has(port) && step.parts.has(port) ? rowsOf(step.wants[port]) : null), whole = ports.map(() => new WeakMap<Packed, List | null>());
    function wholeOf(k: number, list: unknown) {
      const layout = wanted[k];
      if (!layout || !isPacked(list) || !list.layout.loose) return null;
      let made = whole[k].get(list);
      if (made === undefined) whole[k].set(list, made = again(list, layout, true) ?? null);
      return made;
    }
    const lasts = def.remembers || def.delay !== undefined, keeps = lasts || depth + 1 < step.spread.length;
    const sweeperFor = () => sweeperOf(ports, shared, names, def.names, keeps, def.everyTick), recallerFor = () => recallerOf(ports, shared, names);
    let [sweeper, recaller] = weaver.all ? [sweeperFor(), recallerFor()] : [];
    return (inputs, clock, previous, draft) => {
      draft.inputs = inputs;
      const old = previous?.state as Held | null | undefined ?? null, known = old?.count ?? 0;
      const arrived = countOf(step, ports, inputs), count = arrived ?? (lasts ? known : 0);
      if (!count && arrived === undefined) {
        draft.state = old && { ...old, by: null };
        draft.rest = draft.idle = true;
        return emptyOutputs(contract);
      }
      const ids = arrived === undefined ? old?.ids ?? null : idsOf(ports, inputs, old?.ids);
      const fit = ports.map((port, k) => wholeOf(k, inputs[port])), lists: readonly unknown[] = ports.map((port, k) => fit[k] ?? inputs[port]);
      const before: readonly unknown[] = ports.map((port, k) => wholeOf(k, previous?.inputs[port]) ?? previous?.inputs[port] ?? null);
      const places = placesOf(ids, old) ?? (def.background && !keeps && !ids && old ? movesOf(lists, before) : null);
      const reusable = !def.speaker && !def.drives && !def.saves && !draft.fresh && old?.by === signature &&
        shared.every(name => sameValue(inputs[name], previous?.inputs[name]));
      const columns = names.map(() => new Array<unknown>(count)), past: readonly unknown[] = names.map(name => previous?.outputs[name] ?? null);
      const kept = keeps ? new Array<Kept>(count) : null, rests = def.everyTick ? new Array<boolean>(count) : null;
      const chosen = Math.min(picks[depth] ?? 0, count - 1);
      const faults = new Map<number, string>(), passing: number[] = [], earlier = new Map(old?.faults), base = { ...inputs };
      const told = new Map<number, unknown>(), spoken = new Map(old?.told), untils = new Map<number, Until>(), waited = new Map(old?.untils), loose: Loose = {};
      let direct = !!plain && lists.every(isPacked), deep = false, since = 0, made: readonly List[] | undefined, states: List | null = null, recall: (place: number) => Kept = () => null;
      const olds = old?.items;
      if (keeps && olds) recall = place => place < 0 ? null : olds[place];
      else if (keeps && old && previous) {
        recaller ??= recallerFor() as Recaller;
        recall = recaller(before.map(readerOf), previous.inputs, past.map(readerOf), previous.config, readerOf(old.states), new Map(old.stale));
      }

      const looks = draft.drawn as readonly unknown[] | undefined;
      draft.drawn = undefined;
      const blank = (): Draft => ({ inputs: undefined, last: null, state: null, drawn: undefined, point: undefined, fault: undefined, told: undefined, played: undefined, passing: undefined, files: undefined, due: undefined,
        rest: false, quiet: false, mould: undefined, clock, loose, ticking: draft.ticking, fresh: draft.fresh, again: draft.again, film: draft.film, signal: draft.signal, report: draft.report, waits: draft.waits, full: draft.full });
      const only = blank();

      function reuse(i: number, place: number) {
        if (!reusable || !old || place < 0 || rests && !old.rests?.[place] || old.passing.length && old.passing.includes(place) || earlier.size && earlier.get(place) === "" && !faults.size) return false;
        for (let k = 0; k < lists.length; k++) if (!matches(lists[k], i, before[k], place, sameValue)) return false;
        const until = waited.get(place);
        if (until && over(until, draft.film)) return false;
        if (until) untils.set(i, until);
        for (let k = 0; k < names.length; k++) columns[k][i] = at(past[k], place);
        if (kept) kept[i] = recall(place);
        if (looks) see(i, looks[place]);
        if (rests) rests[i] = true;
        const fault = earlier.get(place);
        if (fault !== undefined) faults.set(i, fault);
        if (spoken.has(place)) told.set(i, spoken.get(place));
        return true;
      }
      function begin(i: number, place: number) {
        const values: Record<string, unknown> = { ...base };
        for (let k = 0; k < ports.length; k++) values[ports[k]] = at(lists[k], i);
        const one = keeps || def.background ? blank() : only;
        spot(depth, (ids ? ids[i] : i) as string | number);
        one.inputs = values;
        one.last = recall(place);
        one.state = one.last?.state ?? null;
        one.drawn = looks?.[place];
        one.point = one.fault = one.told = one.played = one.passing = one.files = one.due = undefined;
        one.rest = false;
        return one;
      }
      function see(i: number, look: unknown) {
        if (look !== undefined) ((draft.drawn ??= []) as unknown[])[i] = look;
      }
      const named = (i: number, text?: string) => `Item ${i}: ${text}`;
      function linger(i: number, { passing: own }: Draft) {
        passing.push(i);
        if (!draft.passing?.late) draft.passing = own;
      }
      function blame(i: number, one: Draft, text: string) {
        faults.set(i, text);
        if (!one.passing) return;
        passing.push(i);
        draft.passing ??= { ...one.passing, error: named(i, one.passing.error) };
      }
      function note(i: number, one: Draft) {
        if (one.told !== undefined) told.set(i, one.told);
        const until = untilOf(one);
        if (until) untils.set(i, until);
        see(i, one.drawn);
      }
      function finish(i: number, one: Draft, value: Results) {
        note(i, one);
        for (let k = 0; k < names.length; k++) columns[k][i] = value[names[k]];
        if (kept) kept[i] = Object.freeze({ inputs: one.inputs ?? base, outputs: Object.freeze(value), config, state: one.state });
        if (rests) rests[i] = !!one.rest && one.fault === undefined;
        if (one.fault !== undefined) blame(i, one, one.fault);
        else if (one.passing) linger(i, one);
        if (one.point && i === chosen) draft.point = one.point;
        if (one.played) (draft.played ??= []).push(...one.played);
        if (one.driven) (draft.driven ??= []).push(...one.driven);
      }
      function fail(i: number, one: Draft, error: unknown) {
        note(i, one);
        const passes = troubleOf(error).passing, late = passes === "late", last = def.delay === undefined ? null : one.last, place = late ? placeOf(i) : -1;
        for (let k = 0; k < names.length; k++) columns[k][i] = last?.outputs[names[k]] ?? (place < 0 ? null : at(past[k], place));
        if (kept) kept[i] = passes === "gone" ? null : one.last ?? null;
        if (rests) rests[i] = false;
        const text = faults.size && !passes ? "" : excuse(one, error, clock);
        if (late) linger(i, one);
        else blame(i, one, text ?? "");
      }
      const placeOf = (i: number) => places ? places[i] : i < known ? i : -1;
      function sweep(from: number) {
        const packed = lists as readonly Packed[], kinds = names.map((name, k) => {
          const known = scalars[contract[name] as string], prior = past[k];
          return known ?? (from ? fitFor(k, columns[k][from - 1], deep) : old?.by === signature && isPacked(prior) && (!exact[k] || prior.rows) ? prior.layout : null);
        });
        if (kinds.includes(undefined) || from === since + 64) direct = false;
        if (!direct || !plain || kinds.includes(null) || ports.some((port, k) => step.unsure.has(port) && !fit[k] && fits[port]?.key !== packed[k].layout.key)) return from;
        direct = false;
        const outs = kinds.flatMap(kind => kind ? grow(kind, count) : []);
        if (outs.some(({ columns: own, layout, skip }, k) => !layout.fill(own, columns[k].slice(0, from), skip))) return from;
        const alike = reusable && packed.every(({ layout }, k) => layout === (before[k] as Packed | null)?.layout) ? before as readonly Packed[] : null;
        const easy = alike && !looks && !old?.passing.length && !earlier.size && !waited.size && !spoken.size && past.every((list, k) => isPacked(list) && list.layout === kinds[k]);
        const own = keeps ? new Array<unknown>(count) : [], were = olds ? (place: number) => olds[place]?.state : (place: number) => at(old?.states, place);
        for (let i = 0; kept && i < from; i++) own[i] = kept[i]?.state ?? null;
        function keep(i: number, value: unknown) {
          if (rests) rests[i] = !!only.rest || !!step.stands?.(value, only);
          if (!keeps) return;
          const { state } = only;
          own[i] = state;
          if (state !== null && only.mould === undefined) only.mould = layoutFor(state) ?? null;
        }
        function carry(i: number, place: number) {
          if (keeps) own[i] = were(place);
          if (rests) rests[i] = true;
        }
        function again(i: number, place: number): Results | undefined {
          if (!reuse(i, place)) return;
          if (kept) own[i] = kept[i]?.state;
          return Object.fromEntries(names.map((name, k) => [name, columns[k][i]]));
        }
        const fault = (i: number, error: unknown) => {
          fail(i, only, error);
          only.fault = only.passing = undefined;
          own[i] = null;
        };
        const tell = (i: number) => {
          told.set(i, only.told);
          only.told = undefined;
        };
        const given = Object.fromEntries(shared.map(name => [name, hand(step.wants[name], inputs[name])]));
        sweeper ??= sweeperFor() as Sweeper;
        const to = sweeper(def.execute, plain(clock, only), only, packed, given, outs, from, count, alike, placeOf, again, spot(depth, 0), depth, ids, fault, tell, recall, keep, chosen, easy ? past as readonly Packed[] : null, carry, old?.rests);
        if (!settle(def)) spoiled();
        if (only.point) draft.point = only.point;
        if (to === count) {
          made = outs.map(out => out.done());
          if (keeps && own.some(state => state !== null) && !(states = pack(own, true) ?? null)) hold(states = own, true);
          return to;
        }
        for (let k = 0; k < names.length; k++) for (let i = from; i < to; i++) columns[k][i] = outs[k].layout.read(outs[k].columns, i);
        for (let i = from; kept && i < to; i++) if (!faults.has(i)) kept[i] = {
          inputs: { ...base, ...Object.fromEntries(ports.map((port, k) => [port, at(lists[k], i)])) },
          outputs: Object.fromEntries(names.map((name, k) => [name, columns[k][i]])), config, state: own[i],
        };
        direct = !deep;
        deep = true;
        since = to + 1;
        return to;
      }
      function collect() {
        for (const [i, text] of faults) {
          draft.fault = named(i, text);
          break;
        }
        const stale = made && kept ? [...faults.keys()].map(i => [i, kept[i]] as const) : null;
        draft.state = { by: signature, ids, count, items: stale ? null : kept, states, stale, rests, passing, told: [...told], untils: [...untils], faults: [...faults] } satisfies Held;
        draft.rest = !rests?.includes(false);
        draft.told = told.get(chosen);
        for (const until of untils.values()) follow(draft, until);
        const value: Record<string, unknown> = {};
        let same = past.length > 0;
        for (let k = 0; k < names.length; k++) {
          const prior = past[k], list = adopt(made ? made[k] : gather(columns[k]), prior), equal = sameValue(list, prior);
          value[names[k]] = equal ? prior : list;
          same &&= equal;
        }
        return same && previous ? previous.outputs : value;
      }

      const urge = () => { if (draft.passing?.come?.() === false) throw draft.passing.trouble; };
      if (def.background) return (async () => {
        for (let i = 0; i < count && !draft.signal?.aborted; i++) {
          const place = placeOf(i);
          if (reuse(i, place)) continue;
          const one = begin(i, place);
          try {
            urge();
            finish(i, one, await run(one.inputs ?? base, clock, one.last ?? null, one));
          } catch (error) { fail(i, one, error); }
        }
        return collect();
      })();
      for (let i = 0; i < count; i++) {
        if (direct && (i = sweep(i)) === count) break;
        const place = placeOf(i);
        if (reusable && reuse(i, place)) continue;
        const one = begin(i, place);
        try {
          urge();
          finish(i, one, run(one.inputs ?? base, clock, one.last ?? null, one) as Results);
        } catch (error) { fail(i, one, error); }
      }
      return collect();
    };
  }

  function later({ def: { delay = "", remembers }, outputs, config }: Pick<Step, "def" | "outputs" | "config">, run: Run): Run {
    return (inputs, moment, previous, draft) => {
      const old = previous?.state as Queued | null | undefined, empty = emptyOutputs(outputs), last = previous?.outputs ?? empty, clock = moment as Clock;
      const now = clock.tick / clock.simulationHz, token = old?.token ?? {};
      let serial = old?.serial ?? 0, ticks = 0, pending: Results | undefined;
      if (inputs[delay] === null) {
        draft.state = { token, serial, arrived: serial, ticks, own: old?.own ?? null } satisfies Queued;
        return empty;
      }
      try {
        ticks = ticksFor(inputs[delay] as number, clock.simulationHz);
        draft.state = old?.own?.state ?? null;
        pending = run(inputs, clock, old?.own ?? null, draft) as Results;
      } catch (error) {
        draft.fault = excuse(draft, error, clock, ticks);
        draft.state = old ?? null;
        return last;
      }
      const own = remembers ? Object.freeze({ inputs, outputs: Object.freeze(pending), config, state: draft.state }) : null;
      let window = old?.window && old.window.until >= now ? old.window : undefined;
      const fresh = ticks && !sameValue(pending, old?.pending ?? empty);
      if (fresh && draft.full) {
        draft.fault = excuse(draft, crowded, clock);
        pending = old?.pending;
      } else if (fresh) {
        const due = clock.tick + ticks, lanes = draft.waits?.get(due) ?? new Map<object, Lane>();
        draft.waits?.set(due, lanes);
        lanes.set(token, { serial: ++serial, value: pending });
        window = { start: window?.start ?? now, until: due / clock.simulationHz };
      }
      draft.state = { token, serial, arrived: ticks ? old?.arrived ?? 0 : serial, ticks, pending, window, own } satisfies Queued;
      return ticks || !pending ? last : pending;
    };
  }

  function spread(step: Step, run: Run): Run {
    const parts = [...step.parts], sure = (name: string) => !step.unsure.has(name), simple = parts.every(sure), fits: Loose = {};
    function part(name: string, value: unknown) {
      if (sure(name) || value === null || typeof value !== "object") return fitted(step, name, value);
      const copy = fits[name]?.copy(value);
      if (copy) return copy;
      const fit = fitted(step, name, value), layout = valued(step.wants[name]) ? undefined : layoutFor(value);
      if (layout?.copy(fit)) fits[name] = layout;
      return fit;
    }
    const leaf: Run = (given, clock, previous, draft) => {
      const inputs: Record<string, unknown> = given;
      for (let i = 0; i < parts.length; i++) {
        const name = parts[i], value = inputs[name];
        if (!simple || typeof value === "object") inputs[name] = part(name, value);
      }
      return run(draft.inputs = Object.freeze(inputs), clock, previous, draft);
    };
    return step.spread.reduceRight<Run>((run, ports, depth) => level(step, ports, depth, run, fits), leaf);
  }

  function land(node: Kept, lanes: Lanes): Kept {
    const state = node?.state as Held | Queued | null | undefined;
    if (!node || !state) return node;
    if (state.token) {
      const lane = lanes.get(state.token);
      return lane && lane.serial > state.arrived
        ? { ...node, outputs: lane.value, state: { ...state, arrived: lane.serial } } : node;
    }
    const items = (state.items ?? []).map(item => land(item, lanes));
    const collect = (name: string) => [name, gather(items.map(item => item?.outputs[name] ?? null))];
    const outputs = state.by === null ? node.outputs : Object.freeze(Object.fromEntries(Object.keys(node.outputs).map(collect)));
    return Object.freeze({ ...node, outputs, state: { ...state, items } });
  }

  function arrive(sample: Sample, lanes: Lanes): Sample {
    const previous = land(sample.previous ?? null, lanes);
    return { ...sample, previous, value: previous && sample.value === sample.previous?.outputs ? previous.outputs : sample.value };
  }

  const weigh = (lanes: Lanes) => lanes.values().reduce((bytes, { value }) => bytes + sizeOf(value), 0);

  function receive(step: Step, value: Results): Results {
    const restore = (list: unknown, depth: number): unknown =>
      list === null || !depth || isPacked(list) ? freezeTree(list) : gather((list as readonly unknown[]).map(item => restore(item, depth - 1)));
    return Object.freeze(Object.fromEntries(Object.keys(step.outputs).map(name =>
      [name, restore(value[name], step.spread.length)])));
  }

  const lengthOf = (ports: readonly string[], inputs: Results, state?: Held | null) => ports.map(port => (inputs[port] as List | null | undefined)?.length).find(n => n !== undefined) ??
    (state && state.by !== null ? state.count : 0);

  const pickEach = (ports: readonly string[], values: Results, i: number): Record<string, unknown> =>
    ({ ...values, ...Object.fromEntries(ports.map(port => [port, at(values[port], i)])) });

  function runs(step: Step, inputs: Results, count: (ports: readonly string[], values: Results, state?: Held | null) => number, node?: Kept) {
    return step.spread.reduce<readonly Place[]>((runs, ports) => runs.flatMap(({ values, path, node }) => {
      const state = node?.state as Held | null | undefined;
      return Array.from({ length: count(ports, values, state) }, (_, i) => ({ values: pickEach(ports, values, i), path: [...path, i], node: state?.items?.[i] }));
    }), [{ values: inputs, path: [], node }]);
  }

  function everything(step: Step, inputs: Results, value: Results | null, item: readonly Turn[], node: Kept | undefined, wants: Wants): Everything | undefined {
    const names = (side: "inputs" | "outputs") => Object.keys(step[side === "inputs" ? "wants" : side]).filter(name => wants.has(`${side}.${name} all`)), [taken, given] = [names("inputs"), names("outputs")];
    if (!taken.length && !given.length) return;
    const all = { at: item[0][0], inputs: {} as Record<string, List>, outputs: {} as Record<string, List> }, [ports, inner] = step.spread;
    const each = inner
      ? runs(step, inputs, lengthOf, node).map(({ values, path }) => ({ values, path })) : null;
    if (each) all.at = Math.max(0, each.findIndex(({ path }) => path.every((i, depth) => i === item[depth][0])));
    const mild = (name: string, list: List) => step.unsure.has(name) && step.parts.has(name)
      ? gather(Array.from({ length: list.length }, (_, i) => mend(step, name, at(list, i)))) : list;
    for (const name of taken) all.inputs[name] = each ? mild(name, gather(each.map(({ values }) => values[name])))
        : ports.includes(name) && inputs[name] ? mild(name, inputs[name] as List)
        : gather(new Array(item[0][1]).fill(inputs[name]));
    for (const name of given) all.outputs[name] = !value ? [] : step.def.connect ? [value[name]]
        : each ? gather(each.map(({ path }) => path.reduce<unknown>(at, value[name]))) : value[name] as List | null ?? [];
    return all;
  }

  function shown(step: Step, inputs: Results, value: Results | null, node?: Kept, wants?: Wants) {
    const item: Turn[] = [], whole = [inputs, value] as const, root = node;
    let values: Record<string, unknown> = inputs;
    step.spread.forEach((ports, depth) => {
      const state = node?.state as Held | null | undefined, count = lengthOf(ports, values, state), i = Math.min(picks[depth] ?? 0, count - 1);
      const pick = (list: unknown) => at(list, i);
      item.push([Math.max(0, i), count]);
      values = pickEach(ports, values, i);
      if (value && !step.def.connect)
        value = Object.fromEntries(Object.entries(value).map(([name, list]) => [name, pick(list)]));
      node = state?.items?.[i];
    });
    for (const name of step.parts) values[name] = mend(step, name, values[name]);
    const all = wants && everything(step, ...whole, item, root, wants);
    return { inputs: Object.freeze(values), value, item, all, delayWindow: (node?.state as Held | Queued | null | undefined)?.window };
  }

  function toldBy(step: Step, whole: unknown) {
    let told: unknown = null, state = whole as Held | null | undefined;
    for (let depth = 0; depth < step.spread.length && state; depth++) {
      const i = Math.min(picks[depth] ?? 0, state.count - 1);
      told = state.told.find(([place]) => place === i)?.[1] ?? null;
      state = state.items?.[i]?.state as Held | null | undefined;
    }
    return told;
  }

  const rows = (step: Step, inputs: Results) => runs(step, inputs, (ports, values) => countOf(step, ports, values) ?? 0)
    .map(({ values }) => {
      const row: Record<string, unknown> = { ...values };
      for (const name of step.unsure) if (step.parts.has(name)) row[name] = fitted(step, name, row[name]);
      return Object.freeze(row);
    });

  return {
    spread, later, carried, arrive, weigh, receive, shown, rows, mend, untilOf, toldBy,
    get picks() { return picks; },
    pick(next: readonly number[] = []) { if (!sameValue(next, picks)) picks = next; },
  };
};
