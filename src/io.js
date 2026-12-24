((api) => {
  "use strict";
  const { sameValue, sizeOf, outputs, trace, outside, wall, bare } = api;
  const sessions = new Map();
  const MAX_PENDING = 65536;
  const MAX_BYTES = 128 * 1024 * 1024;
  const STILL = 500, SLOWEST = 8_000;
  let queued = 0, bytes = 0, pending = 0, writing = 0, changed = false, ticked = 0, still = STILL;
  let connected = [];

  const close = session => outside(() => session.controller.abort());

  function error(session, cause) {
    if (session.signal.aborted) return;
    session.error = session.id + ".connect: " + trace(cause);
    close(session);
    changed = true;
  }

  function drop(session, count) {
    for (; count > 0; count--) {
      const { size } = session.queue.pop();
      bytes -= size;
      queued--;
    }
  }

  function open(step) {
    const { id, config } = step;
    const controller = new AbortController();
    const { signal } = controller;
    const session = { id, controller, signal, step, serial: 0, queue: [], head: 0 };
    sessions.set(id, session);
    function emit(value, { latest = false } = {}) {
      if (signal.aborted) return false;
      try {
        const data = outputs(step, value);
        const size = sizeOf(data);
        const waiting = session.queue.length - session.head;
        if (wall() - ticked > still) drop(session, waiting);
        else if (latest && waiting && session.queue.at(-1).latest) drop(session, 1);
        if (queued >= MAX_PENDING || bytes + size > MAX_BYTES)
          throw RangeError("Input queue full. Reduce the source rate, or emit with { latest: true }, and reset.");
        session.queue.push({ value: data, size, latest });
        queued++;
        bytes += size;
        return true;
      } catch (cause) {
        error(session, cause);
        return false;
      }
    }
    session.ready = Promise.resolve().then(async () => {
      if (signal.aborted) return;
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

  function sync(plan) {
    connected = plan ? [...plan.values()].filter(step => step.def.connect) : [];
    for (const [id, session] of sessions) {
      const next = plan?.get(id);
      if (next?.signature === session.step.signature && next?.def.connect === session.step.def.connect) continue;
      close(session);
      drop(session, session.queue.length - session.head);
      sessions.delete(id);
    }
  }

  function advance(live, time, options) {
    if (!connected.length) return live.advance(time, options);
    const last = new Map(), deliveries = [];
    let offset = 0;
    function incoming(samples) {
      for (const session of sessions.values()) {
        const event = session.queue[session.head + offset];
        if (event) samples.set(session.id, { ...samples.get(session.id), value: event.value });
      }
      offset++;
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
    const batch = live.advance(time, { ...options, incoming: queued ? incoming : undefined, committed });
    if (!batch.progress.steps && !options.before) committed(batch.state.samples, batch.progress.time);
    if (offset) for (const session of sessions.values()) {
      const end = Math.min(session.queue.length, session.head + offset);
      while (session.head < end) {
        bytes -= session.queue[session.head].size;
        session.queue[session.head++] = undefined;
        queued--;
      }
      if (session.head && session.head * 2 >= session.queue.length) {
        session.queue = session.queue.slice(session.head);
        session.head = 0;
      }
    }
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

  return { sync, advance, error: id => sessions.get(id)?.error };
})
