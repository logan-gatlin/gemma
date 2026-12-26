import type { MessagePort as Port } from "node:worker_threads";
import type { Held, Raw, Source, Value } from "./schemes.ts";
import type { Asks, Draft, Given, Mode, Outside, Receipt, Say, Schemes, Told, Trail, Values } from "./types.ts";

export interface Sent { readonly number: number; readonly mode: Mode; readonly stamps: readonly (readonly [path: string, stamp: string | null])[] }
interface Run extends Pick<Sent, "number" | "mode"> { readonly stamps: ReadonlyMap<string, string | null>; readonly wrote: Set<string>; readonly heard: Map<string, Receipt>; heeds?: boolean; over?: boolean }
interface Inside { readonly run: Run; readonly draft: Draft; readonly items: Trail }
type Post = { readonly answer: Receipt } | { readonly loaded: readonly [address: string, told: Told] };
interface Surroundings extends Pick<Given, "disk">, Pick<Values, "fail"> { readonly schemes: Schemes; readonly port: MessagePort; readonly bell: Int32Array; readonly say: Say }

export default (api: Surroundings) => {
  "use strict";
  const { schemes, disk, port, bell, say } = api, fail: Values["fail"] = api.fail;
  const { parse, cast, still, shaped, refused, laid, lent, packed, labelled, origin, keyOf, local, sight } = schemes;
  const { readdirSync, readFileSync } = process.getBuiltinModule("node:fs"), { AsyncLocalStorage } = process.getBuiltinModule("node:async_hooks"), { receiveMessageOnPort } = process.getBuiltinModule("node:worker_threads");
  const GLANCE = 10;
  const inside = new AsyncLocalStorage<Inside>(), waits = new Map<string, ((told: Told) => void)[]>();

  function tell(asks: Asks, items: Trail = inside.getStore()?.items ?? []) {
    const { run } = inside.getStore() ?? {};
    if (run && !run.over) say({ asks, by: run.number, items });
  }

  function ask(asks: Asks): Receipt {
    const left: unknown[] = [];
    let answer: Receipt | undefined;
    tell(asks);
    while (!answer) {
      const heard = Atomics.load(bell, 1);
      for (let next: { readonly message: Partial<{ readonly answer: Receipt }> } | undefined; !answer && (next = receiveMessageOnPort(port as object as Port));) {
        ({ answer } = next.message);
        if (!answer) left.push(next.message);
      }
      if (!answer) Atomics.wait(bell, 1, heard, GLANCE);
    }
    if (left.length) setImmediate(() => left.forEach(data => (port.onmessage as ((event: { readonly data: unknown }) => unknown) | null)?.({ data })));
    return answer;
  }

  function here(what: string) {
    const now = inside.getStore();
    if (!now) return fail(what, "only execute can do this");
    return now;
  }

  function looked(source: Source, { mode, wrote }: Run): Receipt {
    const { kind } = source, key = keyOf(source), { pieces, stamp = disk.stamp(key) }: Receipt = mode !== "live" || wrote.has(key) ? ask({ before: key }) : {};
    let held: Held = { value: null };
    if (pieces?.[0][1] !== false) try {
      held = shaped(kind, kind === "folder" ? readdirSync(key, { withFileTypes: true }) : readFileSync(key) as Raw);
    } catch (error) { held = refused(source, error); }
    if (mode === "live") tell({ saw: [key, stamp] });
    return { held: laid(held, pieces), stamp };
  }

  function asked(source: Source, { heard }: Run): Receipt {
    const known = heard.get(source.name), answer = known ?? ask({ reads: source });
    if (known) return known;
    if (!heard.size) queueMicrotask(() => heard.clear());
    heard.set(source.name, answer);
    return answer;
  }

  function open(source: Source) {
    const { run, draft } = here("read"), key = keyOf(source);
    if (sight(source)) throw `An async execute can't read ${source.name}`;
    if (run.over) return null;
    const { held = { value: null }, stamp = "" } = local(source) ? looked(source, run) : asked(source, run), { value = null, fault } = held;
    (draft.files ??= new Map()).set(key, stamp);
    if (fault !== undefined) throw fault;
    return still(lent(source, value));
  }

  function put(source: Source, value: Value | null, more: boolean) {
    const { run } = here("write");
    if (run.over) return false;
    const { value: sends = false, fault } = ask({ writes: [source, value, more] });
    if (local(source)) run.wrote.add(keyOf(source));
    if (fault !== undefined) throw fault;
    return sends;
  }

  const outside: Outside = {
    read: (address: string) => open(parse(address, "read")) as never,
    write(address, value) {
      const { more, ...source } = parse(address, "write"), cargo = cast(source, value);
      if (sight(source)) throw `An async execute can't write to ${source.name}`;
      return put(source, cargo, more);
    },
    keep(name: string, value?: unknown) {
      const source = labelled(name);
      if (value === undefined) {
        tell({ took: [name, source.name] });
        return open(source) as never;
      }
      put(source, packed(value), false);
      return value as never;
    },
    download(address) {
      const { run } = here("download"), known = waits.get(origin(address).address) ?? [];
      return new Promise((done, failed) => {
        if (run.over) return;
        waits.set(address, [...known, told => told.path === undefined ? failed(told.fault) : done(told.path)]);
        if (!known.length) tell({ loads: address });
      });
    },
    fits(path, stamp) {
      const { run } = inside.getStore() ?? {}, known = run?.stamps.get(path);
      return (known === undefined ? disk.stamp(path) : known) === stamp;
    },
    saw() {},
    stays: (items, count, ids) => tell({ stays: [count, ids] }, items),
    lost: items => tell({ lost: true }, items),
    heed() {
      const { run } = inside.getStore() ?? {};
      if (run && !run.heeds) tell({ heeds: true });
      if (run) run.heeds = true;
    },
    within: (draft, items, work) => inside.run({ ...here("within"), draft, items }, work),
  };

  return {
    outside,
    async during<T>({ number, mode, stamps }: Sent, draft: Draft, work: () => T | Promise<T>) {
      const run: Run = { number, mode, stamps: new Map(stamps), wrote: new Set(), heard: new Map() };
      waits.clear();
      try {
        return await inside.run({ run, draft, items: [] }, work);
      } finally { run.over = true; }
    },
    hears(post: object): boolean {
      if (!("loaded" in post)) return "answer" in post;
      const [address, told] = (post as Extract<Post, { readonly loaded: unknown }>).loaded, all = waits.get(address) ?? [];
      waits.delete(address);
      for (const done of all) done(told);
      return true;
    },
  };
};
