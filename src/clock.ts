import type { Clock } from "./types.ts";

type Storage = new () => { getStore(): unknown; run<T>(store: boolean, run: () => T): T; enterWith(store: boolean): void };

export default (AsyncLocalStorage: Storage) => {
  "use strict";
  const wall = performance.now.bind(performance), start = performance.timeOrigin;
  const outside = new AsyncLocalStorage();
  const asked = new Uint8Array(1);
  let tick = 0, hz = 1, lasts = 1, began: number | undefined;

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

  function note() {
    available();
    if (outside.getStore()) return false;
    asked[0] = 2;
    return true;
  }
  const echo = () => { asked[0] ||= 1; };

  const descriptor = Object.getOwnPropertyDescriptor(performance, "now") ?? Object.getOwnPropertyDescriptor(Performance.prototype, "now");
  Object.defineProperty(performance, "now", { ...descriptor, configurable: true, value: { now: () => note() ? tick * 1000 / hz : wall() }.now });

  const Wall = Date, date = Wall.now.bind(Wall);
  const now = () => note() && began !== undefined ? Math.trunc(began + tick * 1000 / hz) : date();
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

  function enter(clock: Clock) {
    tick = clock.tick;
    hz = clock.hz;
    lasts = clock.ticks ?? 1;
    began = clock.began;
    asked[0] = 0;
  }

  return Object.freeze({
    wall, date, note, echo, asked, available, closed, data,
    now: () => start + wall(),
    delta() {
      note();
      return lasts / hz;
    },
    outside: <T>(run: () => T) => outside.run(true, run),
    inside: () => outside.enterWith(false),
    enter,
    within<T>(clock: Clock, run: () => T, heard: () => void) {
      const outer = [tick, hz, lasts, began, asked[0]] as const;
      enter(clock);
      try {
        return run();
      } finally {
        if (asked[0]) heard();
        [tick, hz, lasts, began, asked[0]] = outer;
      }
    },
    leave() {
      delivering = false;
      tick = 0;
      began = undefined;
      return asked[0];
    },
  });
};
