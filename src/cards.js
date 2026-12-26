export default (api) => {
  "use strict";
  const {
    core: { isList, plural, ui }, toolkit: shippedToolkit, toolkitText, lists, watch, serialize, deserialize, probe, clocks, Retold, graph, enter,
    leave, Undrawn, each, retry, buffers, cardTexture, columnsOf, PIECE, written, spelled, spell, posted, unposted, settleAll, settle, fail, trace,
    reason, plain, mapRecord, Print, snapshot, parted, sentence, printLabels, ruleFor, resolveInputs, tabled, hand, spoiled, localValues, regard, buildPlan,
    pictures, items, Simulation, tidy, sameValue, bulk, definitions, bundler, faultOf, background, wireValue, works, seen, TRACE_SECONDS, excuse, keepLook, mold,
  } = api;
  const { freezeTree } = lists;
  let toolkit, editorUi = false, motionFrame, mediaErrors, cardError, cardWaits;
  Object.defineProperty(globalThis, Symbol.for("gemma.ui"), { get: () => toolkit });
  const grabbed = new Map();
  const letGo = () => grabbed.clear();
  function grabbedStarts() {
    for (const [key, { id }] of grabbed) if (!graph.live.plan.has(id)) grabbed.delete(key);
    return [...grabbed.values()].map(({ start }) => start);
  }
  const locate = stack => toolkit?.locate(stack) ?? stack;

  function installUi(source, editor) {
    const next = compileUi(source);
    if (!next.ui || !next.gp || typeof next.lower !== "function" || typeof next.compose !== "function")
      fail("ui", "invalid toolkit");
    toolkit = next;
    editorUi = editor ?? editorUi;
    for (const step of graph.live.plan.values()) {
      step.layout = undefined;
      step.displayTimeout = undefined;
    }
  }

  const portCap = () => toolkit.portCap();

  function sectionsOf(source) {
    const lines = source.split("\n"), files = [], marker = "// @gemma-ui ";
    lines.forEach((line, i) => {
      if (line.startsWith(marker)) files.push({ name: line.slice(marker.length), start: i + 1 });
    });
    const locate = stack => stack.replace(/ui\.js(?:, <anonymous>)?:(\d+):/g, (match, n) => {
      const line = Number(n) - 2;
      const file = files.findLast(f => f.start < line);
      return file ? "ui/" + file.name + ":" + (line - file.start) + ":" : match;
    });
    return { lines, files, locate };
  }

  function compileUi(source) {
    if (source === null) {
      let sections;
      const locate = stack => stack.includes("ui.js:") ? (sections ??= sectionsOf(toolkitText())).locate(stack) : stack;
      return { ...shippedToolkit(() => motionFrame), locate };
    }
    const { lines, files, locate } = sectionsOf(source);
    try {
      const build = new Function("currentMotion", source + "\n//# sourceURL=ui.js");
      return { ...build(() => motionFrame), locate };
    } catch (error) {
      if (error instanceof SyntaxError) {
        for (const [i, file] of files.entries()) {
          const end = i + 1 < files.length ? files[i + 1].start - 1 : lines.length;
          try {
            new Function('"use strict";\n' + lines.slice(file.start, end).join("\n"));
          } catch (e) {
            const line = /\(:(\d+)\)/.exec(e.stack)?.[1] - 3;
            throw new Retold(e.message + (line > 0 ? `\n    at ui/${file.name}:${line}:1` : " in ui/" + file.name));
          }
        }
      }
      if (typeof error?.stack === "string") error.stack = locate(error.stack);
      throw error;
    }
  }

  function mediaError(handle) {
    if (!mediaErrors) fail("mediaError", "only a display can go on without a picture");
    const data = buffers.get(handle);
    if (!data) fail("resource", "expected a live resource handle");
    const error = data instanceof pictures.Seen || data?.remote ? pictures.faultOf(handle)
      : data instanceof Undrawn ? data.failure() : null;
    if (error !== null) mediaErrors.add(error);
    return error;
  }

  const nodeError = () => cardError?.() ?? null, nodeWaits = () => cardWaits?.() ?? null;
  const scrolls = (points, cursor) => points?.at(-1)[0] > cursor - TRACE_SECONDS;
  const sent = { rows: new Map(), flowing: null, serial: 0, numbers: new WeakMap(), texts: new Map(), met: new WeakSet() }, BRIEFLY = 1024;

  const inPieces = item => written.has(item) || item !== null && typeof item === "object" && !(item.length > 1024) &&
    pictures.find(item) >= PIECE && Object.values(item).some(inPieces);

  const UNREAD = "unread", learned = new WeakMap(), nothing = new Set(), everything = { has: () => true, size: -1 };
  const wantsOf = (step, whole) => whole ? everything : learned.get(definitions.get(step?.kind)) ?? nothing;

  function learn(asked) {
    for (const [id, names] of asked) {
      const kind = definitions.get(graph.live.plan.get(id)?.kind);
      if (kind) learned.set(kind, new Set([...learned.get(kind) ?? [], ...names]));
    }
  }

  function mediaData(bytes, value, read, words) {
    if (value === null) return [null, words ? null : bytes(read instanceof Uint8Array ? read : new Uint8Array(serialize(read))), words ? read : undefined];
    if (value === false) try {
      return read ? [false, bytes(Array.isArray(read) ? spelled.get(read) ?? spell(read) : lists.numbersOf(read)), Array.isArray(read)] : [false, null, UNREAD];
    } catch (error) {
      return [false, null, trace(error), error?.passing === "late"];
    }
    if (value.handle) {
      const { handle, width, height, format, data, error, note = error } = value;
      return [handle, data ? [width, height, format, bytes(data)] : null, note, !!error];
    }
    const samples = data => Object.fromEntries(Object.entries(columnsOf(data)).map(([k,v]) => [k,bytes(v)]));
    const data = buffers.get(value);
    if (!read) return [value, null, UNREAD];
    if (data instanceof Undrawn) {
      try {
        return [value, samples(data.read())];
      } catch (error) {
        return [value, null, trace(error), error?.passing === "late"];
      }
    }
    return [value, samples(data)];
  }

  const reportOf = (step, sample) => background.report(step, sample) ?? (step?.spread.length ? items.toldBy(step, sample?.previous?.state) : sample?.told) ?? null;
  const lookOf = (step, sample) => !sample || sample.error && !step?.spread.length ? undefined : step?.media.look;

  function ask(rule, value) {
    const answer = { rule, value, verdict: "late" };
    const takes = () => { answer.verdict = true; }, refuses = error => { answer.verdict = { message: trace(error), place: error?.place }; };
    try {
      const given = rule.asks(value);
      if (rule.waits) given.then(takes, refuses);
      else takes();
    } catch (error) {
      refuses(error);
    }
    return answer;
  }

  let asked;
  function checked(id, key, text) {
    const step = graph.live.plan.get(id), rule = step && ruleFor(step.def, key, step.variadic);
    if (!rule) return null;
    if (asked?.rule !== rule || asked.value !== text) asked = ask(rule, text);
    return asked.verdict;
  }

  function verdictsOf({ def: { slow }, settings, variadic, media }) {
    if (!slow.length) return slow;
    const known = [asked, ...media.verdicts ?? []];
    return media.verdicts = slow.flatMap(([key, rule]) => (variadic[key]?.members ?? [key]).filter(name => Object.hasOwn(settings, name)).map(name =>
      known.find(one => one?.rule === rule && sameValue(one.value, settings[name])) ?? ask(rule, settings[name])));
  }

  function refusalOf(step) {
    const { value, verdict } = verdictsOf(step).find(({ verdict }) => verdict.message) ?? {};
    if (!verdict || pictures.shownIn(step.id).list.some(view => view.error)) return null;
    const line = verdict.place && typeof value === "string" && value.split("\n")[verdict.place[0] - 1];
    return line ? verdict.message + "\n" + line.trim() : verdict.message;
  }

  const complaintOf = (step, sample) => sample?.error ?? faultOf(step.id) ?? lookOf(step, sample)?.fault ?? refusalOf(step);

  const SHARE = 1 / 8, PAUSE = 500;

  function lookAt(step, { raw, inputs, value }, report, { wait, count }) {
    const { id, def, settings: config, shapes, media: { look: old } } = step, { preview, connected, names } = def, bundle = bundler(names);
    const basis = [config, shapes, connected, inputs, value, report];
    if (old && !old.late && sameValue(old.basis, basis) || old?.come?.() === false) return;
    const rest = old && !wait ? old.fault && old.late ? PAUSE : old.cost * (sameValue(old.basis[0], config) ? count / SHARE : 1) : 0;
    if (clocks.wall() - old?.at < rest) return void (old.late = true);
    const open = (specs, values) => lists.view(values, (value, name) => hand(specs[name], value));
    const look = { basis }, draft = { drawn: old?.drawn }, start = probe.on ? probe.now() : 0;
    let fault;
    enter(step, raw, { clock: watch.moment, draft, look });
    try {
      const made = clocks.within(watch.moment, () => snapshot(preview(Object.freeze({
        inputs: bundle(open(step.wants, inputs)), outputs: open(step.outputs, value), config, shapes: bundle(shapes), connected, names, report,
      })) ?? null, "preview", true), () => {});
      if (!lists.settle(def)) spoiled();
      look.made = made;
    } catch (error) {
      lists.settle();
      fault = excuse(draft, error, watch.moment);
      if (error?.passing === "late") look.made = old?.made ?? null;
    }
    keepLook(step, watch.node, fault);
    leave(null);
    if (probe.on) probe.add("preview", id, start);
  }

  function wantedIn(id, wants, { inputs, value, all }, facts, room) {
    const wanted = [], rooms = new Map(), sides = [["inputs.", inputs, all?.inputs], ["outputs.", value, all?.outputs]];
    const add = (path, room) => {
      const seen = new Set();
      return handle => {
        if (!handle.texture || seen.has(handle)) return;
        if (!rooms.has(handle)) rooms.set(handle, room);
        wanted.push([path + seen.size, handle, rooms.get(handle)]);
        seen.add(handle);
      };
    };
    for (const [side, ports] of sides) for (const port in ports) if (wants.has(side + port))
      pictures.find(ports === value ? cardTexture(id, ports[port]) : ports[port], add(side + port + " ", room));
    for (const [side, , every] of sides) for (const port in every) if (wants.has(side + port))
      pictures.find(every[port], add("all " + side + port + " ", pictures.roomFor(every[port].length, room)));
    let count = 0;
    pictures.find(facts, ({ texture }) => { if (texture) count++; });
    pictures.find(facts, add("facts ", pictures.roomFor(count, room)));
    return wanted;
  }

  function follow(id, whole, room) {
    const { samples, previews = samples, observed = previews } = graph.live.state, step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, observed.get(id), wants);
    if (sample) pictures.follow(id, wantedIn(id, wants, sample, [reportOf(step, sample), lookOf(step, sample)?.made ?? null], room), whole, room, () => follow(id, false, room));
  }

  function drawPictures(visible, picks, whole, rooms, asked) {
    learn(asked);
    const { samples, previews = samples, observed = previews } = graph.live.state;
    items.pick(picks);
    pictures.sweep();
    const count = visible.filter(id => graph.live.plan.get(id)?.def.preview).length;
    each(visible, id => {
      const step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, observed.get(id), wants), old = sent.rows.get(id);
      if (!sample) return;
      const known = old?.wants === wants.size ? old : null, report = reportOf(step, sample);
      if (step.def.preview && (!sample.error || step.spread.length)) lookAt(step, sample, report, { wait: whole, count });
      const preview = lookOf(step, sample)?.made ?? null;
      const room = rooms ? rooms[id] ?? pictures.TINY : pictures.ROOM;
      if (known && pictures.fits(id, room) && !pictures.late(id) && known.inputs === sample.inputs && known.value === sample.value && known.report === report && known.preview === preview) return;
      follow(id, whole, room);
      for (const [side, ports, before] of [["inputs.", sample.inputs, known?.inputs], ["outputs.", sample.value, known?.value]])
        for (const port in ports) if (ports[port] !== before?.[port] && wants.has(side + port)) pictures.find(ports[port], mold);
    });
    pictures.flush();
    tidy(graph.live, graph.live.state);
  }

  function previewSnapshot({visible, now, inspect, layout, picks, fresh, last, whole}) {
    items.pick(picks);
    if (fresh) {
      sent.rows.clear();
      sent.flowing = null;
    }
    sent.serial = Math.max(sent.serial, last);
    const { state } = graph.live, samples = state.observed ?? state.previews ?? state.samples;
    const errors = Object.create(null), flowing = [];
    if (!layout) {
      const near = new Set(visible);
      for (const group of graph.live.demand(inspect ? [...visible, inspect.node] : visible)) {
        for (const {id} of group) {
          const sample = samples.get(id), value = sample?.value;
          const error = near.has(id) ? complaintOf(graph.live.plan.get(id), sample) : sample?.error ?? faultOf(id);
          if (error) errors[id] = error;
          for (const port in value) if (value[port] !== null) flowing.push(id, port);
        }
      }
    }
    const steady = layout || sent.flowing?.length === flowing.length && flowing.every((name, i) => name === sent.flowing[i]);
    const held = new Set();
    for (const { media } of sent.rows.values()) for (const number of media) held.add(number);
    for (const [text, { number }] of sent.texts) if (!held.has(number)) sent.texts.delete(text);
    const next = new Map(), media = new Map();
    const lend = (part, uses, describe) => {
      const known = typeof part === "string" ? sent.texts : sent.numbers;
      let entry = known.get(part);
      if (!held.has(entry?.number) && !media.has(entry?.number)) {
        const parts = new Set(), data = describe(parts);
        known.set(part, entry = { number: ++sent.serial, parts });
        media.set(entry.number, data);
      }
      uses.add(entry.number);
      for (const number of entry.parts) uses.add(number);
      return entry.number;
    };
    const lendWhole = (item, uses) => lend(item, uses, parts => {
      const body = typeof item === "string" ? item : thinned(item, parts, !sent.met.has(item));
      return [null, body, body === item && pictures.find(item) < BRIEFLY];
    });
    const thinned = (item, uses, fresh = true) => {
      let copy;
      for (const key of Array.isArray(item) ? item.keys() : Object.keys(item)) {
        const part = item[key];
        if (part === null || typeof part !== "object" || !pictures.isHeavy(part)) continue;
        const again = sent.numbers.has(part) || ports.has(part) || fresh && sent.met.has(part);
        const next = again ? BigInt(lendWhole(part, uses)) : pictures.isSolid(part) ? part : thinned(part, uses, fresh);
        if (!again) sent.met.add(part);
        if (next !== part) (copy ??= Array.isArray(item) ? item.slice() : { ...item })[key] = next;
      }
      return copy ?? item;
    };
    let late = false, ports = new Set();
    for (const id of now) {
      const old = sent.rows.get(id), step = graph.live.plan.get(id), wants = wantsOf(step, whole), sample = seen(step, samples.get(id), wants);
      const inputs = sample?.inputs ?? null, value = sample?.value ?? null, points = sample?.tracePoints;
      const { delayWindow, item, all, busy = works(step, sample) } = sample ?? {};
      const looks = pictures.shownIn(id), report = reportOf(step, sample), look = lookOf(step, sample), preview = look?.made ?? null;
      const error = step ? complaintOf(step, sample) : null, waits = !!(sample?.passing?.trouble || look?.waits);
      late ||= pictures.late(id) || !!look?.late || !!step && verdictsOf(step).some(({ verdict }) => verdict === "late") || busy && !step.storage && !step.def.background && !sample.job;
      if (old && old.looks.length === looks.list.length && old.looks.every((view, i) => view === looks.list[i]) &&
          old.delayWindow === delayWindow && old.points === points && old.wants === wants.size && old.busy === busy &&
          old.report === report && old.preview === preview && old.error === error && old.waits === waits && sameValue(old.item, item) && sameValue(old.inputs, inputs) &&
          sameValue(old.value, value) && sameValue(old.all, all)) {
        Object.assign(old, { inputs, value, all });
        continue;
      }
      const numbers = new Set(), groups = [inputs, value, all?.inputs, all?.outputs], parts = [inputs, value, all, report, preview];
      ports = new Set(groups.flatMap(group => Object.values(group ?? {})));
      const plain = pictures.isLight(report) && pictures.isLight(preview) && ports.values().every(pictures.isLight);
      const lent = (part, ...how) => lend(part, numbers, () => how);
      let read, pixels;
      const text = JSON.stringify(parts, plain ? undefined : function (key, item) {
        if (this === inputs || this === value || this === all?.inputs || this === all?.outputs) {
          const name = (this === inputs || this === all?.inputs ? "inputs." : "outputs.") + key;
          [read, pixels] = [wants.has(name), wants.has(name + " pixels")];
        } else if (this === parts && (item === report || item === preview)) [read, pixels] = [true, wants.has((item === report ? "report" : "preview") + " pixels")];
        if (this === value && read) item = cardTexture(id, item);
        if (typeof item === "string" && item.startsWith("\0")) return "\0" + item;
        item = lists.solid(item);
        const list = posted(item);
        if (list) {
          const before = this === inputs ? old?.inputs : this === value ? old?.value : null, ago = posted(before?.[key] ?? null)?.columns ?? [];
          return "\0{" + JSON.stringify({ ...list, columns: list.columns.map((column, i) => {
            if (column.desk && !read) return lent(lists.tokenOf(column), false, null);
            if (ago[i] && lists.same(column, ago[i]) && sent.numbers.has(ago[i])) sent.numbers.set(column, sent.numbers.get(ago[i]));
            return lend(column, numbers, parts => [false, Array.isArray(column) && !spelled.has(column) ? thinned(column, parts) : column]);
          }) }).slice(1);
        }
        if (key !== "" && item !== all && !groups.includes(item) && pictures.isHeavy(item)) {
          const { pieces } = written.get(item) ?? {};
          if (pieces) return "\0[" + pieces.map(piece => lent(piece, null, piece, false)) + "]";
          if (!inPieces(item)) return "\0" + lendWhole(item, numbers);
        }
        if (!bulk(item)) return item;
        const part = item.texture ? read ? looks.parts.get(item) ?? pictures.blank(item) : pictures.blank(item, UNREAD) : read ? item : buffers.get(item);
        return "\0" + lent(part, item.texture ? part : item, read, undefined, pixels);
      }).slice(0, -1) + "," + JSON.stringify([points, delayWindow, busy, item, error, waits]).slice(1);
      next.set(id, { inputs, value, points, delayWindow, wants: wants.size, busy, item, all, report, preview, error, waits, plain, text, media: [...numbers], looks: looks.list });
    }
    const blocks = [], counts = [];
    const contents = [], owed = new Set();
    each([...media], ([number, item]) => {
      const first = blocks.length;
      const data = mediaData(a => blocks.push(a) - 1 - first, ...item);
      if (!data[0]?.texture && data[3]) owed.add(number);
      counts.push([blocks.length - first, !!data[0]?.texture && !item[3]]);
      contents.push([number, data]);
    });
    const json = '{"rows":[' + Array.from(next, ([id, row]) =>
      "[" + JSON.stringify(id) + "," + row.text + "," + JSON.stringify(row.media) + "," + row.plain + "]").join() + "]," +
      JSON.stringify({
        media: contents, blocks: counts,
        tick: Math.max(0, state.tick), errors,
        sample: inspect ? wireValue(samples.get(inspect.node)?.value[inspect.port]) : undefined,
        flowing: steady ? undefined : flowing, late: late || owed.size > 0,
      }).slice(1);
    for (const [id, { plain, text, ...row }] of next) {
      if (row.media.some(number => owed.has(number))) sent.rows.delete(id);
      else sent.rows.set(id, row);
    }
    if (!steady) sent.flowing = flowing;
    return blocks.length ? { json, blocks } : json;
  }

  const unmet = new Set(), shown = { rows: new Map(), media: new Map(), lists: new Map(), displays: new Map(), parts: new Map(), counts: new Map(), dropped: [], serial: 0, pass: 0 };

  function release(used) {
    for (const part of used) {
      const entry = shown.counts.get(part);
      if (--entry.count) continue;
      shown.counts.delete(part);
      shown.parts.delete(entry.content);
      shown.dropped.push(part);
      release(entry.used);
    }
  }

  function forgetRows(plan) {
    for (const id of sent.rows.keys()) if (!plan.has(id)) sent.rows.delete(id);
    for (const id of pictures.rows.keys()) if (!plan.has(id)) pictures.leave(id);
    for (const id of shown.rows.keys()) if (!plan.has(id)) shown.rows.delete(id);
    for (const [id, { used }] of shown.displays) {
      if (plan.has(id)) continue;
      shown.displays.delete(id);
      release(used);
    }
  }

  function alike(a, b) {
    if (a === b) return true;
    if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
    for (const key in a) if (!alike(a[key], b[key])) return false;
    for (const key in b) if (!(key in a)) return false;
    return true;
  }

  const sharedRoots = new WeakMap(), LOOKS = ["style", "hover", "active", "armed", "image"];
  function shareRoot(root, sheet) {
    const was = sheet.before[sheet.roots.push(root) - 1];
    let known = sharedRoots.get(root);
    if (!known || root !== was && known.pass !== sheet.pass && !shown.counts.has(known.number)) {
      const used = [], part = (now, before, number) => {
        const found = before != null && alike(now, before) ? number : sheet.number(now);
        used.push(found);
        return found;
      };
      const element = (item, was, told) => {
        const copy = { ...item }, { image, canvas, children } = item;
        if (image?.pixels instanceof Print) copy.image = { ...image, pixels: part(image.pixels) };
        for (const key of LOOKS) if (copy[key] != null) copy[key] = part(copy[key], was?.[key], told?.[key]);
        if (canvas) copy.canvas = { ...canvas, commands: canvas.commands.map((command, i) => part(command, was?.canvas?.commands[i], told?.canvas?.commands[i])) };
        if (children) copy.children = children.map((child, i) => element(child, was?.children?.[i], told?.children?.[i]));
        return copy;
      };
      const copy = element(root, was, sharedRoots.get(was)?.copy);
      sharedRoots.set(root, known = { copy, number: sheet.number(copy, used), pass: sheet.pass });
    }
    sheet.used.push(known.number);
    return known.number;
  }

  function shareParts(widget, sheet) {
    const copy = { ...widget };
    if (widget.widget) copy.widget = shareParts(widget.widget, sheet);
    if (widget.children) copy.children = widget.children.map(child => shareParts(child, sheet));
    if (widget.root) copy.root = shareRoot(widget.root, sheet);
    return copy;
  }

  const mapped = (values, change) => Object.fromEntries(Object.entries(values).map(([key, value]) => [key, change(value, key)]));
  const record = value => value !== null && typeof value === "object" && Object.getPrototypeOf(value) === Object.prototype;
  function meet(own, settings, updates) {
    let lost = false;
    const carried = (old, was, now) => {
      if (sameValue(was, now)) return old;
      if (sameValue(old, was)) return now;
      const all = [old, was, now];
      if (all.every(Number.isFinite)) return old + now - was;
      if (all.every(Array.isArray) && all.every(list => list.length === now.length)) return now.map((value, i) => carried(old[i], was[i], value));
      if (all.every(record) && Object.keys(now).every(key => key in old && key in was)) return { ...old, ...mapped(now, (value, key) => carried(old[key], was[key], value)) };
      lost ||= typeof now === "object";
      return now;
    };
    for (const side of ["settings", "start"]) own[side] = Object.freeze({ ...own[side], ...mapped(updates, (value, key) => carried(own[side][key], settings[key], value)) });
    if (lost) Object.assign(own, { ...own.last, start: Object.freeze({ ...own.start, ...settings, ...updates }) });
  }

  const AGAIN = "$gemma.again", EDIT = "$gemma.edit", built = name => Object.hasOwn(toolkit.settingActions, name) && toolkit.settingActions[name];

  function act(step, name, values, tick, inputs) {
    const { id } = step;
    if (name === AGAIN && step.def.background) {
      background.again(id);
      return {};
    }
    const edit = name === EDIT, handler = edit ? toolkit.editSetting : built(name) || Object.hasOwn(step.def.actions, name) && step.def.actions[name];
    if (!handler) fail("action", "unknown action " + name);
    clocks.enter(Math.max(0, tick), graph.live.hz);
    const { begin, gesture, x, y, dx = 0, dy = 0 } = values ?? {};
    const came = () => bundler(step.def.names)(lists.view(localValues(inputs(), step.locals, step.wired), (value, key) => tabled(step.wants[key]) ? hand(step.wants[key], value) : lists.open(value)));
    const grip = JSON.stringify([id, name, values?.binding, values?.path, values?.data]);
    let own = grabbed.get(grip);
    if (begin || gesture !== "drag" || !own) {
      const start = { ...step.settings };
      if (!edit) for (const [key, value] of Object.entries(came())) if (step.wired.has(key) || !Object.hasOwn(start, key)) start[key] = value;
      own = { id, settings: step.settings, start: Object.freeze(start), from: { x, y }, dx, dy, touched: new Set() };
      if (gesture === "drag") grabbed.set(grip, own);
      else grabbed.delete(grip);
    }
    const { start, touched } = own;
    own.last = { dx, dy };
    const event = { ...values, config: step.settings, start, ...edit && { first: step.def.config[values.binding] } };
    if (!edit) {
      if (event.rules?.words) event.text = toolkit.editedWords(event);
      else if (event.rules && ["type", "drag"].includes(event.gesture)) event.value = toolkit.editedNumber(event);
      if (event.path !== undefined) event.path = toolkit.readPath(event.path).map(part => /^(0|[1-9]\d*)$/.test(part) ? Number(part) : part);
      Object.assign(event, { from: own.from, dx: dx - own.dx, dy: dy - own.dy });
      Object.assign(event, toolkit.hand(event));
      Object.assign(event, { connected: step.def.connected, names: step.def.names });
    }
    Object.values(event).forEach(freezeTree);
    let present;
    if (!edit) Object.defineProperty(event, "inputs", { get: () => present ??= came(), enumerable: true });
    const updates = mapRecord(handler(Object.freeze(event)), "action", snapshot);
    if (!edit && (Object.keys(updates).length || !event.dx && !event.dy)) for (const key of touched) if (!Object.hasOwn(updates, key)) updates[key] = own.settings[key];
    const [, seen] = parted(updates, step.def.view);
    step.def.sees({ ...step.def.look, ...seen });
    for (const [key, value] of Object.entries(updates)) {
      if (!Object.hasOwn(step.settings,key)) fail("action","unknown setting " + key);
      if (step.wired.has(key) && Object.hasOwn(step.locals,key) || sameValue(value, step.settings[key])) delete updates[key];
      else touched.add(key);
    }
    for (const other of grabbed.values()) if (other !== own && other.id === id) meet(other, step.settings, updates);
    return updates;
  }

  function settingsFor({ def, settings }, value, tick) {
    if (!def.settingsFor) return {};
    clocks.enter(Math.max(0, tick), graph.live.hz);
    const found = mapRecord(def.settingsFor(freezeTree({ value })) ?? {}, "settingsFor", snapshot);
    for (const key in found) if (!Object.hasOwn(settings, key)) fail("settingsFor", "unknown setting " + key);
    return found;
  }

  const BRIEF = 50;
  let held, foresees;
  function steer(id, { begin, steps }, tick) {
    const { cache } = shown.rows.get(id) ?? {};
    if (begin) {
      letGo();
      [held, foresees] = [graph.live.plan.get(id), true];
    }
    if (held?.id !== id || !cache) fail(id, "no sample to draw the control from");
    for (const [name, event] of steps)
      held = withSettings(held, name === null ? event : act(held, name, event, tick, () => cache.inputs));
    const inputs = Object.freeze(localValues(cache.inputs, held.locals, held.wired));
    return { step: held, cache: Object.freeze({ ...cache, inputs }) };
  }

  function foresee({ step, cache }, tick) {
    if (!foresees || !step.alone || step.run === graph.live.plan.get(step.id)?.run || cache.all || cache.error || JSON.stringify(step.outputs).includes('"sound"') ||
        pictures.isCarrier(step)) return { step, cache };
    const draft = {};
    enter(step, undefined, {});
    clocks.enter(tick, graph.live.hz);
    try {
      const value = Object.freeze(watch.limit(() => step.alone(cache.inputs, null, null, draft), BRIEF, lists.settle));
      return { step, cache: Object.freeze({ ...cache, value, report: draft.told }) };
    } catch (error) {
      foresees = error?.code !== "ERR_SCRIPT_EXECUTION_TIMEOUT";
      lists.settle();
      return { step, cache };
    } finally {
      clocks.leave();
      leave(null);
    }
  }

  function withSettings(step, updates) {
    if (Object.entries(updates).every(([key, value]) => sameValue(step.settings[key], value))) return step;
    const { id, kind, entry } = step, spec = entry.interface, [plain, look] = parted({ ...step.settings, ...updates }, step.def.view);
    if (!Object.keys(parted(updates, step.def.view)[0]).length) return regard({ ...step }, look);
    const names = new Set(step.def.connected), saved = {};
    for (const [key, { members, stays }] of Object.entries(spec.variadic)) {
      for (const name of members) names.add(name);
      if (!stays) continue;
      const ids = members.map(name => Number(name.slice(key.length)));
      saved[key] = { members: ids, next: Math.max(-1, ...ids) + 1 };
    }
    const { config, locals, inputs, roles, unused } = resolveInputs(kind, plain, [...names], saved);
    if (!sameValue(Object.keys(inputs).sort(), Object.keys(spec.inputs).sort())) fail(id, "the setting changes its ports");
    const next = { ...entry, look, interface: { ...spec, config, locals, roles, unused } };
    return buildPlan([id], [next], { plan: new Map([[id, step]]) }).get(id);
  }

  const showsClock = () => graph.live.plan.values().some(step => step.clockTick !== undefined);

  function joined(text) {
    if (!shown.lists.has(text)) {
      const read = JSON.parse(text), numbers = read.columns ?? read, parts = numbers.map(number => shown.media.get(number));
      shown.lists.set(text, [numbers, read.columns ? unposted({ ...read, columns: parts }) : Object.freeze(lists.mark([].concat(...parts)))]);
    }
    return shown.lists.get(text)[1];
  }

  function stays(now, was) {
    if (now === was || !now || !was || typeof now !== "object" || typeof was !== "object" || Object.isFrozen(now)) return now;
    const kind = Object.getPrototypeOf(now), before = Object.keys(was);
    if (kind !== Object.getPrototypeOf(was) || kind !== Object.prototype && kind !== Array.prototype) return now;
    let same = true, count = 0;
    for (const key of Object.keys(now)) {
      const item = now[key] = stays(now[key], was[key]);
      if (key !== before[count++] || item !== was[key]) same = false;
    }
    return same && count === before.length ? was : now;
  }

  const lentPart = number => shown.media.get(Number(number));

  function paintSnapshot({fresh, whole, tick, playhead, visible, rows, media, motion, windows, held, popup, faces, ahead}, blocks) {
    if (fresh) {
      for (const key of ["rows", "media", "lists", "displays", "parts", "counts"]) shown[key].clear();
      shown.dropped = [];
    }
    for (const [number, [handle, data, height, rgba], first] of media) {
      const bytes = s => blocks[first + s], unread = height === UNREAD, lacks = (path, item) => {
        if (unread) pictures.want(item);
        if (rgba || unread) throw pictures.card.trouble("late");
        fail(path, height);
      };
      const floats = s => new Float32Array(bytes(s).buffer);
      if (handle === null) {
        shown.media.set(number, data === null ? freezeTree(height) : settle(deserialize(bytes(data)), lentPart));
        continue;
      }
      if (handle === false) {
        shown.media.set(number, data === null ? { desk: true, read() { lacks("points", this); } }
          : height ? settleAll(deserialize(bytes(data)), lentPart) : new Float64Array(bytes(data).buffer));
        continue;
      }
      if (handle.texture) {
        const [width, high, format, s] = data ?? [], samples = data && first !== null ? pictures.samplesOf(format, bytes(s)) : null;
        if (shown.media.has(number)) {
          buffers.get(shown.media.get(number)).view.data = samples;
          continue;
        }
        const view = data && { width, height: high, format, number, data: samples };
        handle.resourceId = -number;
        buffers.set(handle, new pictures.Seen(view, unread ? null : height, rgba, unread));
      } else buffers.set(handle, data === null ? new Undrawn(() => lacks("mesh", handle), 0)
        : handle.mesh ? Object.fromEntries(Object.entries(data).map(([k,v]) => [k,floats(v)])) : floats(data));
      shown.media.set(number, freezeTree(handle));
    }
    for (const [id, [inputs, value, all, report, preview, tracePoints, delayWindow, busy, item, error, waits], numbers, plain] of rows) {
      const revive = item => {
        if (typeof item === "string") return !item.startsWith("\0") ? item
          : item[1] === "\0" ? item.slice(1) : item[1] === "[" || item[1] === "{" ? joined(item.slice(1))
          : shown.media.get(Number(item.slice(1)));
        if (Array.isArray(item)) return lists.mark(item.map(revive));
        return item && typeof item === "object" ? Object.fromEntries(Object.entries(item).map(([k,v]) => [k,revive(v)])) : item;
      };
      const read = plain ? item => item : revive;
      const ports = group => plain || !group ? group : Object.fromEntries(Object.entries(revive(group)).map(([port, item]) => [port, pictures.comes(item) ? null : item]));
      const whole = item => {
        let comes = false;
        pictures.find(item, part => { comes ||= pictures.comes(part); });
        return comes ? null : item;
      };
      const last = shown.rows.get(id)?.cache ?? {}, told = { inputs: ports(inputs), value: ports(value), all: all ? read(all) : undefined, report: read(report), preview: whole(read(preview)) };
      for (const key in told) told[key] = stays(told[key], last[key]);
      shown.rows.set(id, {
        cache: inputs && freezeTree({ ...told, tracePoints: tracePoints ?? undefined, delayWindow, busy, item: item ?? undefined, error, waits }),
        media: numbers,
      });
    }
    if (rows.length && shown.media.size) {
      const used = new Set();
      for (const row of shown.rows.values()) for (const number of row.media) used.add(number);
      for (const number of shown.media.keys()) if (!used.has(number)) shown.media.delete(number);
      for (const [key, [numbers]] of shown.lists) if (!numbers.every(number => used.has(number))) shown.lists.delete(key);
    }
    const cursor = Math.max(tick, Simulation.tickAt(playhead ?? 0, graph.live.hz)) / graph.live.hz;
    const steered = ahead && foresee(watch.limit(() => steer(visible[0], ahead, tick)), tick);
    const staged = new Map(), painted = [];
    const now = clocks.wall();
    let animate = false, transitioning = false, settling = false, waits = false;
    const asks = [], pass = ++shown.pass, number = (data, used = []) => {
      const content = data instanceof Print ? data : JSON.stringify(data), known = shown.parts.get(content) ?? staged.get(content)?.number;
      if (known !== undefined) return known;
      staged.set(content, { number: ++shown.serial, used });
      return shown.serial;
    };
    each(visible, id => {
      const pulled = ahead !== undefined || held.includes(id), opened = popup?.node === id ? popup.key : null;
      const { step, cache } = steered ?? { step: graph.live.plan.get(id), cache: shown.rows.get(id)?.cache };
      const old = shown.displays.get(id), asked = faces?.[id];
      const points = cache?.tracePoints;
      if (points?.length > 1 && scrolls(points, cursor)) animate = true;
      if (old && !old.moving && old.step === step && old.settings === step.settings && old.cache === cache && old.toolkit === toolkit && sameValue(old.windows, windows) && old.pulled === pulled && old.opened === opened && sameValue(old.asked, asked) &&
          old.timeout === step.displayTimeout && !(old.until <= now)) {
        settling ||= old.until !== undefined;
        return;
      }
      const start = probe.on ? probe.now() : 0;
      const frame = { now, moving: false, still: motion === false, beside: {}, ...old?.step.kind === step.kind && { tracks: old.tracks, view: old.view, beside: { faces: asked && old.beside.faces, lines: step.doors.length ? old.beside.lines : undefined } } };
      const lacking = pictures.missing.length;
      pictures.asked.clear();
      unmet.clear();
      const display = describe(step, cache, tick, cursor, frame, windows, pulled, opened, asked), names = asksOf(id, cache), unread = names.some(name => !name.endsWith(" pixels"));
      if (names.length) asks.push([id, names]);
      waits ||= unread;
      if (unread || pictures.missing.length > lacking || frame.late && old) {
        step.layout = undefined;
        return;
      }
      const moving = frame.moving && display.error === undefined;
      transitioning ||= moving;
      settling ||= frame.until !== undefined;
      if (step.layout?.animation || step.displayTimeout?.waiting) animate = true;
      const sheet = { pass, number, used: [], roots: [], before: old?.roots ?? [] };
      const text = JSON.stringify(editorUi && !whole
        ? {
          ...display, widgets: display.widgets.map(widget => shareParts(widget, sheet)),
          popup: display.popup?.surface ? { ...display.popup, surface: shareParts(display.popup.surface, sheet) } : display.popup,
          faces: display.faces?.map(face => ({ ...face, widget: shareParts(face.widget, sheet) })),
          lines: display.lines?.map(line => ({ ...line, widget: shareParts(line.widget, sheet) })),
        } : display);
      painted.push([id, {
        step, settings: step.settings, cache, toolkit, windows, pulled, opened, asked, timeout: step.displayTimeout, text, used: sheet.used, roots: sheet.roots,
        tracks: frame.tracks, view: frame.view, beside: frame.beside, until: frame.until,
        moving: moving || display.error !== undefined || step.clockTick !== undefined || !!step.layout?.animation || !!step.layout?.traced,
      }]);
      if (probe.on) probe.add("display", id, start);
    });
    for (const [content, { number, used }] of staged) {
      shown.parts.set(content, number);
      shown.counts.set(number, { content, used, count: 0 });
      for (const part of used) shown.counts.get(part).count++;
    }
    const changed = [], replaced = [];
    for (const [id, next] of painted) {
      const old = shown.displays.get(id);
      shown.displays.set(id, next);
      if (old?.text === next.text) continue;
      const { used } = next, was = old?.used ?? [];
      used.forEach((number, i) => { if (number !== was[i]) shown.counts.get(number).count++; });
      was.forEach((number, i) => { if (number !== used[i]) replaced.push(number); });
      changed.push(JSON.stringify(id) + ":" + next.text);
    }
    release(replaced);
    const parts = [], prints = [], contents = [];
    for (const [content, { number }] of staged) {
      if (typeof content === "string") parts.push("[" + number + "," + content + "]");
      else {
        prints.push([number, content.number]);
        if (content.number === undefined) contents.push(content.bytes);
      }
    }
    const { dropped } = shown;
    shown.dropped = [];
    const json = '{"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":' + JSON.stringify(prints) + ',"dropped":' + JSON.stringify(dropped) + ',"missing":' + JSON.stringify([...new Set(pictures.missing.splice(0))]) + ',"asks":' + JSON.stringify(asks) + ',"waits":' + waits +
      ',"animate":' + animate + ',"transitioning":' + transitioning + ',"settling":' + settling + ',"awake":' + showsClock() + "}";
    return contents.length ? { json, blocks: contents } : json;
  }

  function apart(frame, side, make) {
    if (!frame) return make();
    const { now, still, beside } = frame;
    motionFrame = beside[side] = { now, still, moving: false, tracks: beside[side]?.tracks };
    try { return make(); } finally {
      frame.moving ||= motionFrame.moving;
      if (motionFrame.until !== undefined) frame.until = Math.min(frame.until ?? Infinity, motionFrame.until);
      motionFrame = frame;
    }
  }

  function asksOf(id, cache) {
    const names = new Set(unmet), { inputs, value, all, report, preview } = cache ?? {}, { asked } = pictures;
    const search = (name, part) => pictures.find(part ?? null, handle => {
      if (asked.has(handle)) names.add(name);
      if (asked.get(handle)) names.add(name + " pixels");
    });
    for (const [side, ports, every] of asked.size ? [["inputs.", inputs, all?.inputs], ["outputs.", value, all?.outputs]] : []) {
      for (const key in ports) search(side + key, [ports[key], every?.[key]]);
    }
    if (asked.size) search("report", report), search("preview", preview);
    return [...names];
  }

  const unknown = new Proxy({}, { get(_, key) { if (typeof key === "string") fail("display", "unknown output " + key); } });
  function given(outputs, read) {
    const all = Object.create(unknown);
    for (const key of Object.keys(outputs)) Object.defineProperty(all, key, { enumerable: true, get: () => read(key) });
    return Object.freeze(all);
  }

  function describe(step, cache, tick = Math.max(0, graph.live.state.tick), cursor = tick / graph.live.hz, frame, windows, pulled = false, opened = null, asked) {
    if (!step) fail("display", "unknown node");
    const { settings: config, shapes, outputs, bindings } = step;
    const kindOf = key => ruleFor(step.def, key, step.variadic)?.kind ?? step.wants[key];
    const display = step.def.display ?? (context => toolkit.defaultDisplay(context, kindOf, sentence));
    const busy = cache?.busy ?? works(step, cache);
    const facts = {
      busy, item: cache?.all?.at ?? cache?.item?.[0]?.[0] ?? 0, report: cache?.report ?? reportOf(step, cache), preview: cache?.preview ?? null, error: reason(cache?.error ?? faultOf(step.id)), waits: cache?.waits ?? !!cache?.passing?.trouble,
      windows: { monitors: windows?.monitors ?? [], open: windows?.open[step.id] ?? null }, pulled, opened,
    };
    const popup = opened === null ? undefined : { name: opened };
    const input = name => cache?.inputs[name] ?? null;
    const result = (name) => cache?.value?.[name] ?? null;
    const whole = (side, name) => cache?.all?.[side][name] ?? (cache?.item ? [] : [side === "inputs" ? input(name) : result(name)]);
    const { displayTimeout } = step;
    if (displayTimeout) {
      displayTimeout.cache ??= cache;
      displayTimeout.waiting = displayTimeout.cache !== cache && displayTimeout.wait < Infinity;
      if (!displayTimeout.waiting || clocks.wall() < displayTimeout.until) {
        step.clockTick = undefined;
        return { widgets: [], popup, error: displayTimeout.error, busy: busy || undefined };
      }
      retry(step, "displayTimeout");
    }
    motionFrame = frame;
    mediaErrors = step.layout?.mediaErrors ?? new Set();
    let { clockTick } = step;
    enter(step, undefined, { display: true, cache });
    clocks.enter(tick, graph.live.hz);
    try {
      const window = cache?.delayWindow;
      if (!step.layout || step.layout.moving || !sameValue(step.layout.asked, asked) || step.layout.until <= frame?.now || cache?.tracePoints || step.layout.traced || step.layout.animation ||
          (clockTick !== undefined && clockTick !== tick) ||
          (step.layout.tracksDelay && !sameValue(step.layout.window, window)) ||
          Object.entries(step.layout.facts).some(([key, value]) => !sameValue(facts[key], value)) ||
          step.layout.reads.some(([key, value]) => !sameValue(input(key), value)) ||
          step.layout.results.some(([key, value]) => !sameValue(result(key), value)) ||
          step.layout.wholes.some(([side, key, value]) => !sameValue(whole(side, key), value))) {
        const reads = new Map(), results = new Map(), wholes = [];
        const one = key => {
          const value = result(key);
          results.set(key, value);
          return value?.texture ? cardTexture(step.id, value) : hand(step.outputs[key], value);
        };
        const everyItem = (side, key) => {
          if (cache?.item && !cache.all?.[side][key]) unmet.add(`${side}.${key} all`);
          const value = whole(side, key);
          wholes.push([side, key, value]);
          return lists.lend(value);
        };
        const ports = Object.fromEntries(
          bindings.map(([key, source]) => [
            key,
            Object.freeze({
              name: key,
              connected: !!source,
              label: step.labels[key],
              shape: shapes[key],
              get value() {
                const value = input(key);
                reads.set(key, value);
                return hand(step.wants[key], value);
              },
              get all() { return everyItem("inputs", key); },
            }),
          ]),
        );
        clockTick = undefined;
        mediaErrors = new Set();
        let tracksDelay = false, animation, surface;
        const told = {};
        const context = Object.freeze({
          config, ports: bundler(step.def.names)(Object.freeze(ports)), outputs: given(outputs, one), allOutputs: given(outputs, key => everyItem("outputs", key)),
          get busy() { return told.busy = facts.busy; },
          get item() { return told.item = facts.item; },
          get report() { return told.report = facts.report; },
          get preview() { return told.preview = facts.preview; },
          get error() { return told.error = facts.error; },
          get windows() { return told.windows = facts.windows; },
          keep(view, fits) {
            told.pulled = pulled;
            const old = frame?.view, kept = pulled && old !== undefined && fits(old) ? old : view;
            if (frame) frame.view = kept;
            return kept;
          },
          open(name, build) {
            told.opened = opened;
            if (name === opened) surface = snapshot(build(), "display");
            return { type: "open", name };
          },
          delayCycle(seconds) {
            if (!(seconds > 0 && Number.isFinite(seconds))) fail("delayCycle", "expected a positive period");
            tracksDelay = true;
            if (!window) return null;
            const prior = step.layout?.animation;
            const start = prior && prior.start <= window.start && window.start < prior.end
              ? prior.start : window.start;
            const elapsed = Math.max(0, cursor - start);
            const cycles = Math.ceil((window.until - start) / seconds - 1e-10);
            const remaining = cycles * seconds - elapsed;
            if (remaining < 1e-9) return null;
            animation = { start, end: start + cycles * seconds };
            return { elapsed, remaining };
          },
          trace: cache?.tracePoints ? freezeTree({points:cache.tracePoints, now:cursor, span:TRACE_SECONDS}) : null,
        });
        cardError = () => context.busy ? null : context.error;
        cardWaits = () => (told.waits = facts.waits) ? pictures.card.trouble("late").message : null;
        const raw = display(context);
        if (!Array.isArray(raw)) fail("display", "expected an array of widgets");
        const expanded = widgets => widgets.map(widget => toolkit.expand(widget, context, sentence));
        const grown = expanded(raw), widgets = snapshot(toolkit.compose(grown, context), "display");
        if (!lists.settle(step)) fail("display", "the face of a node must not change a list that it shows. Change a copy, such as [...list]");
        const anchors = { input: new Set(), output: new Set() };
        const sides = { input: { ...shapes, ...step.variadic }, output: outputs };
        function anchor(side, key) {
          if (typeof key !== "string" || !Object.hasOwn(sides[side], key)) fail("display", "unknown " + side + " " + key);
          if (anchors[side].has(key)) fail("display", "duplicate " + side + " anchor " + key);
          anchors[side].add(key);
        }
        const previews = { input: new Map(), output: new Map() };
        const editors = new Map();
        function collectAnchor(location) {
          if (!("input" in location || "output" in location))
            fail("ports", "expected an input or output");
          if ("input" in location) anchor("input", location.input);
          if ("output" in location) anchor("output", location.output);
          if ("at" in location && !(Number.isFinite(location.at) && location.at >= 0 && location.at <= 1))
            fail("ports", "expected a position from 0 to 1");
        }
        function place(slot, ends) {
          if (slot.element) (slot.element.anchors ??= []).push(ends);
          else {
            const {list, index} = slot;
            list[index] = ui.ports(list[index], ends);
          }
        }
        const ids = new Set();
        let elements = 0;
        function bind(binding, element) {
          if (!Object.hasOwn(config, binding)) fail("surface", "unknown setting " + binding);
          if (Object.hasOwn(step.locals, binding) && !editors.has(binding)) editors.set(binding, { element });
        }
        function collectElement(element, depth = 0) {
          if (depth > 32 || ++elements > 4096) fail("surface", "element limit exceeded");
          plain(element, "surface element");
          if (element.id !== undefined) {
            if (typeof element.id !== "string" || !element.id.trim()) fail("surface", "expected an element id");
            if (ids.has(element.id)) fail("surface", "duplicate element id " + element.id);
            ids.add(element.id);
          }
          for (const location of element.anchors ?? []) collectAnchor(location);
          if (element.press && element.drag) fail("surface", "choose a press or a drag handler");
          if (element.rightPress) {
            const { type, name } = element.rightPress;
            if (type !== "action" || !Object.hasOwn(step.def.actions, name))
              fail("surface", "unknown right press action " + name);
          }
          const action = element.press ?? element.drag;
          if (action) {
            const {type, binding, name, data} = action;
            if (type === "open") {
              if (Object.hasOwn(config, name)) bind(name, element);
            } else if (type === "remove") {
              if (!Object.values(step.variadic).some(({ stays, members }) => stays && members.includes(action.input)))
                fail("surface", action.input + " is not a row of a list");
            } else if (type === "action" && built(name)) bind(data.binding, element);
            else if (type === "action" && name === AGAIN) {
              if (!step.def.background) fail("surface", "only an async execute can run again");
            } else if (type === "action") {
              if (!Object.hasOwn(step.def.actions, name)) fail("surface", "unknown action " + name);
            } else {
              bind(binding, element);
              const value = config[binding];
              if (type === "channel" && value !== null && typeof value !== "string") fail("surface", "expected a channel");
              if (["hold","flip","flick"].includes(type) && typeof value !== "boolean")
                fail("surface","expected a boolean setting");
              if (["file", "folder", "target", "device", "learn", "window"].includes(type) && typeof value !== "string")
                fail("surface","expected a string setting");
              if (["slide","scrub"].includes(type) && !Number.isFinite(value))
                fail("surface","expected a number setting");
              if (!!element.drag !== ["slide","scrub","flick"].includes(type))
                fail("surface","action does not match gesture");
            }
          }
          if (element.edit) {
            const { binding, action } = element.edit;
            if (element.press || element.drag) fail("surface", "choose a press, a drag or typing");
            bind(binding, element);
            if (action !== undefined && !Object.hasOwn(step.def.actions, action)) fail("surface", "unknown action " + action);
            element.edit = toolkit.openEdit(element.edit, config);
          }
          for (const child of element.children ?? []) collectElement(child, depth + 1);
        }
        function collect(list, explicit = false) {
          if (!Array.isArray(list)) fail("display", "expected an array of widgets");
          for (const [index, widget] of list.entries()) {
            plain(widget, "widget");
            if (widget.type === "ports") {
              widget.ends.forEach(collectAnchor);
              if (widget.ends.every(ends => ends.input === undefined) && widget.widget.binding &&
                  Object.hasOwn(step.locals, widget.widget.binding))
                editors.set(widget.widget.binding, { list, index });
              collect([widget.widget], true);
              continue;
            }
            if (widget.children) collect(widget.children);
            if (widget.type === "surface") collectElement(widget.root);
            if (!explicit && widget.binding && Object.hasOwn(step.locals, widget.binding) && !editors.has(widget.binding))
              editors.set(widget.binding, { list, index });
            if ("binding" in widget && !Object.hasOwn(config, widget.binding)) {
              fail("display", "unknown setting " + widget.binding);
            }
            if (widget.action !== undefined && !Object.hasOwn(step.def.actions, widget.action)) fail("display", "unknown action " + widget.action);
            if (widget.type === "textLine") {
              if (typeof config[widget.binding] !== "string") fail("textLine", "expected a string setting");
              if (widget.press) collectElement({ press: widget.press });
            }
            if (widget.type === "textEditor") {
              if (typeof config[widget.binding] !== "string")
                fail("textEditor", "expected a string setting");
              if (!["text", "javascript", "json", "wgsl"].includes(widget.language ?? "text"))
                fail("textEditor", "expected text, javascript, json or wgsl");
            }
            if (widget.source) {
              const { kind, key } = widget.source;
              const fields = kind === "input" ? shapes : outputs;
              if (!Object.hasOwn(fields, key)) fail("display", "unknown " + kind + " " + key);
              if (!explicit) previews[kind].set(key, previews[kind].has(key) ? null : { list, index });
            }
          }
        }
        collect(widgets);
        if (surface) collectElement(surface.root);
        for (const [key, slot] of editors) {
          const {list, index} = slot;
          if (anchors.input.has(key)) continue;
          if (list?.[index].type === "ports") list[index].ends[0].input = key;
          else {
            const ends = { input: key };
            if (Object.hasOwn(outputs, key) && !anchors.output.has(key) && !previews.output.has(key)) {
              ends.output = key;
              anchors.output.add(key);
            }
            place(slot, ends);
          }
          anchors.input.add(key);
        }
        for (const [side, candidates] of Object.entries(previews)) {
          for (const [key, slot] of candidates) {
            if (!slot || anchors[side].has(key)) continue;
            place(slot, { [side]: key });
            anchors[side].add(key);
          }
        }
        const free = port => !anchors.input.has(port), row = port => ui.ports(ui.readout({ input: port }), { input: port });
        const groups = Object.entries(step.variadic).map(([prefix, { members }]) => [
          ...members.filter(free).map(name => row(name)), ...(free(prefix) ? [toolkit.instruments.addInput(prefix)] : [])]);
        const rest = expanded(groups.filter(lines => lines.length).map(lines => ui.column(lines)));
        widgets.push(...toolkit.compose(rest, context, widgets));
        grown.push(...rest);
        const parts = editorUi ? toolkit.partsOf(widgets, { config, labels: step.labels, groups: step.variadic, words: sentence, several: Object.keys(outputs).length > 1,
          out: key => printLabels(step.def.labels({ config, connected: step.def.connected }).outputs, outputs)[key] }) : undefined;
        const openEdits = element => {
          if (element.edit) element.edit = toolkit.openEdit(element.edit, config);
          element.children?.forEach(openEdits);
        };
        const open = widget => {
          if (widget.root) openEdits(widget.root);
          if (widget.widget) open(widget.widget);
          widget.children?.forEach(open);
        };
        const own = surface, faces = asked && apart(frame, "faces", () => asked.flatMap(ask => {
          const part = parts.find(({ key }) => key === ask.key);
          if (!part) return [];
          const { widget, least } = toolkit.alone(toolkit.within(grown, part.path), ask.room, context), copy = snapshot(widget, "display");
          open(copy);
          return [{ ...ask, least, widget: copy }];
        }));
        const lines = editorUi && step.doors.length ? apart(frame, "lines", () => step.doors.flatMap(port => {
          if (!Object.hasOwn(shapes, port)) return [];
          const copy = snapshot(toolkit.line(grown, port, context, kindOf, sentence), "display");
          open(copy);
          return [{ port, widget: copy }];
        })) : undefined;
        if (!own && surface) collectElement(surface.root);
        if (faces || lines) lists.settle(step);
        step.layout = { widgets, surface: own ?? surface, parts, asked, faces, lines, mediaErrors, facts: told, moving: frame?.moving, until: frame?.until, traced: scrolls(cache?.tracePoints, cursor), tracksDelay, window, animation, reads: [...reads], results: [...results], wholes };
      } else if (frame) frame.until = step.layout.until;
      const driven = Object.create(null);
      for (const key of Object.keys(step.locals)) {
        if (step.wired.has(key) && Object.hasOwn(config, key)) {
          const current = input(key);
          driven[key] = buffers.has(current) ? wireValue(current) : lists.open(current);
        }
      }
      step.listed ??= [shapes, outputs].map(ports => Object.keys(ports).filter(key => isList(ports[key])));
      const counts = [input, result].map((read, side) =>
        Object.fromEntries(step.listed[side].map(key => [key, read(key)?.length]).filter(([, count]) => count !== undefined)));
      const data = { driven, counts };
      const read = ({ kind, key }) => {
        const value = kind === "input" ? input(key) : result(key);
        return lists.isPacked(value) && value.length > 12 ? plural(value.length, "item") : lists.open(value);
      };
      const shape = ({ kind, key }) => (kind === "input" ? shapes : outputs)[key];
      const env = { config, read, shape, ...data };
      const widgets = editorUi ? step.layout.widgets.map((widget, i) => toolkit.lower(widget, env, String(i))) : step.layout.widgets;
      if (popup) popup.surface = step.layout.surface;
      const { parts, faces, lines } = step.layout;
      const lowered = faces && apart(frame, "faces", () => faces.map(face => ({ ...face, widget: toolkit.lower(face.widget, env, "~" + face.key) })));
      const rows = lines && apart(frame, "lines", () => lines.map(({ port, widget }) => ({ port, widget: toolkit.lower(widget, env, "=" + port) })));
      return { widgets, popup, parts, faces: lowered, lines: rows, ...data, item: cache?.item, media_error: [...mediaErrors].join("\n\n") || undefined, busy: busy || undefined };
    } catch (error) {
      lists.settle();
      const late = error?.passing === "late";
      if (frame) frame.late = late;
      return { widgets: [], popup, item: cache?.item, error: late ? undefined : trace(error),
        media_error: [...mediaErrors].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = mediaErrors = cardError = cardWaits = undefined;
      step.clockTick = clocks.leave() ? tick : clockTick;
      leave(null);
    }
  }

  return {
    grabbedStarts, letGo, locate, portCap, installUi, mediaError, nodeError, nodeWaits, checked, drawPictures, previewSnapshot, forgetRows, act, settingsFor, paintSnapshot, describe,
  };
};
