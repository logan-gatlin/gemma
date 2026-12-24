((api) => {
  "use strict";
  const { sameValue, sizeOf, outputs, trace, outside } = api;
  const sessions = new Map();
  const MAX_PENDING = 65536;
  const MAX_BYTES = 128 * 1024 * 1024;
  let queued = 0, bytes = 0, pending = 0, writing = 0, changed = false;
  let connected = [];

  const close = session => outside(() => session.controller.abort());

  function error(session, cause) {
    if (session.signal.aborted) return;
    session.error = session.id + ".connect: " + trace(cause);
    close(session);
    changed = true;
  }

  function open(step) {
    const { id, config } = step;
    const controller = new AbortController();
    const { signal } = controller;
    const session = { id, controller, signal, step, serial: 0, queue: [], head: 0 };
    sessions.set(id, session);
    function emit(value) {
      if (signal.aborted) return false;
      try {
        const data = outputs(step, value);
        const size = sizeOf(data);
        if (queued >= MAX_PENDING || bytes + size > MAX_BYTES)
          throw RangeError("Input queue full. Reduce the source rate and reset.");
        session.queue.push({ value: data, size });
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

  function send(step, inputs, time) {
    const session = sessions.get(step.id) ?? open(step);
    if (session.signal.aborted) return;
    session.inputs = inputs;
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
        await outside(() => receive(Object.freeze({ inputs, time, sequence })));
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
      queued -= session.queue.length - session.head;
      for (let i = session.head; i < session.queue.length; ++i) bytes -= session.queue[i].size;
      sessions.delete(id);
    }
  }

  function advance(live, time, options) {
    if (!connected.length) return live.advance(time, options);
    const last = new Map(), deliveries = [];
    let offset = 0;
    function incoming(samples) {
      options.incoming?.(samples);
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
        if (sameValue(last.get(step.id) ?? session?.inputs, sample.inputs)) continue;
        last.set(step.id, sample.inputs);
        deliveries.push([step, sample.inputs, at]);
      }
      return options.committed?.(samples);
    }
    const batch = live.advance(time, { ...options, incoming: queued ? incoming : options.incoming, committed });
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
    for (const args of deliveries) send(...args);
    batch.progress.listening = connected.some(step => !sessions.get(step.id)?.signal.aborted);
    batch.progress.io_changed = changed;
    changed = false;
    return batch;
  }

  return { sync, advance, error: id => sessions.get(id)?.error };
})
