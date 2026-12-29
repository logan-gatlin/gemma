import { mustMatch } from "../libraries/core/internal.ts";
import type { Table } from "../libraries/core/index.ts";
import type { Clock, Clocks, Draft, Effects, Everything, List, Lists, Memory, Outside, Packed, Pictures, Probe, Reading, Results, Run, Step, Telling, Until, Values, Wants, Weaver } from "./types.ts";

type Ids = Float64Array | readonly unknown[];
type Kept = Memory | null;
type Saved = Pick<Memory, "inputs" | "outputs"> | null;
interface Range {
  readonly first: number; readonly count: number; readonly inputs: Results;
  readonly path: readonly number[]; states?: List | null; stale?: Table<Saved> | null;
  work?: Group; readonly saved?: Results;
}
interface Held {
  readonly saved?: Results;
  readonly sizes?: Uint8Array;
  readonly used?: Table<"read" | "partial">;
  readonly first: number; readonly flat?: readonly Range[]; readonly inputs: Results;
  readonly by: string | null; readonly ids: Ids | null; readonly count: number; readonly states: List | null; readonly error?: string;
  glimpse?(at: number): Glimpse;
}
interface Items extends Held {
  readonly tail?: Kept;
  readonly row: NonNullable<Reading["row"]>; readonly stale: Table<Saved> | null; readonly invalid?: Uint8Array;
  readonly passing: readonly number[]; readonly untils: readonly (readonly [number, Until])[]; readonly faults: readonly (readonly [number, string])[];
}
interface Group {
  readonly first: number; readonly count: number; readonly inputs: Results; readonly ids: Ids | null; readonly places: Int32Array | null;
  readonly previous: Kept; readonly draft: Draft; readonly trail: readonly (string | number)[]; readonly children?: Group[];
  errors?: Map<number, unknown>; outputs?: Results; resume?(): Results;
}
interface Few { readonly inputs: Results; readonly at: number; readonly chosen: number; readonly rows: readonly Results[]; readonly lists: Results }
interface Glimpse { readonly at: number; readonly inputs: Results; readonly value: Results }
interface Layout {
  readonly first: number; readonly count: number; readonly ids: Ids | null; readonly children?: readonly Layout[];
}
interface Position { readonly place: number; readonly inputs: Results; readonly invalid?: boolean }
interface Round {
  readonly flat: Range[]; readonly branches: Group[]; readonly proved?: Proofs; readonly proofsOf: (ReadonlySet<object> | undefined)[];
}
type Turn = readonly [at: number, count: number];
type Proofs = readonly (ReadonlySet<object> | undefined)[];
interface Surroundings extends Pick<Lists, "freezeTree">, Pick<Telling, "troubleOf">, Pick<Values, "sameValue" | "emptyOutputs" | "admit" | "Handed" | "bundler"> {
  readonly probe: Probe;
  readonly proofs: { holder(): { proofs?: Set<object> } | undefined; give(own: ReadonlySet<object>): void; of(held?: object | null): Proofs | undefined; keep(held: object, rows: Proofs): void };
  readonly lists: Lists; readonly weaver: Weaver; outside(): Outside; readonly clocks: Clocks; readonly pictures: Pick<Pictures, "hold" | "enlist">;
  excuse(draft: Effects, error: unknown, clock: Clock | null): string | undefined;
  now(): Clock | null; arrange(draft: Draft, positions: readonly Position[], changed?: () => boolean): Promise<void>;
}

