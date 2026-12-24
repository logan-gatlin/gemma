((api) => {
  "use strict";
  const { sameValue, sizeOf, emptyOutputs, outputs, trace, whole, outside, wall, lists: { seal, gather, open: spelled, bare } } = api;
  const sessions = new Map();
  const MAX_PENDING = 65536;
  const MAX_BYTES = 128 * 1024 * 1024;
  const STILL = 500, SLOWEST = 8_000;
  let pending = 0, writing = 0, changed = false, ticked = 0, still = STILL;
  let connected = [];

  const close = session => outside(() => session.controller.abort());

  function error(session, cause) {
    if (session.signal.aborted) return;
    session.error = session.id + ".connect: " + trace(cause);
    close(session);
    changed = true;
  }

  function press(shown, waiting, value) {
    if (typeof value === "boolean") return typeof waiting === "boolean" && waiting !== (shown === true) ? waiting : value;
    if (value === null || typeof value !== "object" || waiting === null || typeof waiting !== "object" || whole(value)) return value;
    if (Array.isArray(value) && value.length !== waiting.length) return value;
    let copy;
    for (const key of Object.keys(value)) {
      const part = press(shown?.[key], waiting[key], value[key]);
      if (part === value[key]) continue;
      copy ??= Array.isArray(value) ? [...value] : { ...value };
      copy[key] = part;
    }
    return !copy ? value : Array.isArray(copy) ? seal(copy) : Object.freeze(copy);
  }

  function arrive(session, value) {
    const lists = session.step.def.events;
    const data = outputs(session.step, value && {
      ...session.turn.newest ?? emptyOutputs(session.step.outputs), ...Object.fromEntries(lists.map(name => [name, []])), ...value,
    });
    const count = lists.reduce((count, name) => count + (data[name]?.length ?? 0), 0);
    if (count) {
      const lots = lists.map(name => data[name] ?? []), size = sizeOf(lots);
      session.arrived.push({ lots, count, size });
      session.count += count;
      session.bytes += size;
      while (session.arrived.length > 1 && (session.count > MAX_PENDING || session.bytes > MAX_BYTES)) {
        const oldest = session.arrived.shift();
        session.count -= oldest.count;
        session.bytes -= oldest.size;
      }
    }
    const rest = lists.length ? Object.freeze({ ...data, ...Object.fromEntries(lists.map(name => [name, null])) }) : data;
    const { turn } = session, late = wall() - ticked > still;
    turn.waiting = turn.waiting && !late ? press(turn.shown, turn.waiting, rest) : rest;
    turn.newest = rest;
  }

  function settings(session) {
    const get = key => () => {
      const value = session.step.config[key];
      if (!Object.hasOwn(session.read, key)) session.read[key] = value;
      return value;
    };
    const keys = Object.keys(session.step.config);
    return Object.freeze(Object.create(null, Object.fromEntries(keys.map(key => [key, { enumerable: true, get: get(key) }]))));
  }

  function open(step) {
    const { id } = step, { events } = step.def;
    const controller = new AbortController();
    const { signal } = controller;
    const session = {
      id, controller, signal, step, serial: 0, read: Object.create(null), arrived: [], count: 0, bytes: 0,
      turn: { filled: events.length > 0 },
    };
    const config = settings(session);
    sessions.set(id, session);
    function emit(value) {
      if (signal.aborted) return false;
      try {
        arrive(session, value);
        return true;
      } catch (cause) {
        error(session, cause);
        return false;
      }
    }
    session.ready = Promise.resolve().then(async () => {
      if (signal.aborted) return;
      for (const name of events)
        if (!step.outputs[name]?.items) throw TypeError("events: expected " + name + " to be an output with a list");
      const receive = await outside(() => step.def.connect(Object.freeze({ id, config, signal, emit })));
      if (receive !== undefined && typeof receive !== "function")
        throw TypeError("connect must return a function or nothing");
      return receive;
    }).catch(cause => error(session, cause));
    return session;
  }

  function send(step, inputs, time, rows) {
    const session = sessions.get(step.id) ?? open(step);
    if (session.signal.aborted) return;
    session.rows = rows;
    const size = sizeOf(inputs);
    if (pending >= MAX_PENDING || writing + size > MAX_BYTES) {
      error(session, RangeError("Output queue full. Reduce the input rate and reset."));
      return;
    }
    pending++;
    writing += size;
    const sequence = session.serial++;
    session.ready = session.ready.then(async receive => {
      if (receive && !session.signal.aborted)
        await outside(() => receive(Object.freeze({ inputs: bare(inputs), time, sequence })));
      return receive;
    }).catch(cause => error(session, cause)).finally(() => {
      pending--;
      writing -= size;
    });
  }

  function holds(next) {
    const session = sessions.get(next?.id), { step, signal, read } = session ?? {};
    if (!step || next.def.connect !== step.def.connect) return false;
    return next.signature === step.signature || !signal.aborted && next.kind === step.kind && sameValue(next.outputs, step.outputs) &&
      Object.keys(read).every(key => sameValue(read[key], next.config[key]));
  }

  function take(session, turn, chunks) {
    const { step: { outputs, def: { events } } } = session, { shown, waiting, newest } = turn;
    const present = waiting ?? shown ?? emptyOutputs(outputs);
    const value = !events.length ? present : Object.freeze({ ...present, ...Object.fromEntries(events.map((name, i) =>
      [name, chunks.length === 1 ? chunks[0].lots[i] : gather(chunks.flatMap(({ lots }) => spelled(lots[i])))])) });
    const rest = waiting && !sameValue(waiting, newest) ? newest : undefined;
    return [value, { shown: present, waiting: rest, newest, filled: chunks.length > 0 }];
  }

  function sync(plan) {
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

  function advance(live, time, options) {
    if (!connected.length) return live.advance(time, options);
    const last = new Map(), deliveries = [];
    const turns = new Map();
    function incoming(samples) {
      for (const session of sessions.values()) {
        const turn = turns.get(session) ?? session.turn, chunks = turns.has(session) ? [] : session.arrived;
        if (!turn.waiting && !turn.filled && !chunks.length) continue;
        const [value, next] = take(session, turn, chunks);
        samples.set(session.id, { ...samples.get(session.id), value });
        turns.set(session, next);
      }
    }
    function committed(samples, at) {
      for (const step of connected) {
        const sample = samples.get(step.id);
        const session = sessions.get(step.id);
        if (!sample || sample.error || session?.signal.aborted) continue;
        const { rows } = sample, before = last.get(step.id) ?? session?.rows ?? [];
        if (rows === before) continue;
        last.set(step.id, rows);
        rows.forEach((row, i) => sameValue(before[i], row) || deliveries.push([step, row, at, rows]));
      }
      return options.committed?.(samples);
    }
    const batch = live.advance(time, { ...options, incoming, committed });
    if (!batch.progress.steps && !options.before) committed(batch.state.samples, batch.progress.time);
    for (const [session, turn] of turns) Object.assign(session, { turn, arrived: [], count: 0, bytes: 0 });
    live.state = batch.state;
    if (batch.progress.steps) {
      ticked = wall();
      still = Math.max(STILL, SLOWEST / live.hz);
    }
    for (const args of deliveries) send(...args);
    batch.progress.listening = connected.some(step => !sessions.get(step.id)?.signal.aborted);
    batch.progress.io_changed = changed;
    changed = false;
    return batch;
  }

  return { sync, advance, holds, error: id => sessions.get(id)?.error };
})
