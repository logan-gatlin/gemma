export default (AsyncLocalStorage) => {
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

  function replace(owner, name, simulate) {
    const native = owner?.[name];
    if (typeof native !== "function") return;
    const { [name]: value } = { [name](...args) { return (simulated() ? simulate : native).apply(this, args); } };
    Object.defineProperty(owner, name, { ...Object.getOwnPropertyDescriptor(owner, name), value });
    return native;
  }

  replace(performance, "now", milliseconds);
  replace(Bun, "nanoseconds", () => Number(nanoseconds()));
  replace(process, "uptime", () => tick / hz);
  const { bigint } = process.hrtime;
  replace(process, "hrtime", previous => {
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
  const { get: timeOrigin, ...origin } = Object.getOwnPropertyDescriptor(timeline, "timeOrigin");
  Object.defineProperty(timeline, "timeOrigin", {
    ...origin, get() { return outside.getStore() ? timeOrigin.call(this) : 0; },
  });
  const marked = (name, options) => [name, { ...options, startTime: options?.startTime ?? milliseconds() }];
  const mark = replace(timeline, "mark", function (...args) { return mark.apply(this, marked(...args)); });
  globalThis.PerformanceMark = process.getBuiltinModule("node:perf_hooks").PerformanceMark =
    new Proxy(PerformanceMark, {
      construct: (target, args, type) => Reflect.construct(target, simulated() ? marked(...args) : args, type),
    });
  const measure = replace(timeline, "measure", function (name, start, end) {
    const span = start !== null && typeof start === "object" ? { ...start } : { start, end };
    if (span.duration === undefined) span.end ??= milliseconds();
    return measure.call(this, name, span);
  });

  const RealDate = Date;
  const now = replace(RealDate, "now", () => {
    const time = tick * 1000;
    return (time - time % hz) / hz;
  });
  globalThis.Date = new Proxy(RealDate, {
    apply: () => new RealDate(RealDate.now()).toString(),
    construct: (target, args, type) => Reflect.construct(target, args.length ? args : [RealDate.now()], type),
  });
  RealDate.prototype.constructor = Date;

  const formatter = Intl.DateTimeFormat.prototype, formats = new WeakMap();
  const { get: format, ...getter } = Object.getOwnPropertyDescriptor(formatter, "format");
  Object.defineProperty(formatter, "format", {
    ...getter, get() {
      const native = format.call(this);
      if (!formats.has(native)) formats.set(native, date => native(date === undefined ? RealDate.now() : date));
      return formats.get(native);
    },
  });
  const { formatToParts } = formatter;
  formatter.formatToParts = function (date) {
    return formatToParts.call(this, date === undefined ? RealDate.now() : date);
  };

  if (globalThis.Temporal) {
    const { Instant, Now } = Temporal;
    const instant = () => Instant.fromEpochNanoseconds(nanoseconds());
    const zoned = (zone = Now.timeZoneId()) => instant().toZonedDateTimeISO(zone);
    replace(Now, "instant", instant);
    replace(Now, "zonedDateTimeISO", zoned);
    replace(Now, "plainDateTimeISO", zone => zoned(zone).toPlainDateTime());
    replace(Now, "plainDateISO", zone => zoned(zone).toPlainDate());
    replace(Now, "plainTimeISO", zone => zoned(zone).toPlainTime());
  }

  return Object.freeze({
    wall,
    now: () => start + wall(),
    date: () => now.call(RealDate),
    note: simulated,
    outside: fn => outside.run(true, fn),
    inside: () => outside.enterWith(false),
    enter(at, rate) {
      tick = at;
      hz = rate;
      timed = false;
    },
    within({ tick: at, simulationHz: rate }, run, heard) {
      const outer = [tick, hz, timed];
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
