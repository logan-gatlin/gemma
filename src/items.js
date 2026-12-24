((api) => {
  "use strict";
  const { lists: { isPacked, isHoled, gather, adopt, grow, layoutFor, kindOf, settle, at, matches }, mustMatch, sameValue, sizeOf, emptyOutputs, ticksFor, freezeTree, excuse, join, admit, valued, hand, spoiled, Swift, spot, disk, clocks } = api;
  const crowded = { message: "There is no memory left for this delay. Use a shorter delay or smaller values.", passing: true };
  let picks = [];

  const empties = spec => spec === "any" || spec.literal === null || !!spec.union?.some(empties);

  function takes(spec, value) {
    if (!isHoled(value) || spec === "any") return true;
    if (spec.union) return spec.union.some(member => takes(member, value));
    if (!spec.items) return false;
    if (isPacked(value)) return empties(spec.items);
    return value.every(item => item === null ? empties(spec.items) : takes(spec.items, item));
  }

  const fitted = (step, name, value) => admit(step, name, takes(step.wants[name], value) ? value : null);

  function mend(step, name, value, refused) {
    try {
      return fitted(step, name, value);
    } catch (error) {
      refused?.push(error);
      return null;
    }
  }

  function countOf(step, ports, inputs) {
    let first;
    for (const port of ports) {
      if (inputs[port] === null) continue;
      first ??= port;
      mustMatch([step.labels[first], step.labels[port]], inputs[first], inputs[port]);
    }
    return inputs[first]?.length;
  }

  function idOf(item) {
    const id = item !== null && typeof item === "object" ? item.id : undefined;
    return typeof id === "string" || typeof id === "number" ? id : undefined;
  }

  function idsOf(ports, inputs, known) {
    for (const port of ports) {
      const list = inputs[port], ids = isPacked(list) ? list.column("id") : list?.length && idOf(list[0]) !== undefined ? list.map(idOf) : null;
      if (!ids) continue;
      if (known?.length === ids.length && ids.every((id, i) => id === known[i])) return known;
      if (ids.every(id => id === id && id != null) && new Set(ids).size === ids.length) return ids;
    }
    return null;
  }

  function placesOf(ids, old) {
    if (!ids || !old?.ids || ids === old.ids) return null;
    const places = new Map(old.ids.map((id, i) => [id, i]));
    return ids.map(id => places.get(id) ?? -1);
  }

  const untilOf = ({ files, due }) => files || due !== undefined ? { files: [...files ?? []], due: due ?? null } : undefined;
  const over = ({ files, due }) => due !== null && due <= clocks.now() || files.some(([path, stamp]) => disk.stamp(path) !== stamp);

  function follow(draft, { files, due }) {
    if (files.length) draft.files ??= new Map();
    for (const [path, stamp] of files) if (!draft.files.has(path)) draft.files.set(path, stamp);
    if (due !== null) draft.due = Math.min(draft.due ?? Infinity, due);
  }

  function sweeperOf(ports, shared, names) {
    const all = (list, text) => list.map((name, k) => text(k, JSON.stringify(name))).join("\n");
    return new Function("execute", "Swift", "step", "draft", "lists", "shared", "outs", "from", "count", "before", "placeOf", "again", "spot", "fault", "told", `
      ${all(ports, k => `const { columns: c${k}, layout: { read: read${k}, same: same${k} } } = lists[${k}], p${k} = before?.[${k}].columns;`)}
      ${all(shared, (k, name) => `const s${k} = shared[${name}];`)}
      ${all(names, k => `const { columns: o${k}, layout: { write: write${k} } } = outs[${k}];`)}
      for (let i = from; i < count; i++) {
        const place = before === null ? -1 : placeOf(i);
        let value = place >= 0 && ${ports.map((_, k) => `same${k}(c${k}, i, p${k}, place)`).join(" && ")} ? again(i, place) : undefined;
        if (value === undefined) {
          spot(i);
          const inputs = { ${all(ports, (k, name) => `${name}: read${k}(c${k}, i),`)} ${all(shared, (k, name) => `${name}: s${k},`)} };
          draft.inputs = inputs;
          try { value = execute(new Swift(inputs, draft, step)); } catch (error) { fault(i, error); value = null; }
          if (draft.told !== undefined) told(i);
        }
        if (value === null) { ${all(names, k => `outs[${k}].skip(i);`)} continue; }
        if (typeof value !== "object") return i;
        let n = 0;
        for (const name in value) n++;
        if (n !== ${names.length}) return i;
        ${all(names, (k, name) => `const x${k} = value[${name}]; if (x${k} === null) outs[${k}].skip(i); else if (!write${k}(o${k}, i, x${k})) return i;`)}
      }
      return count;`);
  }

  function level(step, ports, depth, run, fits) {
    const { def, outputs: contract, config, signature } = step;
    const shared = Object.keys(step.fixed).filter(name => !ports.includes(name));
    const names = Object.keys(contract);
    const plain = step.swift && step.spread.length === 1 && !names.some(name => valued(contract[name]));
    let sweeper;
    const lasts = def.remembers || def.delay !== undefined, keeps = lasts || depth + 1 < step.spread.length;
    return (inputs, clock, previous, draft) => {
      draft.inputs = inputs;
      const old = previous?.state ?? null, known = old?.count ?? 0;
      const arrived = countOf(step, ports, inputs), count = arrived ?? (lasts ? known : 0);
      if (!count && arrived === undefined) {
        draft.state = old && { ...old, by: null };
        draft.rest = true;
        return emptyOutputs(contract);
      }
      const ids = arrived === undefined ? old.ids : idsOf(ports, inputs, old?.ids), places = placesOf(ids, old);
      const lists = ports.map(port => inputs[port]), before = ports.map(port => previous?.inputs[port] ?? null);
      const reusable = !def.speaker && !def.drives && !draft.fresh && old?.by === signature &&
        shared.every(name => sameValue(inputs[name], previous.inputs[name]));
      const columns = names.map(() => new Array(count)), past = names.map(name => previous?.outputs[name] ?? null);
      const kept = keeps ? new Array(count) : null, rests = def.everyTick ? new Array(count) : null;
      const chosen = Math.min(picks[depth] ?? 0, count - 1);
      const faults = new Map(), passing = [], earlier = new Map(old?.faults), base = { ...inputs };
      const told = new Map(), spoken = new Map(old?.told), untils = new Map(), waited = new Map(old?.untils), loose = {};
      let direct = plain && lists.every(isPacked), made;

      const blank = () => ({ inputs: null, last: null, state: null, point: undefined, fault: undefined, told: undefined, played: undefined, passing: undefined, files: undefined, due: undefined,
        rest: false, clock, loose, fresh: draft.fresh, again: draft.again, signal: draft.signal, report: draft.report, waits: draft.waits, full: draft.full });
      const only = keeps || def.background ? null : blank();

      function reuse(i, place) {
        if (!reusable || place < 0 || rests && !old.rests[place] || old.passing.length && old.passing.includes(place) || earlier.size && earlier.get(place) === "" && !faults.size) return false;
        for (let k = 0; k < lists.length; k++) if (!matches(lists[k], i, before[k], place, sameValue)) return false;
        const until = waited.get(place);
        if (until && over(until)) return false;
        if (until) untils.set(i, until);
        for (let k = 0; k < names.length; k++) columns[k][i] = at(past[k], place);
        if (keeps) kept[i] = old.items[place];
        if (rests) rests[i] = true;
        if (earlier.size && earlier.has(place)) faults.set(i, earlier.get(place));
        if (spoken.has(place)) told.set(i, spoken.get(place));
        return true;
      }
      function begin(i, place) {
        const values = { ...base };
        for (let k = 0; k < ports.length; k++) values[ports[k]] = at(lists[k], i);
        const one = only ?? blank();
        spot(depth, ids ? ids[i] : i);
        one.inputs = values;
        one.last = keeps && place >= 0 ? old.items[place] : null;
        one.state = one.last?.state ?? null;
        one.point = one.fault = one.told = one.played = one.passing = one.files = one.due = undefined;
        one.rest = false;
        return one;
      }
      const named = (i, text) => `Item ${i}: ${text}`;
      function blame(i, one, text) {
        faults.set(i, text);
        if (!one.passing) return;
        passing.push(i);
        draft.passing ??= { ...one.passing, error: named(i, one.passing.error) };
      }
      function note(i, one) {
        if (one.told !== undefined) told.set(i, one.told);
        const until = untilOf(one);
        if (until) untils.set(i, until);
      }
      function finish(i, one, value) {
        note(i, one);
        for (let k = 0; k < names.length; k++) columns[k][i] = value[names[k]];
        if (keeps) kept[i] = Object.freeze({ inputs: one.inputs, outputs: Object.freeze(value), config, state: one.state });
        if (rests) rests[i] = one.rest && one.fault === undefined;
        if (one.fault !== undefined) blame(i, one, one.fault);
        if (one.point && i === chosen) draft.point = one.point;
        if (one.played) (draft.played ??= []).push(...one.played);
        if (one.driven) (draft.driven ??= []).push(...one.driven);
      }
      function fail(i, one, error) {
        note(i, one);
        const last = def.delay === undefined ? null : one.last;
        for (let k = 0; k < names.length; k++) columns[k][i] = last?.outputs[names[k]] ?? null;
        if (keeps) kept[i] = one.last;
        if (rests) rests[i] = false;
        blame(i, one, faults.size && !error?.passing ? "" : excuse(one, error, clock));
      }
      const placeOf = i => places ? places[i] : i < known ? i : -1;
      function sweep(from) {
        const kinds = names.map((name, k) => from ? columns[k][from - 1] === null ? null : kindOf(columns[k][from - 1])
          : old?.by === signature && isPacked(past[k]) ? past[k].layout : null);
        if (kinds.includes(undefined) || from === 64) direct = false;
        if (!direct || kinds.includes(null) || ports.some((port, k) => step.unsure.has(port) && fits[port] !== lists[k].layout)) return from;
        direct = false;
        const outs = kinds.map(kind => grow(kind, count));
        if (outs.some(({ columns: own, layout, skip }, k) => !layout.fill(own, columns[k].slice(0, from), skip))) return from;
        const alike = reusable && lists.every(({ layout }, k) => layout === before[k]?.layout) ? before : null;
        const again = (i, place) => reuse(i, place)
          ? Object.fromEntries(names.map((name, k) => [name, columns[k][i]])) : undefined;
        const fault = (i, error) => {
          fail(i, only, error);
          only.fault = only.passing = undefined;
        };
        const tell = i => {
          told.set(i, only.told);
          only.told = undefined;
        };
        const given = Object.fromEntries(shared.map(name => [name, hand(step.wants[name], inputs[name])]));
        only.clock = clock;
        sweeper ??= sweeperOf(ports, shared, names);
        const to = sweeper(def.execute, Swift, step, only, lists, given, outs, from, count, alike, placeOf, again, i => spot(depth, ids ? ids[i] : i), fault, tell);
        if (!settle()) spoiled();
        if (to === count) made = outs.map(out => out.done());
        else for (let k = 0; k < names.length; k++) for (let i = from; i < to; i++) columns[k][i] = outs[k].layout.read(outs[k].columns, i);
        return to;
      }
      function collect() {
        for (const [i, text] of faults) {
          draft.fault = named(i, text);
          break;
        }
        draft.state = { by: signature, ids, count, items: kept, rests, passing, told: [...told], untils: [...untils], faults: [...faults] };
        draft.rest = !rests?.includes(false);
        draft.told = told.get(chosen);
        for (const until of untils.values()) follow(draft, until);
        const value = {};
        let same = past.length > 0;
        for (let k = 0; k < names.length; k++) {
          const prior = past[k], list = adopt(made ? made[k] : gather(columns[k]), prior), equal = sameValue(list, prior);
          value[names[k]] = equal ? prior : list;
          same &&= equal;
        }
        return same ? previous.outputs : value;
      }

      if (def.background) return (async () => {
        for (let i = 0; i < count && !draft.signal?.aborted; i++) {
          const place = placeOf(i);
          if (reuse(i, place)) continue;
          const one = begin(i, place);
          try { finish(i, one, await run(one.inputs, clock, one.last, one)); } catch (error) { fail(i, one, error); }
        }
        return collect();
      })();
      for (let i = 0; i < count; i++) {
        if (direct && (i = sweep(i)) === count) break;
        const place = placeOf(i);
        if (reusable && reuse(i, place)) continue;
        const one = begin(i, place);
        try { finish(i, one, run(one.inputs, clock, one.last, one)); } catch (error) { fail(i, one, error); }
      }
      return collect();
    };
  }

  function later({ def, outputs, config }, run) {
    return (inputs, clock, previous, draft) => {
      const old = previous?.state, empty = emptyOutputs(outputs), last = previous?.outputs ?? empty;
      const now = clock.tick / clock.simulationHz, token = old?.token ?? {};
      let serial = old?.serial ?? 0, ticks = 0, pending;
      if (inputs[def.delay] === null) {
        draft.state = { token, serial, arrived: serial, ticks, own: old?.own ?? null };
        return empty;
      }
      try {
        ticks = ticksFor(inputs[def.delay], clock.simulationHz);
        draft.state = old?.own?.state ?? null;
        pending = run(inputs, clock, old?.own ?? null, draft);
      } catch (error) {
        draft.fault = excuse(draft, error, clock, ticks);
        draft.state = old ?? null;
        return last;
      }
      const own = def.remembers ? Object.freeze({ inputs, outputs: Object.freeze(pending), config, state: draft.state }) : null;
      let window = old?.window?.until >= now ? old.window : undefined;
      const fresh = ticks && !sameValue(pending, old?.pending ?? empty);
      if (fresh && draft.full) {
        draft.fault = excuse(draft, crowded, clock);
        pending = old?.pending;
      } else if (fresh) {
        const due = clock.tick + ticks;
        if (!draft.waits.has(due)) draft.waits.set(due, new Map());
        draft.waits.get(due).set(token, { serial: ++serial, value: pending });
        window = { start: window?.start ?? now, until: due / clock.simulationHz };
      }
      draft.state = { token, serial, arrived: ticks ? old?.arrived ?? 0 : serial, ticks, pending, window, own };
      return ticks ? last : pending;
    };
  }

  function spread(step, run) {
    const parts = [...step.parts], sure = name => !step.unsure.has(name), simple = parts.every(sure), fits = {};
    function part(name, value) {
      if (sure(name) || value === null || typeof value !== "object") return fitted(step, name, value);
      const copy = fits[name]?.copy(value);
      if (copy) return copy;
      const fit = fitted(step, name, value), layout = valued(step.wants[name]) ? undefined : layoutFor(value);
      if (layout?.copy(fit)) fits[name] = layout;
      return fit;
    }
    const leaf = (inputs, clock, previous, draft) => {
      for (let i = 0; i < parts.length; i++) {
        const name = parts[i], value = inputs[name];
        if (!simple || typeof value === "object") inputs[name] = part(name, value);
      }
      return run(draft.inputs = join(step.def, inputs, step.wired), clock, previous, draft);
    };
    return step.spread.reduceRight((run, ports, depth) => level(step, ports, depth, run, fits), leaf);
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

  const weigh = lanes => lanes.values().reduce((bytes, { value }) => bytes + sizeOf(value), 0);

  function receive(step, value) {
    const restore = (list, depth) =>
      list === null || !depth || isPacked(list) ? freezeTree(list) : gather(list.map(item => restore(item, depth - 1)));
    return Object.freeze(Object.fromEntries(Object.keys(step.outputs).map(name =>
      [name, restore(value[name], step.spread.length)])));
  }

  const lengthOf = (ports, inputs, state) => ports.map(port => inputs[port]?.length).find(n => n !== undefined) ??
    (state && state.by !== null ? state.count : 0);

  const pickEach = (ports, values, i) =>
    ({ ...values, ...Object.fromEntries(ports.map(port => [port, at(values[port], i)])) });

  function runs(step, inputs, count, node) {
    return step.spread.reduce((runs, ports) => runs.flatMap(({ values, path, node }) =>
      Array.from({ length: count(ports, values, node?.state) }, (_, i) =>
        ({ values: pickEach(ports, values, i), path: [...path, i], node: node?.state?.items?.[i] }))),
    [{ values: inputs, path: [], node }]);
  }

  const given = (step, values) => join(step.def, { ...values }, step.wired);

  function everything(step, inputs, value, item, node) {
    const all = { at: item[0][0], inputs: {}, outputs: {} }, [ports, inner] = step.spread;
    const each = inner || step.def.all.some(name => step.def.compounds.get(name)?.inputs)
      ? runs(step, inputs, lengthOf, node).map(({ values, path }) => ({ values: given(step, values), path })) : null;
    if (each) all.at = Math.max(0, each.findIndex(({ path }) => path.every((i, depth) => i === item[depth][0])));
    const mild = (name, list) => step.unsure.has(name) && step.parts.has(name)
      ? gather(Array.from({ length: list.length }, (_, i) => mend(step, name, at(list, i)))) : list;
    for (const name of step.def.all) {
      if (Object.hasOwn(inputs, name)) all.inputs[name] = each ? mild(name, gather(each.map(({ values }) => values[name])))
        : ports.includes(name) && inputs[name] ? mild(name, inputs[name])
        : gather(new Array(item[0][1]).fill(inputs[name]));
      if (value && Object.hasOwn(value, name)) all.outputs[name] = step.def.connect ? [value[name]]
        : each ? gather(each.map(({ path }) => path.reduce(at, value[name]))) : value[name] ?? [];
    }
    return all;
  }

  function shown(step, inputs, value, node) {
    const item = [], whole = [inputs, value], root = node;
    let values = inputs;
    step.spread.forEach((ports, depth) => {
      const count = lengthOf(ports, values, node?.state), i = Math.min(picks[depth] ?? 0, count - 1);
      const pick = list => at(list, i);
      item.push([Math.max(0, i), count]);
      values = pickEach(ports, values, i);
      if (value && !step.def.connect)
        value = Object.fromEntries(Object.entries(value).map(([name, list]) => [name, pick(list)]));
      node = node?.state?.items?.[i];
    });
    for (const name of step.parts) values[name] = mend(step, name, values[name]);
    const all = step.def.all.length ? everything(step, ...whole, item, root) : undefined;
    return { inputs: join(step.def, values, step.wired), value, item, all, delayWindow: node?.state?.window };
  }

  function toldBy(step, state) {
    let told = null;
    for (let depth = 0; depth < step.spread.length && state; depth++) {
      const i = Math.min(picks[depth] ?? 0, state.count - 1);
      told = state.told.find(([place]) => place === i)?.[1] ?? null;
      state = state.items?.[i]?.state;
    }
    return told;
  }

  const rows = (step, inputs) => runs(step, inputs, (ports, values) => countOf(step, ports, values) ?? 0)
    .map(({ values }) => {
      for (const name of step.unsure) if (step.parts.has(name)) values[name] = fitted(step, name, values[name]);
      return given(step, values);
    });

  return {
    spread, later, arrive, weigh, receive, shown, rows, mend, empties, untilOf, toldBy,
    get picks() { return picks; },
    pick(next = []) { if (!sameValue(next, picks)) picks = next; },
  };
})
