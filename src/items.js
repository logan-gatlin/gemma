((api) => {
  "use strict";
  const { lists: { isPacked, isHoled, seal, gather, at, matches }, sameValue, sizeOf, emptyOutputs, delayTicksOf, freezeTree, trace, paint, join } = api;
  let picks = [];

  const plural = n => n + (n === 1 ? " item" : " items");

  const empties = spec => spec === "any" || spec.literal === null || !!spec.union?.some(empties);

  function takes(spec, value) {
    if (!isHoled(value) || spec === "any") return true;
    if (spec.union) return spec.union.some(member => takes(member, value));
    if (!spec.items) return false;
    if (isPacked(value)) return empties(spec.items);
    return value.every(item => item === null ? empties(spec.items) : takes(spec.items, item));
  }

  const mend = (step, name, value) => takes(step.wants[name], value) ? paint(step, name, value) : null;

  function countOf(step, ports, inputs) {
    let count, first;
    for (const port of ports) {
      const list = inputs[port];
      if (list === null) continue;
      if (count === undefined) [count, first] = [list.length, port];
      else if (list.length !== count)
        throw RangeError(`${step.labels[first]} has ${plural(count)}, but ${step.labels[port]} has ${list.length}`);
    }
    return count;
  }

  function idOf(item) {
    const id = item !== null && typeof item === "object" ? item.id : undefined;
    return typeof id === "string" || typeof id === "number" ? id : undefined;
  }

  function idsOf(ports, inputs, known) {
    for (const port of ports) {
      const list = inputs[port];
      if (list === null || isPacked(list) || !list.length || idOf(list[0]) === undefined) continue;
      if (known?.length === list.length && list.every((item, i) => idOf(item) === known[i])) return known;
      const ids = list.map(idOf);
      if (!ids.includes(undefined) && new Set(ids).size === ids.length) return ids;
    }
    return null;
  }

  function placesOf(ids, old) {
    if (!ids || !old?.ids || ids === old.ids) return null;
    const places = new Map(old.ids.map((id, i) => [id, i]));
    return ids.map(id => places.get(id) ?? -1);
  }

  function level(step, ports, depth, run) {
    const { def, outputs: contract, config, signature } = step;
    const shared = Object.keys(step.fixed).filter(name => !ports.includes(name));
    const names = Object.keys(contract);
    const keeps = def.remembers || def.delay !== undefined || depth + 1 < step.spread.length;
    return (inputs, clock, previous, draft) => {
      draft.inputs = inputs;
      const old = previous?.state ?? null, count = countOf(step, ports, inputs);
      if (count === undefined) {
        draft.state = old && { ...old, by: null };
        return emptyOutputs(contract);
      }
      const ids = idsOf(ports, inputs, old?.ids), places = placesOf(ids, old), known = old?.count ?? 0;
      const lists = ports.map(port => inputs[port]), before = ports.map(port => previous?.inputs[port] ?? null);
      const reusable = !def.stateful && !draft.fresh && old?.by === signature &&
        shared.every(name => sameValue(inputs[name], previous.inputs[name]));
      const columns = names.map(() => new Array(count)), past = names.map(name => previous?.outputs[name] ?? null);
      const kept = keeps ? new Array(count) : null;
      const chosen = Math.min(picks[depth] ?? 0, count - 1);
      const faults = new Map(), earlier = new Map(old?.faults), base = { ...inputs };

      function reuse(i, place) {
        if (!reusable || place < 0 || earlier.size && earlier.get(place) === "" && !faults.size) return false;
        for (let k = 0; k < lists.length; k++) if (!matches(lists[k], i, before[k], place, sameValue)) return false;
        for (let k = 0; k < names.length; k++) columns[k][i] = at(past[k], place);
        if (keeps) kept[i] = old.items[place];
        if (earlier.size && earlier.has(place)) faults.set(i, earlier.get(place));
        return true;
      }
      function begin(i, place) {
        const values = { ...base };
        for (const port of ports) values[port] = at(inputs[port], i);
        const last = keeps && place >= 0 ? old.items[place] : null;
        return { inputs: values, last, state: last?.state ?? null, point: undefined, fault: undefined,
          loose: true, fresh: draft.fresh, signal: draft.signal, report: draft.report, waits: draft.waits };
      }
      function finish(i, one, value) {
        for (let k = 0; k < names.length; k++) columns[k][i] = value[names[k]];
        if (keeps) kept[i] = Object.freeze({ inputs: one.inputs, outputs: Object.freeze(value), config, state: one.state });
        if (one.fault !== undefined) faults.set(i, one.fault);
        if (one.point && i === chosen) draft.point = one.point;
      }
      function fail(i, one, error) {
        for (const column of columns) column[i] = null;
        if (keeps) kept[i] = one.last;
        faults.set(i, faults.size ? "" : trace(error));
      }
      function collect() {
        for (const [i, text] of faults) {
          draft.fault = `Item ${i + 1} of ${count}: ${text}`;
          break;
        }
        draft.state = { by: signature, ids, count, items: kept, faults: [...faults] };
        const value = {};
        let same = past.length > 0;
        for (let k = 0; k < names.length; k++) {
          const list = gather(columns[k]), prior = past[k], equal = sameValue(list, prior);
          value[names[k]] = equal ? prior : list;
          same &&= equal;
        }
        return same ? previous.outputs : value;
      }

      if (def.background) return (async () => {
        for (let i = 0; i < count && !draft.signal?.aborted; i++) {
          const place = places ? places[i] : i < known ? i : -1;
          if (reuse(i, place)) continue;
          const one = begin(i, place);
          try { finish(i, one, await run(one.inputs, clock, one.last, one)); } catch (error) { fail(i, one, error); }
        }
        return collect();
      })();
      for (let i = 0; i < count; i++) {
        const place = places ? places[i] : i < known ? i : -1;
        if (reuse(i, place)) continue;
        const one = begin(i, place);
        try { finish(i, one, run(one.inputs, clock, one.last, one)); } catch (error) { fail(i, one, error); }
      }
      return collect();
    };
  }

  function later({ def, outputs, config }, run) {
    return (inputs, clock, previous, draft) => {
      const now = clock.tick / clock.simulationHz, empty = emptyOutputs(outputs);
      const old = previous?.state, token = old?.token ?? {};
      let serial = old?.serial ?? 0;
      if (inputs[def.delay] === null) {
        draft.state = { token, serial, arrived: serial, own: old?.own ?? null };
        return empty;
      }
      const ticks = delayTicksOf(def.delay, inputs, clock);
      draft.state = old?.own?.state ?? null;
      const pending = run(inputs, clock, old?.own ?? null, draft);
      const own = def.remembers ? Object.freeze({ inputs, outputs: Object.freeze(pending), config, state: draft.state }) : null;
      let window = old?.window?.until >= now ? old.window : undefined;
      if (ticks && !sameValue(pending, old?.pending ?? empty)) {
        const due = clock.tick + ticks;
        if (!draft.waits.has(due)) draft.waits.set(due, new Map());
        draft.waits.get(due).set(token, { serial: ++serial, value: pending });
        window = { start: window?.start ?? now, until: due / clock.simulationHz };
      }
      draft.state = { token, serial, arrived: ticks ? old?.arrived ?? 0 : serial, pending, window, own };
      return ticks ? previous?.outputs ?? empty : pending;
    };
  }

  function spread(step, run) {
    const once = step.def.delay === undefined ? run : later(step, run);
    const leaf = (inputs, clock, previous, draft) => {
      for (const name of step.parts) inputs[name] = mend(step, name, inputs[name]);
      return once(draft.inputs = join(step.def, inputs, step.wired), clock, previous, draft);
    };
    return step.spread.reduceRight((run, ports, depth) => level(step, ports, depth, run), leaf);
  }

  function land(node, lanes) {
    const state = node?.state;
    if (!state) return node;
    if (state.token) {
      const lane = lanes.get(state.token);
      return lane?.serial > state.arrived
        ? { ...node, outputs: lane.value, state: { ...state, arrived: lane.serial } } : node;
    }
    const items = state.items.map(item => land(item, lanes));
    const collect = name => [name, gather(items.map(item => item?.outputs[name] ?? null))];
    const outputs = state.by === null ? node.outputs : Object.freeze(Object.fromEntries(Object.keys(node.outputs).map(collect)));
    return Object.freeze({ ...node, outputs, state: { ...state, items } });
  }

  function arrive(sample, lanes) {
    const previous = land(sample.previous, lanes);
    return { ...sample, previous, value: sample.value === sample.previous?.outputs ? previous.outputs : sample.value };
  }

  const weigh = value => value instanceof Map ? value.values().reduce((bytes, one) => bytes + sizeOf(one.value), 0) : sizeOf(value);

  function receive(step, value) {
    const restore = (list, depth) =>
      list === null || !depth || isPacked(list) ? freezeTree(list) : gather(list.map(item => restore(item, depth - 1)));
    return Object.freeze(Object.fromEntries(Object.keys(step.outputs).map(name =>
      [name, restore(value[name], step.spread.length)])));
  }

  const lengthOf = (ports, inputs) => ports.map(port => inputs[port]?.length).find(n => n !== undefined) ?? 0;

  const pickEach = (ports, values, i) =>
    ({ ...values, ...Object.fromEntries(ports.map(port => [port, at(values[port], i)])) });

  function runs(step, inputs, count) {
    return step.spread.reduce((runs, ports) => runs.flatMap(({ values, path }) =>
      Array.from({ length: count(ports, values) }, (_, i) => ({ values: pickEach(ports, values, i), path: [...path, i] }))),
    [{ values: inputs, path: [] }]);
  }

  const listOf = (step, name, list) => step.gray.has(name) && Array.isArray(list) ? seal(list.map(item => paint(step, name, item))) : list ?? [];

  function given(step, values) {
    const inputs = { ...values };
    for (const name of step.parts) inputs[name] = paint(step, name, inputs[name]);
    return join(step.def, inputs, step.wired);
  }

  function everything(step, inputs, value, item) {
    const all = { at: item[0][0], inputs: {}, outputs: {} }, [ports, inner] = step.spread;
    const each = inner || step.def.all.some(name => step.def.compounds.get(name)?.inputs)
      ? runs(step, inputs, lengthOf).map(({ values, path }) => ({ values: given(step, values), path })) : null;
    if (each) all.at = Math.max(0, each.findIndex(({ path }) => path.every((i, depth) => i === item[depth][0])));
    for (const name of step.def.all) {
      if (Object.hasOwn(inputs, name)) all.inputs[name] = each ? gather(each.map(({ values }) => values[name]))
        : ports.includes(name) ? listOf(step, name, inputs[name]) : gather(new Array(item[0][1]).fill(inputs[name]));
      if (value && Object.hasOwn(value, name)) all.outputs[name] = step.def.connect ? [value[name]]
        : each ? gather(each.map(({ path }) => path.reduce(at, value[name]))) : value[name] ?? [];
    }
    return all;
  }

  function shown(step, inputs, value, node) {
    const item = [], whole = [inputs, value];
    let values = inputs;
    step.spread.forEach((ports, depth) => {
      const count = lengthOf(ports, values), i = Math.min(picks[depth] ?? 0, count - 1);
      const pick = list => at(list, i);
      item.push([Math.max(0, i), count]);
      values = pickEach(ports, values, i);
      if (value && !step.def.connect)
        value = Object.fromEntries(Object.entries(value).map(([name, list]) => [name, pick(list)]));
      node = node?.state?.items?.[i];
    });
    for (const name of step.parts) values[name] = mend(step, name, values[name]);
    const all = step.def.all.length ? everything(step, ...whole, item) : undefined;
    return { inputs: join(step.def, values, step.wired), value, item, all, delayWindow: node?.state?.window };
  }

  const rows = (step, inputs) => runs(step, inputs, (ports, values) => countOf(step, ports, values) ?? 0)
    .map(({ values }) => given(step, values));

  return {
    spread, arrive, weigh, receive, shown, rows, mend, empties,
    get picks() { return picks; },
    pick(next = []) { if (!sameValue(next, picks)) picks = next; },
  };
})
