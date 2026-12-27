import type { MessagePort as Port } from "node:worker_threads";
import type { Exposure } from "./live.ts";
import type { Held, Raw, Source, Value } from "./schemes.ts";
import type { Asks, Draft, Given, Media, Mode, Outside, Receipt, Reply, Say, Schemes, Told, Trail, Values } from "./types.ts";

export interface Sent { readonly id: string; readonly number: number; readonly mode: Mode; readonly stamps: readonly (readonly [path: string, stamp: string | null])[] }
interface Run extends Pick<Sent, "id" | "number" | "mode"> { readonly stamps: ReadonlyMap<string, string | null>; readonly heard: Map<string, Receipt>; heeds?: boolean; over?: boolean }
interface Inside { readonly run: Run; readonly draft: Draft; readonly items: Trail }
type Post = { readonly answer: Receipt } | { readonly loaded: readonly [address: string, told: Told] };
interface Surroundings extends Pick<Given, "disk">, Pick<Media, "pack" | "unpack">, Pick<Values, "fail"> { readonly show: ReturnType<Given["make"]["live"]>["show"]; readonly schemes: Schemes; readonly port: MessagePort; readonly bell: Int32Array | ((message: Reply) => Receipt); readonly say: Say }

export default (api: Surroundings) => {
  "use strict";
  const { schemes, disk, port, bell, say } = api, fail: Values["fail"] = api.fail;
  const { parse, cast, still, shaped, refused, laid, lent, packed, labelled, origin, local, sight } = schemes;
  const { readdirSync, readFileSync } = process.getBuiltinModule("node:fs"), { AsyncLocalStorage } = process.getBuiltinModule("node:async_hooks"), { receiveMessageOnPort } = process.getBuiltinModule("node:worker_threads");
  const GLANCE = 10;
  const inside = new AsyncLocalStorage<Inside>(), waits = new Map<string, ((told: Told) => void)[]>();

  const current = () => inside.getStore();
  function tell(asks: Asks, items: Trail = current()?.items ?? []) {
    const { run } = current() ?? {};
    if (run && !run.over) say({ asks, by: run.number, items });
  }

  function ask(asks: Asks): Receipt {
    if (typeof bell === "function") {
      const { run, items } = here("read");
      return bell({ asks, by: run.number, items });
    }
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
    const now = current();
    if (!now) return fail(what, "only execute can do this");
    return now;
  }

  function looked(source: Source, { mode }: Run): Receipt {
    const { kind } = source, { key, pieces, stamp = key && disk.stamp(key), fault } = ask({ before: source });
    if (fault) throw fault;
    if (!key || stamp === undefined) return {};
    let held: Held = { value: null };
    if (pieces?.[0][1] !== false) try {
      held = shaped(kind, kind === "folder" ? readdirSync(key, { withFileTypes: true }) : readFileSync(key) as Raw);
    } catch (error) { held = refused(source, error); }
    if (mode === "live") tell({ saw: [key, stamp] });
    return { key, held: laid(held, pieces), stamp };
  }

  function asked(source: Source, { heard }: Run): Receipt {
    const known = heard.get(source.name), answer = known ?? ask({ reads: source, every: here("read").draft.every });
    if (known) return known;
    if (!heard.size) queueMicrotask(() => heard.clear());
    heard.set(source.name, answer);
    return answer;
  }

  const frames = new WeakMap<Receipt, ReturnType<Surroundings["show"]>>();
  function open(source: Source) {
    const { run, draft } = here("read");
    if (run.over) return null;
    if (source.kind === "channel" || sight(source)) {
      const reply = sight(source) ? asked(source, run) : ask({ reads: source });
      const { key, stamp, packet, fault } = reply;
      if (fault) throw fault;
      if (!packet || !key || stamp === undefined) return null;
      schemes.observed(draft, source, key, stamp);
      if (!sight(source)) return api.unpack(packet).value;
      if (!frames.has(reply)) frames.set(reply, api.show(api.unpack(packet).value as Exposure | null));
      return frames.get(reply);
    }
    const { key = source.name, held = { value: null }, stamp = "" } = local(source) ? looked(source, run) : asked(source, run), { value = null, fault } = held;
    schemes.observed(draft, source, key, stamp);
    if (source.kind === "web") draft.response = { issue: held.issue, charset: held.charset };
    if (fault !== undefined) throw fault;
    return still(lent(source, value));
  }

  function put(source: Source, value: Value | null, more: boolean) {
    const { run } = here("write");
    if (run.over) return false;
    const { value: sends = false, fault } = ask({ writes: [source, value, more] });
    if (fault !== undefined) throw fault;
    return sends;
  }

  const outside: Outside = {
    read: (address: string) => open(parse(address, here("read").run.id, "read")) as never,
    write(address, value) {
      const { run } = here("write");
      const goal = !run.over && parse(address, run.id, "write", run.mode);
      if (!goal) return false;
      const { more, ...source } = goal;
      if (run.mode === "rehearsal" && sight(source)) return put(source, null, false);
      if (source.kind === "channel" || source.kind === "page" || sight(source)) {
        const packet = api.pack(sight(source) ? cast(source, value) : value, { sends: true });
        const result = ask({ send: source, packet: { value: packet.value, media: packet.media } });
        if (result.fault) throw result.fault;
        return result.value ?? false;
      }
      const cargo = cast(source, value);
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
      const { run } = current() ?? {}, known = run?.stamps.get(path);
      return (known === undefined ? disk.stamp(path) : known) === stamp;
    },
    saw() {},
    stays: (items, count, ids) => tell({ stays: [count, ids] }, items),
    lost: (items, fault) => tell({ lost: fault ?? null }, items),
    heed() {
      const { run } = current() ?? {};
      if (run && !run.heeds) tell({ heeds: true });
      if (run) run.heeds = true;
    },
    within: (draft, items, work) => inside.run({ ...here("within"), draft, items }, work),
  };

  return {
    outside,
    async during<T>({ id, number, mode, stamps }: Sent, draft: Draft, work: () => T | Promise<T>) {
      const run: Run = { id, number, mode, stamps: new Map(stamps), heard: new Map() };
      waits.clear();
      const context = { run, draft, items: [] };
      try {
        return await inside.run(context, work);
      } finally {
        run.over = true;
      }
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
