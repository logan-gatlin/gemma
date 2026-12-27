import type { Clock } from "./types.ts";

type Storage = new () => { getStore(): unknown; run<T>(store: boolean, run: () => T): T; enterWith(store: boolean): void };

export default (AsyncLocalStorage: Storage) => {
  "use strict";
  const wall = performance.now.bind(performance), start = performance.timeOrigin;
  const outside = new AsyncLocalStorage();
  const asked = new Uint8Array(1);
  function fixed(tick: number, hz: number, began?: number, elapsed?: Clock["elapsed"]): Clock {
    const ms = (elapsed?.time ?? 0) * 1000 + Math.max(0, tick - (elapsed?.tick ?? 0)) * 1000 / hz;
    return { tick, hz, began, elapsed, ms, delta: 1 / hz };
  }
  function live(previous: Clock, hz: number, time: number): Clock {
    const tick = previous.tick + 1, ms = tick ? time * 1000 : 0;
    const scheduled = position(previous, 1), start = time + 5e-10;
    const due = start >= scheduled && start < scheduled + 1 / hz ? scheduled * 1000 : ms;
    return { tick, hz, due, elapsed: { tick, time: tick ? time : 0 }, ms, delta: (ms - previous.ms) / 1000 };
  }
  function position({ tick, hz, elapsed, ms, due }: Clock, ahead = 0) {
    if (!elapsed) return Math.max(0, tick + ahead) / hz;
    if (tick === elapsed.tick && !ahead) return elapsed.time;
    return ((due ?? ms) + ahead * 1000 / hz) / 1000;
  }
  const idle = fixed(0, 1);
  let current = idle;

  function enter(clock: Clock) {
    current = clock;
    asked[0] = 0;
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

  let following = true;
  async function sample<T>(work: () => T) {
    following = false;
    try {
      return await work();
    } finally {
      following = true;
    }
  }

  function note() {
    available();
    if (outside.getStore()) return false;
    if (following) asked[0] = 2;
    return true;
  }
  const echo = () => { asked[0] ||= 1; };

  const descriptor = Object.getOwnPropertyDescriptor(performance, "now") ?? Object.getOwnPropertyDescriptor(Performance.prototype, "now");
  Object.defineProperty(performance, "now", { ...descriptor, configurable: true, value: { now: () => note() ? current.ms : wall() }.now });

  const Wall = Date, date = Wall.now.bind(Wall);
  const now = () => note() && current.began !== undefined ? Math.trunc(current.began + current.ms) : date();
  Object.defineProperty(Wall, "now", { ...Object.getOwnPropertyDescriptor(Wall, "now"), value: now });
  globalThis.Date = new Proxy(Wall, {
    apply() {
      return new Wall(now()).toString();
    },
    construct(target, args: unknown[], type) {
      return Reflect.construct(target, args.length ? args : [now()], type);
    },
  });
  Wall.prototype.constructor = Date;

  return Object.freeze({
    wall, date, note, echo, sample, asked, available, closed, data,
    now: () => start + wall(),
    delta() {
      note();
      return current.delta;
    },
    outside: <T>(run: () => T) => outside.run(true, run),
    inside: () => outside.enterWith(false),
    fixed, live, position, enter,
    within<T>(clock: Clock, run: () => T, heard: () => void) {
      const outer = current, prior = asked[0], tracking = following;
      following = true;
      enter(clock);
      try {
        return run();
      } finally {
        if (asked[0]) heard();
        following = tracking;
        current = outer;
        asked[0] = prior;
      }
    },
    leave() {
      delivering = false;
      current = idle;
      return asked[0];
    },
  });
};
