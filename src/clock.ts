import type { PerformanceMarkOptions, PerformanceMeasureOptions } from "node:perf_hooks";
import type { Clock } from "./types.ts";

type Storage = new () => { getStore(): unknown; run<T>(store: boolean, run: () => T): T; enterWith(store: boolean): void };

export default (AsyncLocalStorage: Storage) => {
  "use strict";
  const wall = performance.now.bind(performance), start = performance.timeOrigin;
  const outside = new AsyncLocalStorage();
  let tick = 0, hz = 1, timed = false;

  const milliseconds = () => tick * 1000 / hz;
  const nanoseconds = () => BigInt(tick) * 1_000_000_000n / BigInt(hz);

  function simulated() {
    if (outside.getStore()) return false;
    return timed = true;
  }

  function replace<K extends string, F extends Function>(owner: { readonly [N in K]?: F }, name: K, simulate: Function) {
    const native = owner?.[name];
    if (typeof native !== "function") return;
    const { [name]: value } = { [name](this: unknown, ...args: unknown[]) { return (simulated() ? simulate : native).apply(this, args); } };
    Object.defineProperty(owner, name, { ...Object.getOwnPropertyDescriptor(owner, name), value });
    return native;
  }

  replace(performance, "now", milliseconds);
  replace(Bun, "nanoseconds", () => Number(nanoseconds()));
  replace(process, "uptime", () => tick / hz);
  const { bigint } = process.hrtime;
  replace(process, "hrtime", (previous?: readonly [seconds: number, rest: number]) => {
    const now = nanoseconds();
    let seconds = Number(now / 1_000_000_000n), rest = Number(now % 1_000_000_000n);
    if (previous) {
      seconds -= previous[0];
      rest -= previous[1];
      if (rest < 0) { seconds--; rest += 1e9; }
    }
    return [seconds, rest];
  });
  process.hrtime.bigint = bigint;
  replace(process.hrtime, "bigint", nanoseconds);

  const timeline = Performance.prototype;
  const { get: timeOrigin, ...origin } = Object.getOwnPropertyDescriptor(timeline, "timeOrigin") ?? {};
  Object.defineProperty(timeline, "timeOrigin", {
    ...origin, get() { return outside.getStore() ? timeOrigin?.call(this) : 0; },
  });
  const marked = (name: string, options?: PerformanceMarkOptions): [string, PerformanceMarkOptions] => [name, { ...options, startTime: options?.startTime ?? milliseconds() }];
  const mark = replace(timeline, "mark", function (this: Performance, ...args: Parameters<typeof marked>): unknown { return mark?.apply(this, marked(...args)); });
  const Mark = new Proxy(PerformanceMark, {
    construct: (target, args: Parameters<typeof marked>, type) => Reflect.construct(target, simulated() ? marked(...args) : args, type),
  });
  for (const owner of [globalThis, process.getBuiltinModule("node:perf_hooks")]) Object.assign(owner, { PerformanceMark: Mark });
  const measure = replace(timeline, "measure", function (this: Performance, name: string, start?: string | PerformanceMeasureOptions | null, end?: string | number): unknown {
    const span = start !== null && typeof start === "object" ? { ...start } : { start: start ?? undefined, end };
    if (span.duration === undefined) span.end ??= milliseconds();
    return measure?.call(this, name, span);
  });

  const RealDate = Date;
  const now = replace(RealDate, "now", () => {
    const time = tick * 1000;
    return (time - time % hz) / hz;
  });
  globalThis.Date = new Proxy(RealDate, {
    apply: () => new RealDate(RealDate.now()).toString(),
    construct: (target, args: unknown[], type) => Reflect.construct(target, args.length ? args : [RealDate.now()], type),
  });
  RealDate.prototype.constructor = Date;

  const formatter = Intl.DateTimeFormat.prototype, formats = new WeakMap<object, (date?: Date | number) => string>();
  const { get: format, ...getter } = Object.getOwnPropertyDescriptor(formatter, "format") ?? {};
  Object.defineProperty(formatter, "format", {
    ...getter, get() {
      const native = format?.call(this);
      if (!formats.has(native)) formats.set(native, date => native(date === undefined ? RealDate.now() : date));
      return formats.get(native);
    },
  });
  const { formatToParts } = formatter;
  formatter.formatToParts = function (date?: Date | number) {
    return formatToParts.call(this, date === undefined ? RealDate.now() : date);
  };

  if (globalThis.Temporal) {
    const { Instant, Now } = Temporal;
    const instant = () => Instant.fromEpochNanoseconds(nanoseconds());
    const zoned = (zone = Now.timeZoneId()) => instant().toZonedDateTimeISO(zone);
    replace(Now, "instant", instant);
    replace(Now, "zonedDateTimeISO", zoned);
    replace(Now, "plainDateTimeISO", (zone?: string) => zoned(zone).toPlainDateTime());
    replace(Now, "plainDateISO", (zone?: string) => zoned(zone).toPlainDate());
    replace(Now, "plainTimeISO", (zone?: string) => zoned(zone).toPlainTime());
  }

  return Object.freeze({
    wall,
    now: () => start + wall(),
    date: (): number => now?.call(RealDate),
    note: simulated,
    outside: <T>(fn: () => T) => outside.run(true, fn),
    inside: () => outside.enterWith(false),
    enter(at: number, rate: number) {
      tick = at;
      hz = rate;
      timed = false;
    },
    within<T>({ tick: at, simulationHz: rate }: Pick<Clock, "tick" | "simulationHz">, run: () => T, heard: () => void) {
      const outer = [tick, hz, timed] as const;
      [tick, hz, timed] = [at, rate, false];
      try {
        return run();
      } finally {
        if (timed) heard();
        [tick, hz, timed] = outer;
      }
    },
    leave() {
      tick = 0;
      return timed;
    },
  });
};
