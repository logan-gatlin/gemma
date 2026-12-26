import type { Options } from "./simulation.ts";
import type { List, Lists, Plan, Results, Samples, Simulation, Step, Values } from "./types.ts";

type Receive = (sample: object) => unknown;
type Entry = readonly [control: string, callback: (value: unknown, outputs: Results | null) => void];
interface Turn { readonly shown?: Results; waiting?: Results; newest?: Results }
interface Session {
  readonly id: string; readonly controller: AbortController; readonly signal: AbortSignal; step: Step; watches: Entry[]; busy: number; complaint: string | null; serial: number; readonly read: Record<string, unknown>; turn: Turn;
  ready: Promise<Receive | undefined>; rows?: readonly Results[]; error?: string; trouble?: string | null; told?: boolean; settled?: boolean;
}
interface Surroundings extends Pick<Values, "sameValue" | "emptyOutputs" | "trace" | "whole" | "bundler"> {
  readonly lists: Lists; sizeOf(value: unknown): number; outputs(step: Step, value: unknown): Results; crowded(count: number, bytes: number): boolean; outside<T>(run: () => T): T; wall(): number;
}

export default (api: Surroundings) => {
  "use strict";
  const { sameValue, sizeOf, emptyOutputs, outputs, trace, whole, crowded, outside, wall, bundler, lists: { seal, bare } } = api;
  const sessions = new Map<string, Session>();
  const STILL = 500, SLOWEST = 8_000;
  let pending = 0, writing = 0, changed = false, ticked = 0, still = STILL;
  let connected: readonly Step[] = [], altered = false;
  const fresh = new Set<string>(), gone = new Set<string>();

  const close = (session: Session) => outside(() => session.controller.abort());

  function error(session: Session, cause: unknown) {
    if (session.signal.aborted) return;
    session.error = trace(cause);
    close(session);
    changed = true;
  }

  function press(shown: unknown, waiting: unknown, value: unknown): unknown {
    if (typeof value === "boolean") return typeof waiting === "boolean" && waiting !== (shown === true) ? waiting : value;
    if (value === null || typeof value !== "object" || waiting === null || typeof waiting !== "object" || whole(value)) return value;
    if (Array.isArray(value) && value.length !== (waiting as List).length) return value;
    const [old, wait, now] = [shown, waiting, value] as Results[];
    let copy: Record<string, unknown> | undefined;
    for (const key of Object.keys(value)) {
      const part = press(old?.[key], wait[key], now[key]);
      if (part === now[key]) continue;
      copy ??= (Array.isArray(value) ? [...value] : { ...value }) as Record<string, unknown>;
      copy[key] = part;
    }
    return !copy ? value : Array.isArray(copy) ? seal(copy) : Object.freeze(copy);
  }

  function arrive({ step, turn }: Session, value: unknown) {
    const data = outputs(step, value && { ...turn.newest ?? emptyOutputs(step.outputs), ...value });
    const late = wall() - ticked > still;
    turn.waiting = turn.waiting && !late ? press(turn.shown, turn.waiting, data) as Results : data;
    turn.newest = data;
  }

  function settings(session: Session) {
    const get = (key: string) => () => {
      const value = session.step.config[key];
      if (!Object.hasOwn(session.read, key)) session.read[key] = value;
      return value;
    };
    const keys = Object.keys(session.step.config);
    return Object.freeze(Object.create(null, Object.fromEntries(keys.map(key => [key, { enumerable: true, get: get(key) }]))));
  }

  function open(step: Step) {
    const { id } = step, controller = new AbortController();
    const { signal } = controller;
    const session: Session = {
      id, controller, signal, step, watches: [], busy: 0, complaint: null, serial: 0, read: Object.create(null), turn: {}, ready: Promise.resolve(undefined),
    };
    const config = settings(session);
    sessions.set(id, session);
    function emit(value: unknown) {
      if (signal.aborted) return false;
      try {
        arrive(session, value);
        return true;
      } catch (cause) {
        if (session.told) session.trouble = trace(cause);
        else error(session, cause);
        return false;
      }
    }
    function watch(control: string, callback: Entry[1]) {
      if (signal.aborted) return;
      if (typeof control !== "string" || typeof callback !== "function") throw TypeError("watch: expected the name of a control and a function");
      const entry: Entry = [control, callback];
      session.watches.push(entry);
      fresh.add(control);
      altered = true;
      return () => {
        session.watches = session.watches.filter(other => other !== entry);
        session.trouble = null;
        altered = changed = true;
      };
    }
    function complain(words: string | null) {
      if (words !== null && typeof words !== "string") throw TypeError("complain: expected a sentence or null");
      if (session.complaint !== words) changed = true;
      session.complaint = words;
    }
    function sent() {
      if (!signal.aborted) gone.add(id);
    }
    signal.addEventListener("abort", () => { altered ||= session.watches.length > 0; });
    session.ready = Promise.resolve().then(async () => {
      if (signal.aborted) return;
      const receive = await outside(() => step.def.connect?.(Object.freeze({ id, config, signal, emit, watch, complain, sent })));
      if (receive !== undefined && typeof receive !== "function")
        throw TypeError("connect must return a function or nothing");
      session.settled = true;
      return receive as Receive | undefined;
    }).catch((cause: unknown) => { error(session, cause); return undefined; });
    return session;
  }

  function send(step: Step, inputs: Results, time: number, rows: readonly Results[]) {
    const session = sessions.get(step.id) ?? open(step);
    if (session.signal.aborted) return;
    session.rows = rows;
    const size = sizeOf(inputs);
    if (crowded(pending, writing + size)) {
      error(session, "This node could not keep up with its inputs and was stopped. Send it less, then go \"To the start\".");
      return;
    }
    pending++;
    session.busy++;
    writing += size;
    const sequence = session.serial++;
    session.ready = session.ready.then(async receive => {
      if (receive && !session.signal.aborted)
        await outside(() => receive(Object.freeze({ inputs: bundler(step.def.names)(bare(inputs)), time, sequence })));
      return receive;
    }).catch((cause: unknown) => { error(session, cause); return undefined; }).finally(() => {
      pending--;
      session.busy--;
      writing -= size;
    });
  }

  function holds(next: Step) {
    const session = sessions.get(next.id);
    if (!session) return false;
    const { step, signal, read } = session;
    if (next.def.connect !== step.def.connect) return false;
    return next.signature === step.signature || !signal.aborted && next.kind === step.kind && sameValue(next.outputs, step.outputs) &&
      Object.keys(read).every(key => sameValue(read[key], next.config[key]));
  }

  function touch(news: Iterable<readonly [control: string, value: unknown, trouble?: string | null]>, valueOf: (id: string) => Results | null) {
    for (const [control, value, trouble] of news) {
      for (const session of sessions.values()) {
        if (session.signal.aborted) continue;
        for (const [name, callback] of session.watches) {
          if (name !== control) continue;
          if (session.trouble !== trouble) changed = true;
          session.trouble = trouble;
          if (trouble || value === null) continue;
          session.told = true;
          try {
            const { turn } = session;
            outside(() => callback(value, turn.waiting ? turn.newest ?? null : valueOf(session.id)));
          } catch (cause) {
            error(session, cause);
          }
          session.told = false;
          if (session.trouble) changed = true;
        }
      }
    }
  }

  function watched() {
    if (!altered) return undefined;
    altered = false;
    const controls = new Set(sessions.values().filter(session => !session.signal.aborted)
      .flatMap(session => session.watches.map(([control]) => control)));
    const news = [...fresh].filter(control => controls.has(control));
    fresh.clear();
    return { controls: [...controls], fresh: news };
  }

  function listen() {
    for (const step of connected) if (!sessions.has(step.id)) open(step);
    return Promise.all(sessions.values().map(({ ready }) => ready));
  }

  function sent() {
    if (!gone.size) return undefined;
    const ids = [...gone];
    gone.clear();
    return ids;
  }

  const idles = ({ settled, busy, complaint, watches, step }: Session) => settled && !busy && !complaint && (watches.length > 0 || !Object.keys(step.outputs).length);

  function awake(id: string) {
    const session = sessions.get(id);
    if (!session) return true;
    return !session.signal.aborted && !idles(session) || !!session.turn.waiting;
  }

  function sync(plan?: Plan) {
    connected = plan ? [...plan.values()].filter(step => step.def.connect) : [];
    for (const [id, session] of sessions) {
      const next = plan?.get(id);
      if (next && holds(next)) {
        session.step = next;
        continue;
      }
      close(session);
      sessions.delete(id);
    }
  }

  function advance(live: Simulation, time: number | null | undefined, options: Options): ReturnType<Simulation["advance"]> {
    if (!connected.length) return live.advance(time, options);
    const last = new Map<string, readonly Results[]>(), deliveries: Parameters<typeof send>[] = [];
    const turns = new Map<Session, Turn>();
    function incoming(samples: Samples) {
      const came: string[] = [];
      for (const session of sessions.values()) {
        const { waiting, newest } = turns.get(session) ?? session.turn;
        if (!waiting) continue;
        const { value = emptyOutputs(session.step.outputs), ...sample } = samples.get(session.id) ?? {};
        samples.set(session.id, { ...sample, ...session.step.def.answers ? { value, raw: undefined, came: waiting } : { value: waiting } });
        turns.set(session, { shown: waiting, waiting: sameValue(waiting, newest) ? undefined : newest, newest });
        came.push(session.id);
      }
      return came;
    }
    function committed(samples: Samples, at: number) {
      for (const step of connected) {
        const sample = samples.get(step.id);
        const session = sessions.get(step.id);
        if (!sample?.rows || sample.error || session?.signal.aborted) continue;
        const { rows } = sample, before = last.get(step.id) ?? session?.rows ?? [];
        if (rows === before) continue;
        last.set(step.id, rows);
        rows.forEach((row, i) => sameValue(before[i], row) || deliveries.push([step, row, at, rows]));
      }
      return options.committed?.(samples, at);
    }
    const batch = live.advance(time, { ...options, incoming, committed });
    if (!batch.progress.steps && !options.before) committed(batch.state.samples, batch.progress.time);
    for (const [session, turn] of turns) session.turn = turn;
    live.state = batch.state;
    if (batch.progress.steps) {
      ticked = wall();
      still = Math.max(STILL, SLOWEST / live.hz);
    }
    for (const args of deliveries) send(...args);
    if (deliveries.length) batch.progress.next ??= ((batch.progress.tick ?? -1) + 1) / live.hz;
    batch.progress.listening = connected.some(({ id }) => {
      const session = sessions.get(id);
      return !session || !session.signal.aborted && !idles(session);
    });
    batch.progress.io_changed = changed;
    changed = false;
    return batch;
  }

  const wrong = ({ error, complaint, trouble }: Partial<Session> = {}) => error ?? complaint ?? trouble;

  return { sync, advance, holds, awake, touch, listen, watched, sent, error: (id: string) => wrong(sessions.get(id)) };
};
