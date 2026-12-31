import type { Clock, FrameRate, Watch } from "./types.ts";

type Storage = new <S>() => { getStore(): S | undefined; run<T>(store: S, run: () => T): T; enterWith(store: S): void };

export default (AsyncLocalStorage: Storage) => {
  "use strict";
  const wall = performance.now.bind(performance), start = performance.timeOrigin;
  const outside = new AsyncLocalStorage<boolean>();
  function fixed(tick: number, hz: number, previous?: Clock, rehearsal?: number, rate = previous?.rate): Clock {
    const elapsed = previous?.rehearsal === undefined ? previous?.elapsed :
      { tick: 0, time: 0, from: 0, steps: 0, lead: 0 };
    const steps = Math.max(0, tick - (elapsed?.tick ?? 0));
    const ms = (elapsed?.time ?? 0) * 1000 + (rate ? steps * 1000 * rate[1] / rate[0] : steps * 1000 / hz);
    return { tick, hz, rate, elapsed, ms, delta: rate ? rate[1] / rate[0] : 1 / hz, rehearsal };
  }
  function shutter(rate: FrameRate, degrees: number, looks: number, end: number | null) {
    const offsets = Array.from({ length: looks }, (_, i) => ((i + 0.5) / looks - 0.5) * degrees / 360);
    return function* (clock: Clock) {
      for (const offset of offsets) {
        const frame = Math.max(0, clock.tick + offset), look = frame * rate[1] / rate[0];
        if (end !== null && look >= end) break;
        yield frame === clock.tick ? clock : { ...clock, look, ms: look * 1000, delta: (1 + offset) * clock.delta };
      }
    };
  }
  function live(previous: Clock, hz: number, time: number): Clock {
    const tick = previous.tick + 1, ms = tick ? time * 1000 : 0;
    const scheduled = position(previous, 1), start = time + 5e-10;
    const due = start >= scheduled && start < scheduled + 1 / hz ? scheduled * 1000 : ms;
    const from = previous.elapsed?.time ?? 0, steps = Math.max(0, previous.tick - (previous.elapsed?.tick ?? 0));
    const lead = previous.elapsed?.lead ?? (tick && previous.rehearsal === undefined ? 1 : 0);
    const listenFrom = previous.rehearsal ?? previous.elapsed?.listenFrom;
    return { tick, hz, due, elapsed: { tick, time: tick ? time : 0, from, steps, lead, listenFrom }, ms, delta: (ms - previous.ms) / 1000 };
  }
  function position({ tick, hz, rate, elapsed, ms, due, rehearsal, look }: Clock, ahead = 0) {
    if (look !== undefined) return look + ahead / hz;
    if (rehearsal !== undefined) return rehearsal + ahead / hz;
    if (!elapsed) return rate ? Math.max(0, tick + ahead) * rate[1] / rate[0] : Math.max(0, tick + ahead) / hz;
    if (tick === elapsed.tick && !ahead) return elapsed.time;
    return ((due ?? ms) + ahead * 1000 / hz) / 1000;
  }
  const idle = fixed(0, 1);
  const state = (current: Clock) => ({ current, node: null as Watch["node"], asked: new Uint8Array(1), following: true });
  const main = state(idle);
  const active = new AsyncLocalStorage<ReturnType<typeof state>>();
  const context = () => active.getStore() ?? main;
  function isolate<T>(watch: Watch, clock: Clock, work: () => T) {
    if (!Object.getOwnPropertyDescriptor(watch, "node")?.get) {
      main.node = watch.node;
      Object.defineProperty(watch, "node", {
        get: () => context().node,
        set: (node: Watch["node"]) => { context().node = node; },
      });
    }
    return active.run(state(clock), work);
  }

  function enter(clock: Clock) {
    const lane = context();
    lane.current = clock;
    lane.asked[0] = 0;
  }

  let delivering = false;
  function closed(): never {
    throw new TypeError("This value is only available during execute. Read it in execute and keep it in a variable.");
  }
  function available() {
    if (delivering) closed();
  }
  function data<T>(run: () => T) {
    const before = delivering;
    delivering = true;
    try {
      return run();
    } finally {
      delivering = before;
    }
  }

  async function sample<T>(work: () => T) {
    const lane = context();
    lane.following = false;
    try {
      return await work();
    } finally {
      lane.following = true;
    }
  }

  function note() {
    available();
    if (outside.getStore()) return false;
    const lane = context();
    if (lane.following) lane.asked[0] = 2;
    return true;
  }
  const echo = () => { context().asked[0] ||= 1; };

  const descriptor = Object.getOwnPropertyDescriptor(performance, "now") ?? Object.getOwnPropertyDescriptor(Performance.prototype, "now");
  Object.defineProperty(performance, "now", { ...descriptor, configurable: true, value: { now: () => note() ? context().current.ms : wall() }.now });

  const Wall = Date, date = Wall.now.bind(Wall);
  const now = () => { note(); return date(); };
  Object.defineProperty(Wall, "now", { ...Object.getOwnPropertyDescriptor(Wall, "now"), value: now });
  globalThis.Date = new Proxy(Wall, {
    apply() {
      return new Wall(now()).toString();
    },
    construct(target, args: unknown[], type) {
      if (!args.length) note();
      return Reflect.construct(target, args, type);
    },
  });
  Wall.prototype.constructor = Date;

  function closing(watch: Watch) {
    const limit = 10_000, files = new Map<object, { name: string; until: number }>();
    function report() {
      let last = 0;
      const names = new Set<string>();
      for (const { name, until } of files.values()) {
        if (name) names.add(name);
        last = Math.max(last, until);
      }
      watch.closing?.(Math.max(0, last - wall()), [...names]);
    }
    return {
      start(key: object, name: string) {
        const file = files.get(key);
        if (file?.name === name) return;
        files.set(key, { name, until: file?.until ?? wall() + limit });
        report();
      },
      wrote(key: object) {
        const file = files.get(key);
        if (file) {
          file.until = wall() + limit;
          report();
        }
      },
      expired: (key: object) => (files.get(key)?.until ?? Infinity) <= wall(),
      has: (key: object) => files.has(key),
      done(key: object) { if (files.delete(key)) report(); },
    };
  }

  return Object.freeze({
    closing,
    wall, date, note, echo, sample, isolate, available, closed, data,
    get asked() { return context().asked; },
    now: () => start + wall(),
    timeline(numerator: number, denominator: number, stop: number) {
      const { current } = context(), { tick, rate, look } = current;
      const frame = rate && look === undefined ? tick * rate[1] * numerator / (rate[0] * denominator) : position(current) * numerator / denominator;
      const at = look === undefined ? Math.floor(frame + 1e-8) : frame;
      if (at < stop) note();
      return at;
    },
    elapsed() {
      if (!note()) return wall() / 1000;
      const { current } = context();
      return current.rate ? position(current) : current.ms / 1000;
    },
    span(rate: number, clock = context().current, shifted = true) {
      const { tick, hz, elapsed, rehearsal } = clock;
      const at = Math.max(0, tick - (elapsed?.tick ?? 0)) + Number(!elapsed && rehearsal === undefined);
      const lead = shifted && elapsed ? elapsed.lead : 0;
      const frame = (time: number, steps: number) => {
        const samples = Math.max(0, steps + lead) * rate;
        return Math.round(time * rate + (clock.rate ? samples * clock.rate[1] / clock.rate[0] : samples / hz));
      };
      const playing = elapsed?.tick === tick, live = playing || rehearsal !== undefined;
      const first = playing ? frame(elapsed.from, elapsed.steps) : frame(elapsed?.time ?? 0, at - 1);
      const end = frame(elapsed?.time ?? 0, at);
      return { first, count: end - first, live, playing, empty: live && !tick, last: clock.last };
    },
    delta() {
      note();
      return context().current.delta;
    },
    outside: <T>(run: () => T) => outside.run(true, run),
    inside: () => outside.enterWith(false),
    fixed, shutter, live, position, enter,
    within<T>(clock: Clock, run: () => T, heard: () => void) {
      const lane = context(), { current, asked, following } = lane;
      const prior = asked[0];
      lane.following = true;
      lane.current = clock;
      asked[0] = 0;
      try {
        return run();
      } finally {
        if (asked[0]) heard();
        lane.following = following;
        lane.current = current;
        asked[0] = prior;
      }
    },
    leave() {
      delivering = false;
      const lane = context();
      lane.current = idle;
      return lane.asked[0];
    },
  });
};