export default (api: Surroundings) => {
  "use strict";
  const { lists: { isPacked, pack, gather, adopt, at, sole, matches, open, plain, nulls, thin }, sameValue, emptyOutputs, freezeTree, troubleOf, excuse, admit, Handed, pictures, proofs, outside, clocks, weaver, now, bundler } = api, nothing: Results = Object.freeze({});
  const FEW = 8192;
  let picks: readonly number[] = [];

  function selected(one?: Draft) {
    while (one?.outer) {
      if (one.at !== one.outer.chosen) return;
      one = one.outer;
    }
    return one;
  }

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
      const given = inputs[port] as List | null | undefined, list = isPacked(given) ? given.rows ?? given : given;
      const ids: Ids | null = isPacked(list) ? list.column("id") : list?.length && idOf(list[0]) !== undefined ? list.map(idOf) : null;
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

  const halvesOf = (step: Step, ports: readonly string[]) => [ports.filter(port => !step.late.has(port)), ports.filter(port => step.late.has(port))] as const;

  function meet(step: Step, [now, late]: ReturnType<typeof halvesOf>, given: Results, old: Held | null) {
    const past = late.filter(port => given[port] !== null), lengths = past.map(port => (given[port] as List).length);
    const own = countOf(step, now, given), count = own ?? (past.length ? Math.max(...lengths) : undefined), ids = idsOf(now, given, old?.ids);
    const places = placesOf(ids, old);
    if (!past.length) return { inputs: given, count, ids, places };
    const inputs: Record<string, unknown> = { ...given };
    if (places || lengths.some(length => length !== count)) for (const port of past) {
      const list = given[port] as List, item = (place: number) => place >= 0 && place < list.length ? at(list, place) : null;
      inputs[port] = gather(Array.from({ length: count ?? 0 }, (_, i) => item(places ? places[i] : i)));
    }
    const found = ids ?? idsOf(past, inputs, old?.ids);
    return { inputs, count, ids: found, places: ids ? places : placesOf(found, old) };
  }

  const untilOf = ({ files, paths }: Effects = {}): Until | undefined => files ? { files: [...files], paths: paths && [...paths] } : undefined;
  const over = ({ files }: Until) => !files.every(([path, stamp]) => outside().fits(path, stamp));

  const effectsOf = (draft: Draft): Effects => draft.effects ??= {};
  function see(draft: Draft, i: number, look: unknown) {
    if (look !== undefined) ((effectsOf(draft).drawn ??= []) as unknown[])[i] = look;
  }
  function follow(draft: Draft, { files, paths }: Until) {
    const effects = effectsOf(draft);
    if (paths) for (const name of paths) (effects.paths ??= new Set()).add(name);
    for (const [path, stamp] of files) {
      const known = effects.files ??= new Map();
      if (!known.has(path)) known.set(path, stamp);
    }
  }

  type PickRow = (i: number) => Results;
  interface Rows {
    readonly inputs: PickRow; readonly outputs: PickRow; readonly stale: Items["stale"];
    readonly states: Items["states"]; readonly flat?: Packed; readonly shared: boolean;
  }
  class Last implements Memory {
    declare private readonly rows: Rows;
    declare private readonly place: number;
    declare private before?: Results;
    declare private made?: Results;
    declare private kept?: unknown;
    constructor(rows: Rows, place: number) {
      this.rows = rows;
      this.place = place;
    }
    get inputs() { return this.before ??= this.rows.stale?.[this.place]?.inputs ?? this.rows.inputs(this.place); }
    get outputs() { return this.made ??= this.rows.stale?.[this.place]?.outputs ?? this.rows.outputs(this.place); }
    get state() {
      const { states, flat, shared } = this.rows;
      if (!states) return null;
      if (shared && Array.isArray(states)) return states[this.place];
      return this.kept ??= flat ? flat.layout.read(flat.columns, this.place) : at(states, this.place);
    }
    set state(value: unknown) {
      const { states, shared } = this.rows;
      if (shared && Array.isArray(states)) states[this.place] = value;
      else this.kept = value;
    }
  }

  function reader(list: unknown) {
    if (!isPacked(list)) return (i: number) => (list as readonly unknown[] | null)?.[i] ?? null;
    if (!list.far && !list.holed && list.layout.bare && list.layout.widths[0] === 0 && !list.layout.loose) {
      const column = list.columns[0];
      return (i: number) => column[i] ?? null;
    }
    return (i: number) => list.at(i);
  }

  function picker(ports: readonly string[], shared: readonly string[]) {
    const names = [...ports, ...shared].map(name => JSON.stringify(name));
    const bind = ports.map((_, i) => `const c${i} = read(source[${names[i]}]);`).join(" ");
    const fields = names.map((key, i) => `${key === '"__proto__"' ? `[${key}]` : key}: ${i < ports.length ? `c${i}(i)` : `source[${key}]`}`);
    const make = weaver.weave<(read: typeof reader) => (source: Results) => PickRow>(["read"], `return source => { ${bind} return i => ({${fields}}) }`);
    return make?.(reader) ?? (source => i => pickEach(ports, source, i));
  }

  const placeIn = (known: number, places: Int32Array | null, i: number) => places ? places[i] : i < known ? i : -1;
  const named = (i: number, text?: string) => `Item ${i}: ${text}`;
  function lost(location: Group["trail"], draft: Draft, text?: string) {
    for (let part = draft; text !== undefined && part.outer; part = part.outer) text = named(part.at!, text);
    outside().lost(location, text);
  }
  const idAt = (ids: Ids | null, i: number) => (ids ? ids[i] : i) as string | number;
  let layout: Layout | undefined;
  function failed(one: Draft, message: string | undefined) {
    if (!one.required || message === undefined) return;
    while (one.outer) {
      message = named(one.at!, message);
      one = one.outer;
    }
    one.fault ??= message;
  }

  function fault(one: Draft, error: unknown, location: Group["trail"], moment: Clock | null) {
    const text = excuse(effectsOf(one), error, moment);
    let draft = one;
    while (draft.outer) draft = draft.outer;
    draft.place ??= troubleOf(error).place;
    lost(location, one, text);
    failed(one, text);
    return text;
  }
  const reported = (faults: Map<number, string>) => Array.from(faults, ([i, text]) => named(i, text)).join("\n");

  function check(draft: Draft) {
    if (!draft.required) return;
    while (draft.outer) draft = draft.outer;
    const fault = draft.fault ?? draft.cleanup?.splice(0).join("\n");
    if (fault) throw fault;
  }

  function single(draft: Draft, inputs: Results) {
    const place = layout ? -1 : 0;
    layout = undefined;
    return api.arrange(draft, [{ place, inputs }]);
  }
  function child(outer: Draft, runner: Step["runner"], at: number, columns?: Table<unknown[]>): Draft {
    return { at, columns, inputs: undefined, state: null, effects: undefined,
      runner, scope: outer.scope, whole: outer.whole, outer, notes: outer.notes, ticking: outer.ticking, fresh: outer.fresh, play: outer.play, again: outer.again, film: outer.film, required: outer.required, signal: outer.signal, waitLate: outer.waitLate, draining: outer.draining, using: outer.using, report: outer.report };
  }

  function packedState(inputs: Results, count: number): Items {
    return {
      first: 0, inputs, by: null, ids: null, count, row: { read: Object.create(null), count, index: 0 },
      states: null, stale: null, passing: [], untils: [], faults: [],
    };
  }

  class Formula {
    readonly [name: string]: unknown;
    $read = 0;
    $some = 0;
    $every = -1;
    $answered = false;
    $row: Results = nothing;
    $saw(answer: Results | null) {
      this.$some |= this.$read;
      this.$every &= this.$read;
      this.$read = 0;
      this.$answered ||= answer !== null;
    }
  }
  const views = new Map<string, typeof Formula>();
  function formula(keys: readonly string[]) {
    const shape = JSON.stringify(keys), known = views.get(shape);
    if (known) return known;
    const getters = keys.map((name, i) => {
      const key = JSON.stringify(name);
      return `get [${key}]() { this.$read |= ${1 << i}; return this.$row[${key}]; }`;
    });
    const make = weaver.weave<(base: typeof Formula) => typeof Formula>(["Base"], `return class extends Base { ${getters.join(" ")} }`);
    const Row = make?.(Formula) ?? class extends Formula {};
    if (!make) keys.forEach((name, i) => Object.defineProperty(Row.prototype, name, { get(this: Formula) {
      this.$read |= 1 << i;
      return this.$row[name];
    } }));
    views.set(shape, Row);
    return Row;
  }

  type Loop = (
    given: Formula, count: number, into: readonly Results[], readers: readonly ((i: number) => unknown)[],
    outputs: readonly { put(i: number, value: unknown): boolean }[], last: Results, fail: (i: number, error: unknown) => null,
  ) => boolean;
  function loop({ execute, receiver }: Step["def"], ports: readonly string[], names: readonly string[]) {
    const take = ports.map((_, j) => `const r${j} = readers[${j}], t${j} = into[${j}];`);
    const put = names.map((_, j) => `const w${j} = outputs[${j}].put;`);
    const read = ports.map((port, j) => `t${j}[${JSON.stringify(port)}] = r${j}(i);`);
    const write = names.map((name, j) => `if (!w${j}(i, answer === null ? null : answer[${JSON.stringify(name)}])) return false;`);
    const make = weaver.weave<(run: typeof execute, receiver: object, empty: Results) => Loop>(["run", "receiver", "empty"], `
      return (given, count, into, readers, outputs, last, fail) => {
        ${take.join(" ")} ${put.join(" ")}
        for (let i = 0; i < count; i++) {
          ${read.join(" ")}
          let answer;
          try { answer = run.call(receiver, given, last); } catch (error) { answer = fail(i, error); }
          last = empty;
          given.$saw(answer);
          ${write.join(" ")}
        }
        return true;
      }`);
    return make?.(execute, receiver, nothing);
  }

  function spread(step: Step, run: Run): Run {
    const { def, outputs: contract, structure, media, runner, spread } = step, names = Object.keys(contract);
    const levels = spread.map(ports => {
      const shared = Object.keys(step.fixed).filter(name => !ports.includes(name));
      return { ports, halves: halvesOf(step, ports), shared, take: picker(ports, shared) };
    });
    const depth = levels.length - 1, { ports, shared, take } = levels[depth], recall = picker(names, []);
    const parts = [...step.parts], unsure = parts.filter(name => step.unsure.has(name));
    const remembered = () => (media.remembers || media.stores) && !step.ring;
    function resolve(given: Results, previous: Kept, draft: Draft, path: readonly number[], trail: Group["trail"], round: Round, size = 0): Group {
      const old = previous?.state as Held | null | undefined ?? null, known = old?.count ?? size;
      const level = path.length, here = levels[level];
      if (level && unsure.length) given = { ...given, ...Object.fromEntries(here.ports.map(name => [name, admitList(step, name, given[name])])) };
      const met = meet(step, here.halves, given, old);
      const count = met.count ?? (remembered() ? known : 0);
      const ids = met.count === undefined ? old?.ids ?? null : met.ids, places = met.places;
      const last = round.flat.at(-1), first = last ? last.first + last.count : 0;
      const picked = picks[level] ?? 0, chosen = draft.chosen = Math.min(picked, count - 1);
      if (old && (chosen !== Math.min(picked, known - 1) || places && places[chosen] !== chosen)) {
        const root = selected(draft);
        if (root) root.curve = undefined;
      }
      const inputs = level < depth || unsure.length ? { ...met.inputs } : met.inputs;
      draft.inputs = inputs;
      draft.first = first;
      const group: Group = { first, count, ids, places, inputs, previous, draft, trail };
      if (!count && met.count === undefined) {
        draft.state = old && { ...old, by: null };
        draft.idle = true;
        group.outputs = emptyOutputs(contract);
        return group;
      }
      if (level === depth) {
        for (const name of unsure) {
          const values = new Array<unknown>(count), each = ports.includes(name);
          for (let i = 0; i < count; i++) {
            try { values[i] = admit(step, name, each ? at(inputs[name], i) : inputs[name]); }
            catch (error) {
              if (troubleOf(error).passing === "late") throw error;
              if (draft.required) failed(draft, named(i, excuse(effectsOf(draft), error, now())));
              (group.errors ??= new Map()).set(i, error);
              values[i] = null;
            }
          }
          (inputs as Record<string, unknown>)[name] = each ? gather(values) : values[0];
        }
        round.flat.push({ first, count, inputs, path, work: group });
        return group;
      }
      const children: Group[] = [], parent = { ...group, children }, pick = here.take(inputs), past = previous && recall(previous.outputs);
      round.branches.push(parent);
      const looks = draft.effects?.drawn as readonly unknown[] | undefined;
      if (draft.effects) draft.effects.drawn = undefined;
      for (let i = 0; i < count; i++) {
        const place = placeIn(known, places, i), state = place >= 0 ? at(old?.states, place) as Held | null : null;
        const before = state && past ? { inputs: state.inputs, outputs: state.saved ?? past(place), state: old?.by === null ? { ...state, by: null } : state } : null;
        const one = child(draft, runner, i), location = [...trail, idAt(ids, i)], row = pick(i);
        if (looks) one.effects = { drawn: looks[place] };
        try {
          children.push(resolve(row, before, one, [...path, i], location, round, old?.sizes?.[place]));
        } catch (error) {
          const { passing } = troubleOf(error);
          if (passing === "late") throw error;
          const size = old?.sizes?.[place], prior = state ?? (size ? packedState(pickEach(here.ports, old!.inputs, place), size) : null);
          one.state = prior && passing !== "gone" ? { ...prior, saved: before?.outputs ?? past?.(place), by: null } : null;
          one.fault = (passing ? excuse(effectsOf(one), error, now()) : fault(one, error, location, now())) ?? "";
          children.push({ inputs: row, count: 0, first, ids: null, places: null, previous: null, draft: one, trail: location, outputs: emptyOutputs(contract) });
        }
      }
      for (const name of levels[level + 1].ports) if (here.ports.includes(name) && children.some((child, i) => child.inputs[name] !== at(inputs[name], i))) {
        (inputs as Record<string, unknown>)[name] = gather(children.map(child => child.inputs[name]));
      }
      return parent;
    }

    function join({ draft, count, inputs, ids, children = [], trail, first, previous }: Group, flat: readonly Range[]): Results {
      const states = children.map(({ draft: one }, i) => {
        if (one.fault !== undefined) draft.fault = [draft.fault, named(i, one.fault)].filter(Boolean).join("\n");
        if (one.error !== undefined) draft.error ??= named(i, one.error);
        if (one.timed) draft.timed = Math.max(draft.timed ?? 0, one.timed);
        if (one.effects) {
          const { passing, drawn } = one.effects;
          if (passing) effectsOf(draft).passing ??= { ...passing, error: named(i, passing.error) };
          see(draft, i, drawn);
          const until = untilOf(one.effects);
          if (until) follow(draft, until);
        }
        return one.state ?? null;
      });
      draft.state = { first, inputs, by: structure, ids, count, states, error: draft.error, flat: trail.length ? undefined : flat } satisfies Held;
      outside().stays(trail, count, ids);
      return Object.fromEntries(names.map(name => [name, adopt(gather(children.map(child => child.outputs?.[name] ?? null)), previous?.outputs[name])]));
    }

    function execute(group: Group, wholes: NonNullable<Draft["whole"]>, { proved, proofsOf }: Round): Results | Promise<Results> {
      const { first, inputs, count, ids, places, previous, draft, trail, errors } = group;
      const old = previous?.state as Items | null, known = old?.count ?? 0;
      const path = [...trail, 0];
      draft.whole = wholes;
      const lists = ports.map(port => inputs[port]), before = ports.map(port => previous?.inputs[port]);
      let tail = draft.ordered ? old?.tail ?? null : undefined;
      const reusable = !draft.ordered && !def.saves && !draft.fresh && old?.by === structure;
      const changed = shared.filter(name => !sameValue(inputs[name], previous?.inputs[name])).map(name => step.asked[name]);
      const into = Object.fromEntries(names.map(name => [name, new Array<unknown>(count)])), columns = Object.values(into), past = names.map(name => previous?.outputs[name]);
      const moment = now(), { reads } = media, read: Record<string, Uint8Array> = Object.create(null), row: Items["row"] = { read, count, index: 0 };
      const faults = new Map<number, string>(), passing: number[] = [], earlier = new Map(old?.faults);
      const untils = new Map<number, Until>(), waited = new Map(old?.untils);
      let invalid: Uint8Array | undefined;
      let states: unknown[] | null = null, stale: Record<number, Saved> | null = null;
      const placeOf = (i: number) => placeIn(known, places, i);
      const looks = draft.effects?.drawn as readonly unknown[] | undefined;
      if (draft.effects) draft.effects.drawn = undefined;
      const blank = () => child(draft, runner, 0, into);
      let holder = proofs.holder();
      const only = blank(), saved = old?.states, wholeRead = old?.row.read[""];
      const seen = ports.map(name => old?.row.read[step.asked[name]]);
      const pick = take(inputs), rows = previous && old && {
        inputs: take(previous.inputs), outputs: recall(previous.outputs), stale: old.stale, states: old.states, shared: !def.background,
        flat: isPacked(saved) && saved.layout.widths.every(w => w <= 0) ? saved : undefined,
      };

      function memoryAt(place: number): Kept {
        return rows && place >= 0 && rows.stale?.[place] !== null ? new Last(rows, place) : null;
      }
      function retain(i: number, place: number) {
        const held = memoryAt(place);
        (stale ??= {})[i] = held && { inputs: held.inputs, outputs: held.outputs };
        keep(i, held?.state);
      }
      function keep(i: number, state: unknown) {
        if (state == null) return;
        (states ??= new Array<unknown>(count).fill(null))[i] = state;
        const error = (state as Results).error;
        if (typeof error === "string") draft.error ??= named(i, error);
      }
      function restore(i: number, place: number) {
        for (let k = 0; k < names.length; k++) columns[k][i] = place < 0 ? null : at(past[k], place);
        const fault = earlier.get(place);
        if (fault !== undefined) faults.set(i, fault);
      }
      function reuse(i: number, place: number) {
        row.index = i;
        if (!reusable || !old || place < 0 || errors?.has(i) || old.invalid?.[place] || old.row.timed?.[place] || old.passing.length && old.passing.includes(place)) return false;
        const all = wholeRead?.[place];
        if (all && (first + i !== old.first + place || wholes.changed())) return false;
        const until = waited.size ? waited.get(place) : undefined;
        if (until && over(until)) return false;
        for (const name of changed) if (old.row.read[name]?.[place]) return false;
        let differs = changed.length > 0;
        for (let k = 0; k < ports.length; k++) if (!matches(lists[k], i, before[k], place, sameValue)) {
          if (seen[k]?.[place]) return false;
          differs = true;
        }
        if (until) untils.set(i, until);
        if (all) reads.all();
        else for (const name in old.row.read) if (old.row.read[name][place]) reads.note(name, old.row.read[name][place] === 2);
        restore(i, place);
        if (differs || old.stale?.[place] !== undefined) retain(i, place);
        else keep(i, stateIn(old, place));
        if (looks) see(draft, i, looks[place]);
        const own = proved?.[old.first + place];
        if (own) proofsOf[first + i] = own;
        return true;
      }
      function begin(i: number, place: number) {
        const one = def.background ? blank() : only;
        path[depth] = idAt(ids, i);
        one.trail = def.background ? path.slice() : path;
        one.inputs = pick(i);
        one.effects = looks ? { drawn: looks[place] } : undefined;
        one.at = i;
        one.audio = undefined;
        one.timed = undefined;
        clocks.asked[0] = 0;
        return one;
      }
      function note(i: number, { effects, timed: asked }: Draft, fault?: string) {
        if (holder?.proofs) {
          proofsOf[first + i] = holder.proofs;
          holder.proofs = undefined;
        }
        const how = Math.max(clocks.asked[0], asked ?? 0);
        if (how) {
          clocks.asked[0] = 0;
          (row.timed ??= new Uint8Array(count))[i] = 1;
          draft.timed = Math.max(draft.timed ?? 0, how);
        }
        if (!effects) return;
        const until = untilOf(effects);
        if (until) untils.set(i, until);
        see(draft, i, effects.drawn);
        if (effects.passing) {
          passing.push(i);
          effectsOf(draft).passing ??= fault === undefined ? effects.passing : { ...effects.passing, error: named(i, effects.passing.error) };
        }
      }
      function finish(i: number, one: Draft) {
        note(i, one);
        if (one.skipped) {
          const place = placeOf(i);
          restore(i, place);
          retain(i, place);
        } else {
          keep(i, one.state);
          if (draft.ordered) tail = { inputs: one.inputs!, outputs: Object.fromEntries(names.map(name => [name, into[name][i]])), state: one.state ?? null };
        }
      }
      function fail(i: number, one: Draft, error: unknown) {
        const { passing: passes } = troubleOf(error), place = placeOf(i);
        if (passes === "late") {
          give(proofsOf);
          throw error;
        }
        const text = passes ? excuse(effectsOf(one), error, moment) : fault(one, error, [...trail, idAt(ids, i)], moment);
        if (text !== undefined) faults.set(i, text);
        note(i, one, text);
        for (const column of columns) column[i] = null;
        retain(i, passes === "gone" ? -1 : place);
      }
      function collect() {
        reads.row = undefined;
        if (faults.size) draft.fault = reported(faults);
        const kept = states && (pack(states) || states);
        if (kept && kept === states) {
          for (const state of kept) if (state) Object.freeze(state);
          pictures.hold(kept);
        }
        const held: Items = { first, inputs, tail, invalid, by: structure, ids, count, row, states: kept, stale, passing, untils: [...untils], faults: [...faults], error: draft.error };
        draft.state = held;
        for (const until of untils.values()) follow(draft, until);
        outside().stays(trail, count, ids);
        const value: Record<string, unknown> = Object.create(null);
        let same = past.length > 0;
        for (let k = 0; k < names.length; k++) {
          const prior = past[k], list = adopt(gather(columns[k]), prior), equal = sameValue(list, prior);
          value[names[k]] = equal ? prior : list;
          same &&= equal;
        }
        return same && previous ? previous.outputs : value;
      }
      function call(i: number, sent: Results, place: number, one: Draft) {
        for (let k = 0; k < unsure.length; k++) reads.note(step.asked[unsure[k]]);
        if (errors?.has(i)) {
          (invalid ??= new Uint8Array(count))[i] = 1;
          throw errors.get(i);
        }
        const previous = one.past = tail === undefined ? memoryAt(place) : tail;
        for (let k = 0; k < parts.length; k++) {
          const name = parts[k], value = sent[name];
          if (typeof value === "object" && value !== null) {
            if (previous && sameValue(value, previous.inputs[name])) (sent as Record<string, unknown>)[name] = previous.inputs[name];
            freezeTree(sent[name]);
          }
        }
        return run(sent, previous, one);
      }
      async function wait(i: number, sent: Results, place: number, one: Draft) {
        try {
          one.slot = first + i;
          await outside().within(one, one.trail!, () => call(i, sent, place, one));
          finish(i, one);
        } catch (error) { fail(i, one, error); }
        return i + 1;
      }
      function visit(from: number) {
        for (let i = from; i < count; i++) {
          check(draft);
          const place = placeOf(i);
          if (reuse(i, place)) continue;
          const one = begin(i, place), sent = one.inputs ?? inputs;
          if (def.background) return wait(i, sent, place, one);
          const before = draft.notes?.length;
          try {
            call(i, sent, place, one);
            finish(i, one);
          } catch (error) {
            if (troubleOf(error).passing === "late") {
              if (before !== undefined) draft.notes!.length = before;
              group.resume = () => {
                holder = proofs.holder();
                reads.row = row;
                visit(i);
                return collect();
              };
            }
            fail(i, one, error);
          }
        }
      }
      reads.row = row;
      if (def.background) return (async () => {
        let start = 0;
        while (start < count && !draft.signal?.aborted) {
          const pending = visit(start);
          if (!pending) break;
          start = await pending;
        }
        return collect();
      })();
      visit(0);
      return collect();
    }

    let few: Few | undefined;
    const sample = (values: Results, keys: readonly string[], from: readonly number[]) =>
      Object.fromEntries(keys.map(key => [key, values[key] && thin(values[key] as List, from)]));
    function fewOf(inputs: Results, count: number, chosen: number): Few {
      if (few?.chosen === chosen && ports.every(name => few?.inputs[name] === inputs[name])) return few;
      const gap = Math.ceil(count / FEW), at = Math.floor(chosen / gap);
      const from = Array.from({ length: Math.ceil(count / gap) }, (_, k) => k === at ? chosen : Math.min(count - 1, k * gap + (Math.imul(k, 2654435769) >>> 8) % gap));
      const lists = sample(inputs, ports, from);
      return few = { inputs, at, chosen, rows: from.map((_, k) => pickEach(ports, lists, k)), lists };
    }

    let view: typeof Formula | undefined, flatLoop: Loop | undefined;
    function mapped(inputs: Results, count: number, draft: Draft, sizes?: Uint8Array) {
      if (count < api.lists.SHARED) return;
      const from = levels[0].ports, readers = from.map(name => api.lists.readings(inputs[name]));
      if (!readers.every(read => read !== undefined)) return;
      if (depth && (names.length !== 1 || Object.keys(def.names).length)) return;
      const outputs = names.map(name => api.lists.writer(contract[name], count, !!depth));
      if (!outputs.every(out => out !== undefined)) return;
      const fixed = { ...inputs };
      for (const port of from) fixed[port] = null;
      const row = runner.hands.row(fixed);
      for (const [name, members] of Object.entries(def.names)) {
        if (members.some(key => step.parts.has(key))) row[name] = { ...row[name] as Results };
      }
      const into = from.map(port => step.asked[port] === port ? row : row[step.asked[port]] as Record<string, unknown>);
      const old = draft.state as Held | null;
      const keys = media.reads.names;
      if (keys.length > 32) return;
      if (!view) {
        view = formula(keys);
        if (!depth) flatLoop = loop(def, from, names);
      }
      const given = new view();
      const faults = new Map<number, string>();
      let ids: Ids | null | undefined;
      let last = runner.hands.last(null);
      function fail(i: number, error: unknown, k?: number) {
        if (troubleOf(error).passing) throw error;
        if (ids === undefined) ids = idsOf(from, inputs);
        const one = child(draft, runner, i), id = idAt(ids, i);
        const text = k === undefined ? fault(one, error, [id], now()) : fault(child(one, runner, k), error, [id, k], now());
        check(draft);
        if (text !== undefined) faults.set(i, k === undefined ? text : [faults.get(i), named(k, text)].filter(Boolean).join("\n"));
        return null;
      }
      function calculate(values: Results, i: number, k?: number) {
        given.$row = values;
        let answer: Results | null;
        try { answer = def.execute.call(def.receiver, given, last) as Results | null; }
        catch (error) { answer = fail(i, error, k); }
        last = nothing;
        given.$saw(answer);
        return answer;
      }
      function across(i: number, sizes: Uint8Array) {
        let length = countOf(step, ports, row);
        if (length === undefined && remembered()) length = old?.sizes?.[i] || (at(old?.states, i) as Held | null)?.count || undefined;
        if (length === undefined) return null;
        if (length > api.lists.WIDE) return;
        sizes[i] = length;
        const pick = take(row), list = new Array<unknown>(length);
        for (let k = 0; k < length; k++) {
          const answer = calculate(pick(k), i, k);
          const value = answer === null ? null : answer[names[0]];
          list[k] = value === 0 ? 0 : value;
        }
        return list;
      }
      try {
        if (flatLoop) {
          given.$row = row;
          if (!flatLoop(given, count, into, readers, outputs, last, fail)) return;
        } else for (let i = 0; i < count; i++) {
          for (let j = 0; j < readers.length; j++) into[j][from[j]] = readers[j](i);
          if (sizes) {
            if (!outputs[0].put(i, across(i, sizes))) return;
            continue;
          }
          const answer = calculate(row, i);
          for (let j = 0; j < outputs.length; j++) {
            if (!outputs[j].put(i, answer === null ? null : answer[names[j]])) return;
          }
        }
      } catch (error) {
        if (draft.fault !== undefined || troubleOf(error).passing === "late") throw error;
        return;
      }
      if (faults.size) draft.fault = reported(faults);
      if (given.$answered && draft.scope !== undefined) draft.offered = new Set(names);
      const used: Record<string, "read" | "partial"> = Object.create(null);
      keys.forEach((name, i) => {
        if (!(given.$some & 1 << i)) return;
        media.reads.note(name);
        used[name] = given.$every & 1 << i ? "read" : "partial";
      });
      return { used, faults: [...faults], value: Object.fromEntries(names.map((name, j) => [name, outputs[j].done()])) };
    }

    function entire(inputs: Results, draft: Draft): Results | undefined {
      const count = def.whole && (!depth || depth === 1 && def.whole === "each") && !unsure.length && !step.late.size && countOf(step, levels[0].ports, inputs);
      if (!count) return;
      [draft.runner, draft.inputs, runner.media.remembers] = [runner, inputs, !!runner.media.remembers];
      const sizes = depth ? new Uint8Array(count) : undefined;
      let value: Results, sampled = false, used: Held["used"], faults: Items["faults"] = [];
      let others = 0;
      const start = api.probe.on ? api.probe.now() : 0;
      try {
        const made = def.whole === "each" ? "each" : def.whole!(runner.hands.give(inputs, null), limit => { others = limit; }, ports);
        if (!made) return;
        if (made === "each") {
          const result = mapped(inputs, count, draft, sizes);
          if (!result) return;
          if (count <= others) others = 0;
          ({ value, used, faults } = result);
        } else {
          value = Object.fromEntries(names.map(name => {
            const column = made[name];
            if (Array.isArray(column)) return [name, gather(column)];
            if (column && !(column instanceof Float64Array)) pictures.enlist(column.desk);
            return [name, column ? plain(column, count) : nulls(count)];
          }));
          sampled = Object.values(made).every(column => !column || api.lists.isFar(column));
        }
      } finally {
        if (start) api.probe.add("execute", step.id, start);
        runner.hands.close();
        draft.runner = undefined;
      }
      for (const name of step.held) pictures.hold(value[name]);
      let seen: Glimpse | undefined, last = -1;
      const glimpse = (chosen: number) => {
        if (seen && last === chosen) return seen;
        last = chosen;
        if (others) {
          const stride = Math.ceil((count - 1) / others), from = [chosen];
          for (let i = 0; i < count - 1; i += stride) from.push(i < chosen ? i : i + 1);
          return seen = { at: 0, inputs: { ...inputs, ...sample(inputs, ports, from) }, value: sample(value, names, from) };
        }
        const { at, rows, lists } = fewOf(inputs, count, chosen), answers = rows.map(row => def.execute.call(def.receiver, { ...inputs, ...row }, nothing) as Results);
        return seen = { at, inputs: { ...inputs, ...lists }, value: Object.fromEntries(names.map(name => [name, gather(answers.map(answer => answer[name]))])) };
      };
      let flat: Range[] | undefined;
      draft.state = {
        ...packedState(inputs, count), sizes, used, faults, glimpse: sampled || others ? glimpse : undefined,
        get flat() {
          if (!sizes || flat) return flat;
          const pick = levels[0].take(inputs), rows: Range[] = [];
          let first = 0;
          for (let i = 0; i < count; i++) {
            const row = pick(i), length = sizes[i];
            if (!length && countOf(step, ports, row) === undefined) continue;
            rows.push({ first, inputs: row, count: length, path: [i] });
            first += length;
          }
          return flat = rows;
        },
      } satisfies Items;
      return value;
    }

    const give = (rows: Proofs) => new Set(rows).forEach(own => own && proofs.give(own));
    return (given, previous, draft) => {
      const entirely = entire(given, draft);
      if (entirely) return entirely;
      const old = previous?.state as Held | null;
      if (previous && old && old.inputs !== previous.inputs) previous = { ...previous, inputs: old.inputs };
      const round: Round = { flat: [], branches: [], proved: proofs.of(old), proofsOf: [] };
      const { flat, branches, proofsOf } = round;
      const root = resolve(given, previous, draft, [], [], round);
      check(draft);
      const whole = both(step, root.inputs, previous, flat);
      function done(rows: Range, value: Results) {
        const leaf = rows.work!, held = leaf.draft.state as Items;
        leaf.outputs = value;
        rows.states = held.states;
        rows.stale = held.stale;
        rows.work = undefined;
      }
      function collect() {
        check(draft);
        for (let i = branches.length - 1; i >= 0; i--) branches[i].outputs = join(branches[i], flat);
        if (draft.state && (round.proved || proofsOf.length)) {
          proofs.keep(draft.state, proofsOf);
          give(proofsOf);
        }
        return root.outputs!;
      }
      if (def.background) return (async () => {
        const positions: Position[] = [];
        function match({ first, count, ids, children, inputs, errors }: Group, old?: Layout): Layout {
          const places = placesOf(ids, old ?? null);
          const at = (i: number) => placeIn(old?.count ?? 0, places, i);
          if (children) return { first, count, ids, children: children.map((child, i) => match(child, old?.children?.[at(i)])) };
          const row = take(inputs);
          for (let i = 0; i < count; i++) {
            const prior = at(i), place = old && !old.children && prior >= 0 ? old.first + prior : -1;
            positions[first + i] = { place, inputs: row(i), invalid: errors?.has(i) };
          }
          return { first, count, ids };
        }
        layout = match(root, layout);
        await api.arrange(draft, positions, whole.changed);
        for (const rows of flat) done(rows, await execute(rows.work!, whole, round));
        return collect();
      })();
      function complete() {
        for (const rows of flat) if (rows.work) {
          const leaf = rows.work;
          try {
            done(rows, leaf.resume ? leaf.resume() : execute(leaf, whole, round) as Results);
          } catch (error) {
            if (leaf.resume) draft.resume = complete;
            throw error;
          }
        }
        return collect();
      }
      return complete();
    };
  }

  function receive(step: Step, value: Results): Results {
    const restore = (list: unknown, depth: number): unknown =>
      list === null || !depth || isPacked(list) ? freezeTree(list) : gather((list as readonly unknown[]).map(item => restore(item, depth - 1)));
    return Object.freeze(Object.fromEntries(Object.keys(step.outputs).map(name =>
      [name, restore(value[name], step.spread.length)])));
  }

  const stateIn = (held: Held | null | undefined, i: number) => at(held?.states, i) as Results | null;
  const memoryIn = (held: Held | null | undefined, i: number): Kept => held ? { inputs: nothing, outputs: nothing, state: stateIn(held, i) } : null;

  const lengthOf = (ports: readonly string[], inputs: Results, state?: Held | null) => ports.map(port => (inputs[port] as List | null | undefined)?.length).find(n => n !== undefined) ??
    (state && state.by !== null ? state.count : 0);

  function pickEach(ports: readonly string[], values: Results, i: number): Record<string, unknown> {
    const item = { ...values };
    for (const port of ports) item[port] = at(values[port], i);
    return item;
  }

  function ranges({ state }: Memory): readonly Range[] {
    const held = state as Items | null;
    return held?.flat ?? (held ? [{ first: 0, inputs: held.inputs, path: [], count: held.count, states: held.states, stale: held.stale }] : []);
  }

  function column(flat: readonly Range[], read: (rows: Range) => (i: number) => unknown) {
    const last = flat.at(-1), values = new Array<unknown>(last ? last.first + last.count : 0);
    for (const rows of flat) {
      const item = read(rows);
      for (let i = 0; i < rows.count; i++) values[rows.first + i] = item(i);
    }
    return gather(values);
  }

  function outputsIn(flat: readonly Range[], output: unknown, name?: string) {
    return column(flat, ({ path, stale, saved }) => {
      const list = name !== undefined && saved ? saved[name] : path.reduce<unknown>(at, output);
      return i => name !== undefined && stale?.[i] !== undefined ? stale[i]?.outputs[name] ?? null : at(list, i);
    });
  }

  function together(step: Step, flat: readonly Range[], inputs: Results, remembered = false): Results {
    const ports = step.spread[step.spread.length - 1], values = { ...inputs };
    for (const name of step.parts) {
      const each = ports.includes(name);
      if (flat.length === 1 && each && (!remembered || !flat[0].stale) && flat[0].inputs[name] != null) values[name] = flat[0].inputs[name];
      else values[name] = column(flat, rows => i => {
        const stale = remembered ? rows.stale?.[i] : undefined;
        if (stale !== undefined) return stale?.inputs[name] ?? null;
        return each ? at(rows.inputs[name], i) : rows.inputs[name];
      });
    }
    return values;
  }

  function accepted(step: Step, previous: Memory) {
    const rows: Range[] = [];
    function visit(old: Items, path: number[], saved?: Results) {
      saved = old.saved ?? saved;
      if (path.length + 1 === step.spread.length) {
        const { count, inputs, states, stale } = old, last = rows.at(-1);
        rows.push({ first: last ? last.first + last.count : 0, count, inputs, states, stale, path, saved });
      } else for (let i = 0; i < old.count; i++) {
        const child = at(old.states, i) as Items | null;
        if (child) visit(child, [...path, i], saved && pickEach(Object.keys(saved), saved, i));
      }
    }
    const root = previous.state as Items | null;
    if (root && step.spread.length > 1 && !root.states && root.flat) return whole(step, together(step, root.flat, previous.inputs), root.flat, previous.outputs);
    if (root) visit(root, []);
    const counted = rows.some(({ count, stale }) => count && (!stale || Object.keys(stale).length < count || Object.values(stale).some(Boolean)));
    if (!counted) return nothing;
    return whole(step, together(step, rows, previous.inputs, true), rows, previous.outputs);
  }

  function whole(step: Step, inputs: Results, flat?: readonly Range[], outputs?: Results): Results {
    const values: Record<string, unknown> = Object.assign(Object.create(null), inputs);
    if (flat && outputs) {
      const simple = step.spread.length === 1 && !flat[0]?.stale;
      for (const name in outputs) values[name] = outputs[name] == null || simple ? outputs[name] : outputsIn(flat, outputs[name], name);
      const names = new Set<string>();
      for (const { states } of flat) if (states) {
        if (isPacked(states)) {
          for (const [name] of states.layout.fields) if (name != null) names.add(name);
        } else for (const state of states) if (state) for (const name of Object.keys(state)) names.add(name);
      }
      for (const name of names) if (!Object.hasOwn(outputs, name)) values[name] = column(flat, rows => i => (at(rows.states, i) as Results | null)?.[name] ?? null);
    }
    for (const name in values) values[name] = open(values[name]);
    return bundler(step.def.names)(values);
  }

  function position(held: Held | null, path: readonly number[]) {
    if (held && !held.states && path.length === 2) return (held.flat?.find(row => row.path[0] === path[0])?.first ?? 0) + path[1];
    for (let j = 0; j + 1 < path.length; j++) held = at(held?.states, path[j]) as Held | null;
    return (held?.first ?? 0) + (path.at(-1) ?? 0);
  }

  function both(step: Step, inputs: Results, previous: Kept, flat?: readonly Range[]): NonNullable<Draft["whole"]> {
    let changed: boolean | undefined, current: Results | undefined, before: Results | undefined, past: readonly Range[] | undefined;
    let given: Results | undefined, held: Results | undefined;
    const earlier = () => past ??= previous ? ranges(previous) : [];
    const now = () => current ??= together(step, flat ?? earlier(), inputs);
    const then = () => before ??= previous ? together(step, earlier(), previous.inputs) : nothing;
    const pathOf = ({ outer, at = 0 }: Draft): readonly number[] => outer ? [...pathOf(outer), at] : [];
    function read(draft: Draft) {
      step.media.reads.all();
      given ??= Object.freeze(whole(step, now()));
      held ??= previous ? accepted(step, previous) : nothing;
      const item = flat ? (draft.outer?.first ?? 0) + (draft.at ?? 0) : position(previous?.state as Held | null, pathOf(draft));
      const memory: Record<string, unknown> = { ...held, item };
      if (draft.past && held !== nothing) for (const name in draft.past.inputs) {
        if (step.parts.has(name) || Object.hasOwn(step.outputs, name) || !Object.hasOwn(held, name)) continue;
        memory[name] = open(draft.past.inputs[name]);
      }
      return [given, new Handed((name, before) => step.runner.hands.echo(name, before[name], given)).open(memory)] as const;
    }
    read.changed = () => changed ??= !sameValue(now(), then());
    return read;
  }

  const isShort = (item: readonly Turn[]) => item.reduce((count, [, own]) => count * own, 1) <= 12;
  function everything(step: Step, inputs: Results, value: Results | null, item: readonly Turn[], node: Kept | undefined, wants: Wants): Everything | undefined {
    const names = (side: "inputs" | "outputs") => Object.keys(step[side === "inputs" ? "wants" : side]).filter(name => wants.has(`${side}.${name} all`) || isShort(item) && wants.has(`${side}.${name} all of ${step.id}`)), [taken, given] = [names("inputs"), names("outputs")], held = [...wants].filter(name => name.startsWith("memory.") && name.endsWith(" all")).map(name => name.slice(7, -4));
    if (!taken.length && !given.length && !held.length) return;
    const root = node?.state as Held | null, flat = root && node ? ranges(node) : [{ first: 0, count: item[0][1], inputs, path: [], states: null }];
    const all = { at: position(root, item.map(([at]) => at)), inputs: Object.create(null), outputs: Object.create(null), memory: Object.create(null) };
    const visible = taken.length ? together(step, flat, inputs) : nothing;
    for (const name of taken) all.inputs[name] = step.parts.has(name) ? visible[name] as List : column(flat, () => () => inputs[name]);
    for (const name of given) all.outputs[name] = !value ? [] : step.spread.length > 1 ? outputsIn(flat, value[name]) : value[name] as List | null ?? [];
    for (const name of held) all.memory[name] = column(flat, rows => i => (at(rows.states, i) as Results | null)?.[name] ?? null);
    return all;
  }

  function shown(step: Step, inputs: Results, value: Results | null, node?: Kept, wants?: Wants) {
    const { glimpse, count = 0 } = node?.state as Held | null ?? {}, chosen = Math.min(picks[0] ?? 0, count - 1);
    if (!glimpse || !value || Object.values(value).includes(null)) return shownAt(picks, step, inputs, value, node, wants);
    const { at, inputs: few, value: own } = glimpse(chosen);
    return { ...shownAt([at], step, few, own, undefined, wants), item: [[chosen, count]] satisfies Turn[] };
  }

  function shownAt(picks: readonly number[], step: Step, inputs: Results, value: Results | null, node?: Kept, wants?: Wants) {
    const item: Turn[] = [], given = [inputs, value] as const, root = node;
    let values: Record<string, unknown> = inputs;
    let size: number | undefined;
    step.spread.forEach((ports, depth) => {
      const state = node?.state as Held | null | undefined, count = size ?? lengthOf(ports, values, state), i = Math.min(picks[depth] ?? 0, count - 1);
      size = state?.sizes?.[i];
      item.push([Math.max(0, i), count]);
      values = pickEach(ports, values, i);
      if (value)
        value = Object.fromEntries(Object.entries(value).map(([name, list]) => [name, at(list, i)]));
      node = memoryIn(state, i);
    });
    for (const name of step.parts) values[name] = mend(step, name, values[name]);
    const all = wants && everything(step, ...given, item, root, wants);
    return { inputs: Object.freeze(values), value, item, all, memory: (node?.state ?? null) as Results | null };
  }

  function memoryOf(state: unknown, depth: number): unknown {
    if (!depth || !state) return state;
    const { states } = state as Held;
    return depth > 1 && Array.isArray(states) ? states.map(item => memoryOf(item, depth - 1)) : states;
  }

  function usage(step: Step, memory?: Kept) {
    const used = (memory?.state as Held | null)?.used;
    if (used) return (name: string) => used[name] ?? "unused";
    const rows: Items["row"][] = [];
    function collect(state: Held | null, depth: number) {
      if (!state?.count || state.by === null) return;
      if (depth === 1) {
        const { row, glimpse } = state as Items;
        if (row && !glimpse) rows.push(row);
      } else if (Array.isArray(state.states)) {
        for (const child of state.states) collect(child, depth - 1);
      }
    }
    collect(memory?.state as Held | null, step.spread.length);
    if (!rows.length) return;
    return (name: string) => {
      if (!rows.some(row => row.read[name]?.includes(1))) return "unused";
      return rows.every(row => row.read[name]?.every(value => value === 1)) ? "read" : "partial";
    };
  }

  return {
    usage, check, single, spread, both, receive, shown, mend, admitList, untilOf, memoryOf, selected, isShort,
    get picks() { return picks; },
    pick(next: readonly number[] = []) { if (!sameValue(next, picks)) picks = next; },
  };
};
