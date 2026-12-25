export default ({
  rows: makeRows, simulation: makeScheduler, io: makeIO, background: makeBackground, items: makeItems, pictures: makePictures,
  sound: makeSound, helper: makeHelper, film: makeFilm, live: makeLive, saver: makeSaver, doors: makeDoors, pages: makePages, cameras: makeCameras, programs, toolkit: shippedToolkit, toolkitText, lists, watch, api, serialize, deserialize, defaultHz, probe, clocks, sharing, sheet, explain, graphics, Retold, Refused, seconds, resolve, disk, spawn,
}) => {
  const { inWords, isList, light, literal, mesh, mustMatch, plural, struct, tuple, ui } = api;
  const { LONG, freezeTree } = lists;
  const definitions = new Map();
  let lastDefinition;
  let toolkit, editorUi = false;
  let motionFrame;
  let mediaErrors, cardError;
  let grabbed;
  Object.defineProperty(globalThis, Symbol.for("gemma.ui"), {get: () => toolkit});

  class Undrawn {
    #make;
    #maker;
    #layered;
    #expired;
    #outlives;
    constructor(make, size, samples = null, remote = null, outlives) {
      this.#make = make;
      this.#outlives = outlives;
      this.remote = remote;
      this.size = size;
      this.samples = samples;
      if (make && watch.node?.raw) this.#maker = watch.node;
    }
    get layered() {
      return this.#layered ??= !this.#outlives && !!this.#maker?.raw.some(value => !pictures.isPlain(value));
    }
    get origin() { return this.#maker?.raw; }
    #run(work) {
      const frame = this.#maker, maker = live.plan.get(frame?.id), expired = this.#expired ?? (this.#outlives ? null : maker?.timeout?.error);
      if (expired) throw new Retold(expired);
      const reader = watch.node, own = frame && (reader?.id !== frame.id || reader.display), shut = reader?.shut;
      if (reader) reader.shut = false;
      const clock = own && (frame.step.media.last === frame ? moment : frame.clock);
      if (own) enter(frame.step, frame.raw, { data: this, clock });
      const start = probe.on ? probe.now() : 0;
      try {
        const result = own ? clocks.within(clock, work, () => { frame.step.media.timed = true; }) : work();
        if (own) finished++;
        return result;
      } finally {
        if (own) leave(reader);
        if (reader) reader.shut = shut;
        if (probe.on && maker && maker.id !== reader?.id) probe.add("execute", maker.id, start);
      }
    }
    read() {
      if (!this.samples) {
        this.samples = this.#run(this.#make);
        this.#make = this.#maker = null;
        pictures.grow(this.size);
      }
      return this.samples;
    }
    keep() {
      if (this.remote) {
        this.#run(() => this.remote.keep());
        this.#maker = null;
        return;
      }
      if (this.#outlives) {
        pictures.hold(this.#outlives(), true);
        this.#maker = null;
      }
      if (this.layered) this.read();
    }
    glance(...view) {
      return this.#run(() => this.remote.glance(...view));
    }
    send() {
      return !!this.remote && this.#run(() => this.remote.send());
    }
    turned(format) {
      return !this.samples && this.remote ? this.#run(() => this.remote.read(format)) : undefined;
    }
    expire(error) { this.#expired = error; }
    failure() {
      try {
        this.read();
        return null;
      } catch (error) {
        if (!this.#maker) throw error;
        return trace(error);
      }
    }
  }

  let finished = 0, now = 0, moment;
  function enter(step, raw, { clock, data, display = false, cache, draft, look }) {
    watch.node = { step, id: step.id, raw, clock, data, display, shut: display, cache, draft, look, start: now || clocks.wall(), inner: 0 };
    now = 0;
    watch.beat(2 * step.index + (display ? 2 : 1));
  }

  function leave(outer) {
    if (outer) outer.inner += clocks.wall() - watch.node.start;
    watch.node = outer;
    if (!outer) watch.beat(0);
  }

  watch.again = () => {
    clocks.leave();
    watch.node = null;
    lists.settle();
  };

  function each(items, visit) {
    const { budget } = watch, slice = budget / 8;
    let i = 0;
    if (!watch.limited) {
      for (; i < items.length; i++) visit(items[i]);
      return false;
    }
    const batch = () => {
      const start = now = clocks.wall();
      do {
        visit(items[i]);
        now = clocks.wall();
      } while (++i < items.length && now - start < slice);
    };
    let seen, last = -1;
    while (i < items.length) {
      try {
        watch.limit(batch, Math.ceil(budget + slice));
        now = 0;
      } catch (error) {
        now = 0;
        if (error?.code !== "ERR_SCRIPT_EXECUTION_TIMEOUT") throw error;
        if (i !== last) [seen, last] = [new Set(), i];
        overtime(error, seen);
      }
    }
    return last >= 0;
  }

  function overtime(error, seen) {
    const frame = watch.node, timed = clocks.leave();
    watch.node = null;
    lists.settle();
    const { data, look } = frame ?? {}, progress = data ?? finished;
    const guilty = frame && clocks.wall() - frame.start - frame.inner - watch.starved >= 0.9 * watch.budget;
    if (!guilty && !seen.has(progress)) {
      seen.add(progress);
      if (data) try { each([data], data => data.read()); } catch {}
      return;
    }
    const step = live.plan.get(frame?.id);
    if (!step) throw error;
    if (look) return keepLook(step, frame, stopped(step, "preview"));
    disable(step, { ...frame, timed });
    data?.expire(step.timeout.error);
  }

  function stopped({ def: { title } }, part, stuck = false) {
    const whose = part ? title ? `The ${part} of ${title}` : `This ${part}` : title ?? "This node";
    const what = stuck ? "never finished, so Gemma had to restart its engine" : `took longer than ${seconds(watch.budget)} and was stopped`;
    return `${whose} ${what}. It ${part ? "is drawn" : "runs"} again when an input or a setting changes.`;
  }

  function disable(step, { display, raw, timed, cache }, stuck = false) {
    const key = display ? "displayTimeout" : "timeout", past = step.past?.[key], now = clocks.wall();
    const wait = stuck ? Infinity : past && now < past.until + past.wait ? 2 * past.wait : 5 * watch.budget;
    step[key] = { error: stopped(step, display && "face", stuck), raw, timed, cache, wait, until: now + wait, moving: false, waiting: false };
  }

  function retry(step, key) {
    (step.past ??= {})[key] = step[key];
    step[key] = undefined;
  }

  const sameValues = (a, b) => a.every((value, i) => sameValue(value, b[i]));

  function mustWait(step, raw, old, { edited, ticking }) {
    const { timeout } = step;
    timeout.raw ??= raw;
    const same = sameValues(raw, timeout.raw), clock = timeout.timed || step.def.everyTick;
    if (!same && old?.raw && !sameValues(raw, old.raw)) {
      if (edited && !(ticking && timeout.moving)) return false;
      if (!edited) timeout.moving = true;
    }
    timeout.waiting = (!same || clock) && timeout.wait < Infinity;
    return !timeout.waiting || clocks.wall() < timeout.until;
  }

  const LIVE = "Live input cannot be saved. Connect a ";
  const warned = [];
  let exporting = false, listens = false;
  function useDevice() {
    if (exporting) throw LIVE + "recording instead";
    listens = true;
  }

  const sound = makeSound({ fail, freezeTree, resolve, wall: clocks.wall, useDevice }), { isSound } = sound;
  const { makeReaders, channel } = makeHelper({ sharing, wall: clocks.wall, texture(width, height, data) {
    pictures.grow(data.byteLength);
    return resource({ texture: { format: "r8", width, height } }, data);
  } });
  const reels = { fail, freezeTree, graphics, resolve, useDevice, wall: clocks.wall, place: sound.place, makeReaders };
  const viewer = {
    name: "live", program: programs.live,
    missing: "PipeWire was not found on this computer",
    alone: "Gemma's program for cameras and screens, gemma-live, is missing",
  };
  const film = makeFilm({ ...reels, program: programs.film }), eyes = makeLive({ ...reels, viewer });
  const savers = makeSaver({ ...reels, channel, note: clocks.note, trace: error => trace(error), copy, record: (value, key, hear) => sound.record(value, moment.tick, key, hear), program: programs.save });
  function copy(handle, format, place) {
    const data = buffers.get(handle), { width, height } = handle.texture, plain = format === "nv12" ? "rgba8" : format;
    if (data instanceof Undrawn && !data.samples && data.remote) {
      const film = plain !== format && Math.min(width, height) > 1, [w, h] = [width, height].map(side => film ? side & ~1 : side);
      return data.glance(w, h, false, { format: film ? format : plain, place: size => ({ ...place, size }) });
    }
    sharing.write(place, pictures.read(handle, plain));
    return { done: () => true, take: () => ({ width, height, format: plain }) };
  }

  const buffers = new WeakMap();
  let nextResource = 0;
  function resource(spec, data, extra = {}) {
    const handle = freezeTree({ ...spec, ...extra, resourceId: ++nextResource });
    buffers.set(handle, data);
    return handle;
  }

  function extent(n, path, min = 0, max = 0xffffffff) {
    if (!Number.isInteger(n) || n < min || n > max) fail(path, "invalid dimension " + n);
    return n;
  }

  function mediaShape(value, path, ancestors) {
    if (value.mesh !== undefined) {
      exactKeys(value, ["mesh"], path);
      const mesh = mapRecord(value.mesh, path, (attr, key) => {
        const spec = shape(attr, key, false, ancestors);
        if (
          spec !== "number" &&
          !(spec.items === "number" && Number.isInteger(spec.length) && spec.length > 0)
        )
          fail(key, "expected a number or a fixed nonempty vector");
        return spec;
      });
      if (!Object.keys(mesh).length) fail(path, "expected mesh attributes");
      return { mesh };
    }
    exactKeys(value, ["texture"], path);
    const options = record(value.texture, path);
    exactKeys(options, ["width", "height"], path);
    for (const field of ["width", "height"]) {
      const v = options[field];
      if (v !== "*") extent(v, path + "." + field, 1);
    }
    return { texture: { ...options } };
  }

  function owned(values, Type = values.constructor) {
    const own = new Type(new SharedArrayBuffer(values.length * Type.BYTES_PER_ELEMENT));
    own.set(values);
    return own;
  }

  function packed(value, Type, path) {
    if (!(value instanceof Type) && !Array.isArray(value) && !(Type === Float16Array && value instanceof Float32Array))
      fail(path, "expected packed data");
    if (Array.isArray(value)) {
      for (const n of value) {
        if (
          !Number.isFinite(n) ||
          (Type === Uint8Array && (!Number.isInteger(n) || n < 0 || n > 255))
        )
          fail(path, "invalid sample");
      }
    }
    return finite(owned(value, Type), path);
  }

  function finite(own, path) {
    if (own instanceof Uint8Array) return own;
    const words = new Uint32Array(own.buffer), [low, high] = own instanceof Float16Array ? [0x7c00, 0x7c000000] : [0x7f800000, 0x7f800000];
    for (let i = 0; i < words.length; i++) {
      const word = words[i];
      if ((word & low) === low || (word & high) === high) fail(path, "non-finite sample");
    }
    return own;
  }

  const cardTextures = new WeakMap();
  function cardTexture(id, handle) {
    const item = cardTextures.get(handle);
    if (!item || item.owner !== id) return handle;
    return item.view ??= item.preview(handle);
  }

  function wellFormed(data, Type, size, path) {
    if (!(data instanceof Type) || data.length !== size)
      fail(path, "expected the function to return a " + Type.name + " of " + size + " samples");
    return finite(owned(data), path);
  }

  function createTexture({ width, height, format = "rgba8", ...rest }, samples, preview) {
    exactKeys(rest, [], "texture");
    const { channels, Type } = pictures.formatOf(format), spec = { texture: { format, width, height } };
    const size = extent(width, "width", 1) * extent(height, "height", 1) * channels;
    const remote = samples?.desk ? samples : null;
    if (remote || typeof samples === "function") {
      if (remote) pictures.enlist(remote.desk);
      const draw = () => remote ? owned(pictures.samplesOf(format, remote.read(format))) : wellFormed(samples(), Type, size, "texture");
      const handle = resource(spec, new Undrawn(draw, size * Type.BYTES_PER_ELEMENT, null, remote));
      if (preview && watch.node) cardTextures.set(handle, { owner: watch.node.id, preview });
      return handle;
    }
    if (samples?.length !== size) fail("texture", "incorrect sample count");
    const data = packed(samples, Type, "texture");
    pictures.grow(data.byteLength);
    return resource(spec, data);
  }

  const settledColumns = new WeakSet(), numbersOf = column => column.desk ? column.read() : column;
  function columnFrom(column, path) {
    if (column?.desk) pictures.enlist(column.desk);
    if (column?.desk || settledColumns.has(column)) return column;
    const values = packed(column, Float32Array, path);
    settledColumns.add(values);
    return values;
  }

  function shapeMesh(attributes, vertices, { faces = [], box, closed, ...rest } = {}) {
    exactKeys(rest, [], "mesh");
    const spec = mediaShape(mesh(attributes), "mesh");
    const build = columns => {
      exactKeys(record(columns, "mesh"), Object.keys(spec.mesh), "mesh");
      return Object.fromEntries(
        Object.entries(columns).map(([key, column]) => {
          const values = columnFrom(column, "mesh." + key);
          const count = extent(values.length / roomOf(spec.mesh[key]), key);
          vertices ??= count;
          if (vertices !== count) fail(key, "inconsistent vertex count");
          return [key, values];
        }),
      );
    };
    if (vertices !== undefined) extent(vertices, "vertices", 0, Number.MAX_SAFE_INTEGER);
    const finish = data => resource(spec, data, { vertices, faces, ...(box && { box }), ...(closed !== undefined && { closed }) });
    return { spec, build, finish };
  }

  function createMesh(attributes, columns, vertices, options) {
    const { build, finish } = shapeMesh(attributes, vertices, options);
    return finish(build(columns));
  }

  function lateMesh(attributes, columns, vertices, { outlives, ...options } = {}) {
    const { spec, build, finish } = shapeMesh(attributes, extent(vertices, "vertices", 0, Number.MAX_SAFE_INTEGER), options);
    const size = Object.values(spec.mesh).reduce((sum, attr) => sum + roomOf(attr), 0) * Float32Array.BYTES_PER_ELEMENT;
    return finish(new Undrawn(() => build(columns()), vertices * size, null, null, outlives));
  }

  function createPoints(attributes, columns, length, { box } = {}) {
    exactKeys(record(columns, "points"), Object.keys(record(attributes, "points")), "points");
    const entries = Object.entries(columns).map(([key, given]) => {
      const path = "points." + key, own = given?.desk ? given : lists.dataOf(given), type = attributes[key];
      const width = own && own !== given ? given.width : flat.includes(type) || type?.items === "number" && type.length > 0 ? widthOf(type) : fail(path, "expected a number, a fixed vector, a string or a boolean");
      const count = (own ?? given)?.length / (width > 0 ? width : 1);
      extent(count, path);
      length ??= count;
      if (length !== count) fail(path, "inconsistent length");
      if (own?.desk) pictures.enlist(own.desk);
      const data = own ?? (width < 0 ? given.every(word => typeof word === type) && [...given] : lists.copied(given, width));
      return data ? [key, width, data] : fail(path, "invalid value");
    });
    return lists.build(entries, extent(length ?? 0, "length"), box);
  }

  function telling(pixels) {
    const shades = new Map(), stride = 4 * Math.ceil(pixels.length / 160000);
    let count = 0;
    for (let i = 0; i < pixels.length; i += stride, count++) {
      const shade = [0, 1, 2, 3].reduce((sum, part) => sum << 4 | pixels[i + part] >> 4, 0);
      shades.set(shade, (shades.get(shade) ?? 0) + 1);
    }
    return Math.max(...shades.values()) <= count * 0.985;
  }

  const first = value => Array.isArray(value) ? first(value.find(item => item !== null)) : value;

  function picture(ids, wait) {
    const { samples, observed = samples } = live.state;
    const handles = ids.flatMap(id => Object.values(observed.get(id)?.value ?? {}).map(first))
      .filter(value => value?.texture?.format.startsWith("rgba") && buffers.has(value));
    let view;
    each([handles], handles => { view = pictures.portrait(handles, wait, telling); });
    pictures.flush();
    return view ? { json: JSON.stringify([view.width, view.height]), blocks: [view.data] } : JSON.stringify(view === undefined ? "late" : null);
  }

  function photo(id, port) {
    const { samples, observed = samples } = live.state;
    let view;
    each([observed.get(id)?.value?.[port]], handle => {
      if (handle?.texture) view = { ...handle.texture, data: pictures.read(handle, "rgba8") };
    });
    return view ? { json: JSON.stringify([view.width, view.height]), blocks: [view.data] } : "null";
  }

  function feeders({ plan, speakers }, id, sound) {
    const needed = new Set([id, ...sound ? speakers.map(step => step.id) : []]);
    for (const id of needed) for (const [, from] of plan.get(id)?.wires ?? []) needed.add(from.node);
    return needed;
  }

  const inFilm = ({ def, config }) => typeof def.inFilm === "function" ? def.inFilm({ config }) : def.inFilm;

  function feeds(id) {
    const { samples, observed = samples } = live.state;
    if (!live.plan.has(id)) fail("feeds", "unknown node " + id);
    const needed = feeders(live, id, true);
    let seconds = null;
    for (const id of needed) {
      const { def } = live.plan.get(id), { value, inputs } = observed.get(id) ?? {};
      const span = def.lasts && (value?.[def.lasts] ?? inputs?.[def.lasts]);
      if (span > 0 && span < Infinity) seconds = Math.max(seconds, span);
    }
    const resting = [...needed].filter(id => samples.get(id)?.came && inFilm(live.plan.get(id)));
    return JSON.stringify({ seconds, sound: live.speakers.length > 0, nodes: [...needed], shown: Object.fromEntries(resting.map(id => [id, samples.get(id).came])) });
  }

  let asked;
  function checked(id, key, text) {
    const rule = live.plan.get(id)?.def.rules[key];
    if (!rule) return null;
    if (asked?.rule !== rule || asked.text !== text) {
      const mine = asked = { rule, text, verdict: "late" };
      const takes = () => { mine.verdict = true; }, refuses = error => { mine.verdict = { message: trace(error), place: error?.place }; };
      try {
        const answer = rule.asks(text);
        if (rule.waits) answer.then(takes, refuses);
        else takes();
      } catch (error) {
        refuses(error);
      }
    }
    return asked.verdict;
  }

  const exposed = new Map();
  function withFreshBuffers(evaluate) {
    exposed.clear();
    try {
      return evaluate();
    } catch (error) {
      exposed.clear();
      throw error;
    }
  }

  function expose(id, result) {
    for (const [port, value] of Object.entries(result)) {
      if (!buffers.has(value)) continue;
      if (!exposed.has(id)) exposed.set(id, new Map());
      exposed.get(id).set(port, value);
    }
    return result;
  }

  const dataOf = handle => buffers.get(handle) ?? fail("resource", "expected a live resource handle");

  function columnOf(handle, attribute) {
    if (lists.isTable(handle)) return lists.dataOf(handle.columns[attribute]) ?? fail("points", "expected a column name");
    const data = dataOf(handle);
    if (handle.texture) return pictures.read(handle, attribute ?? "rgba8");
    if (!Object.hasOwn(handle.mesh, attribute)) fail("mesh", "expected an attribute name");
    const column = (data instanceof Undrawn ? data.read() : data)[attribute];
    settledColumns.add(column);
    return column;
  }

  const columnsOf = data => Object.fromEntries(Object.entries(data).map(([name, column]) => [name, numbersOf(column)]));

  const bufferFor = (handle, attribute) => numbersOf(columnOf(handle, attribute));

  function readBuffer(handle, attribute) {
    if (lists.isTable(handle)) {
      if (!Object.hasOwn(handle.points, attribute)) fail("points", "expected a column name");
      return lists.read(handle, attribute);
    }
    if (handle?.texture && watch.node?.shut)
      fail("readBuffer", "a display gets a small version of a picture from glance(picture)");
    return bufferFor(handle, attribute).slice();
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

  const nodeError = () => cardError?.() ?? null;

  const shared = data => data.buffer instanceof SharedArrayBuffer ? data : owned(data);

  function lend(item, sends) {
    const held = buffers.get(item), late = held instanceof Undrawn;
    const parcel = sends && late && !held.samples && held.send();
    if (parcel) return { handle: item, parcel, size: held.size };
    let data = late ? held.read() : held;
    if (item.texture) {
      data = shared(data);
      if (late) held.samples = data;
      else buffers.set(item, data);
    } else data = columnsOf(data);
    return { handle: item, data, size: late ? held.size : undefined };
  }

  const PIECE = 16_384, written = new WeakMap(), spelled = new WeakMap();
  const spell = column => new Uint8Array(serialize(column));

  function cut(list, copy) {
    const pieces = [], sizes = [];
    let run = [], load = 0, whole = true;
    const close = () => {
      pieces.push(new Uint8Array(serialize(run)));
      sizes.push(run.length);
      [run, load] = [[], 0];
    };
    for (const item of list) {
      const part = copy(item);
      whole &&= part === item;
      run.push(part);
      if ((load += pictures.find(item)) >= PIECE) close();
    }
    if (run.length) close();
    return { pieces, sizes, whole, weight: pictures.find(list) };
  }

  function* join({ pieces, sizes, whole, weight }, handles, old) {
    const known = written.get(old), list = [], kept = [];
    let same = known?.pieces.length === pieces.length && old.length === sizes.reduce((sum, size) => sum + size, 0);
    for (const [i, piece] of pieces.entries()) {
      const start = list.length, last = known?.starts[i] === start && known.pieces[i];
      if (last && Buffer.from(last.buffer).equals(Buffer.from(piece.buffer))) {
        kept.push(last);
        for (let k = 0; k < sizes[i]; k++) list.push(old[start + k]);
        continue;
      }
      same = false;
      kept.push(piece);
      for (const item of deserialize(piece)) list.push(settle(item, i => handles[i]));
      yield;
    }
    if (same) return old;
    settled.add(Object.freeze(lists.mark(list)));
    pictures.know(list, weight);
    if (whole) written.set(list, { pieces: kept, starts: sizes.map((_, i) => sizes.slice(0, i).reduce((sum, size) => sum + size, 0)) });
    return list;
  }

  function posted(value) {
    if (!lists.isTable(value)) return lists.isPacked(value) && !value.rows && lists.send(value);
    const { columns, length } = value, tokens = Object.values(columns);
    return { table: Object.keys(columns).map((name, i) => [name, tokens[i].width]), columns: tokens.map(lists.dataOf), length };
  }
  const unposted = ({ table, columns, length, ...list }) =>
    table ? lists.build(table.map(([name, width], i) => [name, width, columns[i]]), length) : lists.load({ ...list, columns, length });

  function* loaded(list, old) {
    const before = lists.isPacked(old) ? old.columns : [], columns = [];
    for (const [i, column] of list.columns.entries()) {
      const last = column instanceof Uint8Array && spelled.get(before[i]);
      if (last && Buffer.compare(last, column) === 0) columns.push(before[i]);
      else if (column instanceof Uint8Array) {
        columns.push(deserialize(column));
        spelled.set(columns[i], column);
        yield;
      } else columns.push(column);
    }
    return unposted({ ...list, columns });
  }

  function settleAll(item, find) {
    const keys = Array.isArray(item) ? null : Object.keys(item), { length } = keys ?? item;
    for (let i = 0; i < length; i++) {
      const key = keys ? keys[i] : i, part = item[key];
      if (typeof part !== "bigint" && (part === null || typeof part !== "object")) continue;
      const next = settle(part, find);
      if (next !== part) item[key] = next;
    }
    return item;
  }

  function settle(item, find) {
    if (typeof item === "bigint") return find(item);
    if (item === null || typeof item !== "object") return item;
    return Object.freeze(Array.isArray(item) ? lists.mark(settleAll(item, find)) : settleAll(item, find));
  }

  function pack(root, { known = [], sends = false, cuts = false } = {}) {
    const places = new Map(known.map((item, place) => [item, BigInt(place)])), media = [];
    const copy = item => {
      if (item === null || typeof item !== "object") return item;
      item = lists.solid(item);
      if (isSound(item)) fail("sound", "a node that runs in the background cannot take a sound");
      if (!places.has(item)) {
        const weight = cuts ? pictures.find(item) : NaN;
        if (weight < PIECE) return item;
        if (weight >= PIECE && Array.isArray(item)) {
          media.push(cut(item, copy));
          places.set(item, BigInt(places.size));
          return places.get(item);
        }
        if (Array.isArray(item)) return item.map(copy);
        if (!bulk(item))
          return Object.fromEntries(Object.entries(item).map(([key, value]) => [key, copy(value)]));
        places.set(item, BigInt(places.size));
        const list = posted(item);
        if (list) list.columns = list.columns.map(column => column.desk ? lists.numbersOf(column) : cuts && Array.isArray(column) ? spell(column) : column);
        media.push(list ? { list } : lend(item, sends));
      }
      return places.get(item);
    };
    return { value: !cuts && pictures.isPlain(root) ? root : copy(root), media, handles: places.keys().toArray() };
  }

  function* opening({ value, media }, known = [], before = []) {
    const handles = [...known], joined = [];
    for (const part of media) {
      const { handle, data, size, parcel, list } = part;
      if (part.pieces) {
        joined.push(yield* join(part, handles, before[joined.length]));
        handles.push(joined.at(-1));
      } else if (list) {
        joined.push(yield* loaded(list, before[joined.length]));
        handles.push(joined.at(-1));
      } else handles.push(resource(handle, size === undefined ? data
        : new Undrawn(parcel ? () => pictures.receive(handle.texture.format, parcel) : null, size, data)));
    }
    return { value: settle(value, i => handles[i]), handles, joined };
  }

  function unpack(...parcel) {
    const work = opening(...parcel);
    for (;;) {
      const { done, value } = work.next();
      if (done) return value;
    }
  }

  Object.defineProperty(globalThis, Symbol.for("gemma.media"), {
    value: Object.freeze({
      createTexture, createMesh, lateMesh, createPoints, readBuffer, columnOf, glance: (handle, format) => pictures.glance(handle, format), shrink: (...args) => pictures.shrink(...args), print: bytes => new Print(pictures.swapped(bytes)), mediaError, nodeError,
      view(handle) {
        const view = pictures.viewOf(handle);
        if (view) view.print ??= new Print(view.data, view.number);
        return view;
      },
      equalValues: sameValue, withGaps: lists.mark, createSound: sound.create, describeSound: sound.describe,
      get card() { return pictures.card; },
    }),
  });

  function fail(path, message) {
    throw new Refused(`${path}: ${message}`);
  }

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

  const trace = error => explain(error, toolkit?.locate);
  const reason = error => error?.split("\n    at ", 1)[0] ?? null;
  const isAsync = made => Object.prototype.toString.call(made) === "[object AsyncFunction]";

  const strictly = ({ id }, error) => new Retold(id + ": " + trace(error));

  function isScalar(value) {
    return value === null || typeof value === "string" || typeof value === "boolean" || Number.isFinite(value);
  }

  function put(object, key, value) {
    if (key !== "__proto__") object[key] = value;
    else Object.defineProperty(object, key, { value, writable: true, enumerable: true, configurable: true });
  }

  function emptyOutputs(outputs) {
    const values = {};
    for (const key of Object.keys(outputs)) put(values, key, null);
    return Object.freeze(values);
  }

  function portioned(outputs, value) {
    const names = Object.keys(outputs);
    return sameValue(names, Object.keys(value)) ? value : Object.freeze(Object.fromEntries(names.map(name => [name, value[name] ?? null])));
  }

  function plain(value, path) {
    const prototype = value !== null && typeof value === "object" ? Object.getPrototypeOf(value) : undefined;
    if (prototype !== Object.prototype && prototype !== null) {
      fail(path, "expected a plain object" + (value === undefined ? ". Did you forget to return it?" : ""));
    }
  }

  function record(value, path) {
    plain(value, path);
    for (const key of Reflect.ownKeys(value)) {
      const prop = Object.getOwnPropertyDescriptor(value, key);
      if (typeof key !== "string" || !key.trim() || !prop.enumerable || !("value" in prop)) {
        fail(path, `expected a named data property, got ${String(key)}`);
      }
    }
    return value;
  }

  function exactKeys(obj, required, path) {
    for (const key of required) {
      if (!Object.hasOwn(obj, key)) fail(path, `missing ${key}`);
    }
    const allowed = new Set(required);
    for (const key of Object.keys(obj)) {
      if (!allowed.has(key)) fail(path, `unexpected ${key}`);
    }
  }

  function mapRecord(obj, path, transform) {
    return Object.fromEntries(
      Object.entries(record(obj, path)).map(([name, value]) => [
        name,
        transform(value, `${path}.${name}`),
      ]),
    );
  }

  class Print {
    constructor(bytes, number) {
      Object.assign(this, { bytes, number });
      Object.freeze(this);
    }
    toJSON() { return String(this.number ?? Bun.hash(this.bytes)); }
  }

  const settled = new WeakSet(), MARKED = 16;
  let counted = 0;

  function isSettled(value, depth = 0) {
    if (settled.has(value) || whole(value)) {
      counted += MARKED;
      return true;
    }
    if (!Object.isFrozen(value) || depth > 64) return false;
    const list = Array.isArray(value);
    if (!list && (Object.getPrototypeOf(value)?.constructor ?? Object) !== Object) return false;
    const items = list ? value : Object.values(value);
    counted += items.length;
    for (const item of items)
      if (isScalar(item) ? Object.is(item, -0) : typeof item !== "object" || !isSettled(item, depth + 1)) return false;
    return true;
  }

  function snapshot(value, path, lasts = false, above = null) {
    if (isScalar(value)) return value === 0 ? 0 : value;
    if (value === undefined) fail(path, "has no value");
    if (typeof value === "number") fail(path, "expected a finite number, got " + value);
    if (typeof value === "function") fail(path, "unexpected function. Did you mean " + value.name + "()?");
    if (typeof value !== "object") fail(path, "expected plain data, got " + typeof value);
    if (value instanceof Print || lists.isTable(value)) return value;
    const before = counted, done = lasts && isSettled(value);
    let copy = value;
    if (!done) {
      counted = before;
      for (let up = above; up; up = up.above) if (up.value === value) fail(path, "recursive reference");
      const here = { value, above };
      if (Array.isArray(value)) {
        copy = [];
        for (const item of value)
          copy.push(item === 0 ? 0 : isScalar(item) ? item : snapshot(item, path + "[" + copy.length + "]", lasts, here));
        counted += copy.length;
        if (lists.isHoled(value)) lists.mark(copy);
      } else {
        const kind = Object.getPrototypeOf(value)?.constructor;
        if (kind && kind !== Object) fail(path, "expected plain data, got " + (kind.name || "a class"));
        plain(value, path);
        copy = { ...value };
        const keys = Object.keys(copy);
        if (Reflect.ownKeys(value).length > keys.length) record(value, path);
        for (const key of keys) {
          const item = copy[key];
          if (item === 0 ? Object.is(item, -0) : !isScalar(item)) put(copy, key, item === 0 ? 0 : snapshot(item, path + "." + key, lasts, here));
        }
        counted += keys.length;
      }
      if (lasts) Object.freeze(copy);
    }
    if (lasts && counted - before >= MARKED) settled.add(copy);
    return copy;
  }

  const sentenceOf = (label, kind, value, way = "") => {
    const words = misfit(label, kind, value);
    return new Refused(words[0].toUpperCase() + words.slice(1) + way);
  };

  function suited(kind, value, key) {
    try {
      return checkedValue(kind, value, key);
    } catch (error) {
      if (error instanceof TypeError) throw sentenceOf(sentence(key), kind, value);
      throw error;
    }
  }

  function ruleOf(rule, key) {
    const path = "validate." + key;
    if (typeof rule !== "function") {
      const kind = shape(rule, path);
      return { kind, asks: value => { suited(kind, value, key); } };
    }
    if (isAsync(rule)) return { waits: true, asks: rule };
    return {
      asks(value) {
        if (rule(value) !== undefined) fail(path, "a rule throws a sentence when it can't use the value, and gives nothing back");
      },
    };
  }

  function validator(defaults, rules, locals) {
    const checks = [];
    for (const [key, value] of Object.entries(defaults)) {
      if (locals.has(key)) checks.push([key, ruleOf(locals.get(key), key)]);
      if (Object.hasOwn(rules, key)) checks.push([key, rules[key]]);
      else if (!locals.has(key) && ["string", "boolean", "number"].includes(typeof value)) checks.push([key, ruleOf(typeof value, key)]);
    }
    return config => {
      freezeTree(config);
      for (const [key, { waits, asks }] of checks) if (!waits) asks(config[key]);
      return config;
    };
  }

  function parted(settings, view) {
    const [plain, seen] = [{}, {}];
    for (const key of Object.keys(settings)) (view.includes(key) ? seen : plain)[key] = settings[key];
    return [plain, seen];
  }

  const unreadable = view => Object.fromEntries(view.map(key => [key, {
    get() { fail("config." + key, "only the face of the node and its actions can read a setting that is listed in view"); },
  }]));
  const shut = (config, hidden) => freezeTree(Object.isFrozen(config) ? config : Object.defineProperties(config, hidden));

  function declaration(value, key) {
    if (typeof value === "function") return value;
    if (key === "display") {
      if (!Array.isArray(value)) fail(key, "expected an array of widgets or a function");
    } else record(value, key);
    const data = snapshot(value, key);
    return () => data;
  }

  const definitionKeys = [
    "name", "description", "tags", "icon", "accent", "config", "inputs", "outputs", "labels",
    "validate", "display", "actions", "execute", "connect", "inFilm", "stateful", "delay", "shows", "all", "speaker", "drives", "saves", "downloads", "channel", "when", "heavy", "restart", "lasts", "view", "preview", "window", "camera",
  ];

  function checkKey(key) {
    if (definitionKeys.includes(key)) return;
    for (const name of definitionKeys) {
      if (Math.abs(name.length - key.length) > 2) continue;
      let row = Array.from({ length: name.length + 1 }, (_, i) => i);
      for (const letter of key) {
        const next = [row[0] + 1];
        for (let i = 0; i < name.length; i++)
          next.push(Math.min(next[i] + 1, row[i + 1] + 1, row[i] + (letter !== name[i])));
        row = next;
      }
      if (row[name.length] <= 2) fail(key, "unknown property. Did you mean " + name + "?");
    }
    fail(key, "unknown node property");
  }

  const defaultIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <path d="M9 2 16 9 9 16 2 9Z" fill="none" stroke="currentColor" stroke-width="1.5"/>
  </svg>`;

  const waves = ["transmits", "receives"];
  const portForms = { inputs: ["input", "variadic"], outputs: ["output"] };

  function splitPorts(declarations, side, read = shape) {
    const ports = Object.create(null), roles = Object.create(null), words = Object.create(null);
    for (const [key, given] of Object.entries(record(declarations, side))) {
      const path = side + "." + key, form = given && typeof given === "object" && portForms[side].find(form => Object.hasOwn(given, form));
      if (!form) {
        if (Array.isArray(given)) fail(path, `expected a kind or ${side.slice(0, -1)}(…)`);
        ports[key] = { kind: read(given, path) };
        continue;
      }
      const { [form]: raw, value = null, words: told = "", role, min, ...rest } = given, [unknown] = Object.keys(rest), many = form === "variadic";
      if (unknown !== undefined || !many && min !== undefined) fail(path, "unexpected " + (unknown ?? "min"));
      if (typeof told !== "string") fail(path, "expected words that say what it does");
      if (told.trim()) words[key] = told;
      if (role !== undefined) {
        if (side === "outputs") fail(path, "only an input has a role");
        if (!["required", "override", "optional"].includes(role)) fail(path, "role must be required, override or optional");
        roles[key] = role;
      }
      if (min !== undefined && !(Number.isSafeInteger(min) && min >= 0)) fail(path, "min needs a whole number of at least 0");
      const kind = read(raw, path), held = value !== null || !!kind?.union?.some(member => member.literal === null);
      ports[key] = { kind, value, held: side === "inputs" && held, many, min: min ?? 0, stays: many && (held || min !== undefined) };
    }
    return { ports, roles, words };
  }

  const isColor = kind => kind.name === "color" || !!kind.union?.some(isColor);
  const numbered = ({ kind, value }, i) => Array.isArray(value) && isColor(kind) ? [...value.slice(0, 3).map((_, k) => value[(k + 2 * i) % 3]), ...value.slice(3)] : value;
  const memberOf = key => name => name.startsWith(key) && /^(0|[1-9][0-9]*)$/.test(name.slice(key.length)) && Number(name.slice(key.length)) <= 0xffffffff;

  function inputRoles(ports, locals, stated, owners, unused) {
    const roles = Object.create(null);
    for (const key of Object.keys(ports)) {
      const role = unused.includes(key) ? "optional" : stated[key] ?? stated[owners[key]] ?? (locals[key] != null ? "override" : undefined);
      if (role && role !== "required") roles[key] = role;
    }
    return roles;
  }

  function checkLabels({ title, ...labels }) {
    exactKeys(labels, Object.keys(labels).filter(side => ["inputs", "outputs"].includes(side)), "labels");
    if (title !== undefined && (typeof title !== "string" || !title.trim())) fail("labels.title", "expected a title for the node");
    return Object.fromEntries([["title", title], ...["inputs", "outputs"].map(side => [side,
      mapRecord(labels[side] ?? {}, "labels." + side, (label, path) => {
        if (typeof label !== "function" && (typeof label !== "string" || !label.trim()))
          fail(path, "expected a name to print or a function of the row");
        return label;
      })])]);
  }

  function labelsOf(labels) {
    if (typeof labels === "function") return facts => checkLabels(record(labels(facts), "labels"));
    const fixed = checkLabels(record(labels, "labels"));
    return () => fixed;
  }

  function sentence(name) {
    const words = { in: "input", out: "output" }[name] ??
      name.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[_\s-]+/g, " ").trim().toLowerCase();
    return words.charAt(0).toUpperCase() + words.slice(1);
  }

  function printLabels(stated, ports, groups = {}) {
    const labels = Object.create(null);
    const print = key => typeof stated[key] === "string" ? stated[key] : sentence(key) || key;
    for (const key of [...Object.keys(ports), ...Object.keys(groups)]) labels[key] = print(key);
    for (const [key, { members }] of Object.entries(groups)) {
      members.forEach((name, i) => {
        const place = members.length > 1 ? " " + i : "";
        labels[name] = typeof stated[key] === "function" ? String(stated[key](i, members.length)) : print(key) + place;
      });
    }
    return labels;
  }

  const portsTold = widget => widget?.source ? [widget.source.key] : [widget?.widget, ...(widget?.children ?? [])].filter(Boolean).flatMap(portsTold);

  function register(kind, definition, request) {
    lastDefinition = definition;
    record(definition, "default export");
    for (const key of Object.keys(definition)) checkKey(key);
    const {
      name = kind,
      description = "",
      tags = [],
      icon = defaultIcon,
      accent = "#85bfff",
      config: defaults = {},
      inputs: inputSpec = {},
      outputs: outputSpec = {},
      execute = () => null,
      connect,
      inFilm,
      display: layout,
      stateful = false,
      delay,
      labels = {},
      shows,
      all = [],
      speaker = false,
      drives = false,
      saves = false,
      downloads = () => [],
      window,
      camera,
      channel,
      when = {},
      heavy,
      restart = [],
      view = [],
      preview,
      lasts,
    } = definition;
    if (typeof name !== "string" || !name.trim()) fail("name", "expected a non-empty string");
    if (typeof description !== "string") fail("description", "expected a string");
    if (
      typeof icon !== "string" ||
      !/^\s*(?:<\?xml[^>]*>\s*|<!--[\s\S]*?-->\s*)*<svg[\s/>]/.test(icon)
    )
      fail("icon", "expected inline SVG markup");
    if (typeof accent !== "string" || !/^#[0-9a-f]{6}$/i.test(accent))
      fail("accent", "expected #RRGGBB");
    if (!Array.isArray(tags) || !tags.every((tag) => typeof tag === "string" && tag.trim()))
      fail("tags", "expected a list of non-empty strings");
    if (shows !== undefined && !(Array.isArray(shows) && shows.every(port => typeof port === "string"))) fail("shows", "expected a list of ports");
    if (!Array.isArray(all) || !all.every(port => typeof port === "string")) fail("all", "expected a list of ports");
    if (typeof speaker !== "boolean") fail("speaker", "expected a boolean");
    if (typeof drives !== "boolean") fail("drives", "expected a boolean");
    if (typeof saves !== "boolean") fail("saves", "expected a boolean");
    const downloaded = typeof downloads === "function" ? downloads() : null;
    if (!Array.isArray(downloaded) || !downloaded.every(path => typeof path === "string")) fail("downloads", "expected a function that gives the paths of what the node downloads");
    if (window !== undefined && (typeof window?.monitor !== "string" || !["undefined", "function"].includes(typeof window.fit))) fail("window", "expected the name of the setting with the monitor, and fit may be a function that fits the picture");
    if (camera !== undefined && (typeof camera?.name !== "string" || typeof camera.on !== "string" || !["undefined", "function"].includes(typeof camera.fit))) fail("camera", "expected the ports with the name and the switch, and fit may be a function that fits the picture");
    if (lasts !== undefined && typeof lasts !== "string") fail("lasts", "expected the name of a port with seconds");
    if (Object.hasOwn(definition, "execute") && typeof definition.execute !== "function")
      fail("execute", "expected a function");
    if (preview !== undefined && typeof preview !== "function") fail("preview", "expected a function");
    if (connect !== undefined) {
      if (typeof connect !== "function") fail("connect", "expected a function");
      if (stateful || delay !== undefined) fail("connect", "a node with a live connection can't be stateful or have a delay");
    }
    if (inFilm !== undefined && (typeof inFilm !== "function" && inFilm !== true || !connect || !Object.hasOwn(definition, "execute")))
      fail("inFilm", "expected true or a function, on a node with connect and execute");
    const background = isAsync(execute);
    if (connect !== undefined && background) fail("connect", "a node with a live connection can't run in the background");
    if (delay !== undefined && (typeof delay !== "string" || !delay))
      fail("delay", "expected the name of an input with seconds");
    if (delay !== undefined && background)
      fail("delay", "an async execute has no fixed delay. Connect a Delay node to an output instead");
    if (!Array.isArray(restart) || !restart.every(port => typeof port === "string")) fail("restart", "expected a list of inputs");
    if (restart.length && !background) fail("restart", "only an async execute can be stopped");
    if (typeof stateful !== "boolean") fail("stateful", "expected a boolean");
    if (heavy !== undefined) {
      if (!(heavy > 0)) fail("heavy", "expected a number of bytes");
      if (background || stateful || connect !== undefined || delay !== undefined) fail("heavy", "only a plain node can leave the tick when its inputs are heavy");
    }
    const uses = mapRecord(when, "when", (rule, path) => {
      if (typeof rule !== "function") fail(path, "expected a function that says whether it is in use, such as ({ config }) => config.shape === \"Line\"");
      return rule;
    });
    const saved = mapRecord(defaults, "config", snapshot);
    const inputs = declaration(inputSpec, "inputs");
    const outputs = declaration(outputSpec, "outputs");
    const locals = new Map();
    if (typeof inputSpec !== "function") {
      for (const [key, { kind, value, held, many }] of Object.entries(splitPorts(inputs(), "inputs").ports)) {
        if (!held || many) continue;
        if (Object.hasOwn(saved, key)) fail(key, "already declared in config");
        Object.defineProperty(saved, key, { value, enumerable: true });
        locals.set(key, kind);
      }
    }
    const taken = waves.find(wave => Object.hasOwn(saved, wave));
    if (taken) fail(taken, `only a node with channel: "${taken}" has this setting, and it gets it by itself`);
    if (channel !== undefined) {
      if (!waves.includes(channel)) fail("channel", "expected \"transmits\" or \"receives\"");
      saved[channel] = null;
    }
    const display = layout === undefined ? null : declaration(layout, "display");
    const actions = mapRecord(definition.actions ?? {}, "actions", (handler, path) => {
      if (typeof handler !== "function") fail(path, "expected an action handler");
      return handler;
    });
    if (!Array.isArray(view)) fail("view", "expected a list of settings");
    for (const key of view) if (!Object.hasOwn(saved, key) || locals.has(key)) fail("view", "unknown setting " + key);
    const rules = mapRecord(definition.validate ?? {}, "validate", (rule, path) => {
      const key = path.slice("validate.".length);
      if (!Object.hasOwn(saved, key)) fail(path, "unknown setting");
      return ruleOf(rule, key);
    });
    const hidden = unreadable(view), [plain, seen] = parted(saved, view), check = validator(plain, rules, locals), sees = validator(seen, rules, locals);
    const validate = config => check(shut(config, hidden));
    const config = validate(plain);
    definitions.set(kind, {
      view, hidden, look: sees(seen), sees, preview,
      title: definition.name?.trim() ?? /([^\\/]+)\.\w+$/.exec(request[3])?.[1],
      config, inputs, outputs, execute, connect, inFilm, answers: connect !== undefined && Object.hasOwn(definition, "execute"), validate, rules, display, actions, accent, delay, shows: shows ?? (typeof layout === "function" || (layout ?? []).flatMap(portsTold)), all, speaker, drives, saves, window, camera, lasts, open: typeof inputSpec === "function", when: uses,
      labels: labelsOf(labels),
      background, heavy, restart, request, everyTick: stateful && !background, remembers: stateful,
    });
    return JSON.stringify({
      name: name.trim(),
      name_is_default: definition.name === undefined,
      remembers: stateful,
      connected: connect !== undefined,
      speaker,
      downloads: downloaded,
      delay,
      config: saved,
      view,
      window: window?.monitor,
      description,
      tags: tags.map((tag) => tag.trim()),
      icon: icon.trim(),
      accent: parseInt(accent.slice(1), 16),
    });
  }

  function recoverPorts() {
    const def = lastDefinition, lenient = (...args) => { try { return shape(...args); } catch {} };
    let config = {}, inputs = {}, outputs = {};
    try { config = mapRecord(def.config ?? {}, "config", snapshot); } catch {}
    try {
      const declared = typeof def.inputs === "function" ? def.inputs({ config }) : def.inputs;
      for (const [key, { kind, value, held }] of Object.entries(splitPorts(declared, "inputs", lenient).ports)) {
        if (kind) inputs[key] = kind;
        if (held) try { config[key] = snapshot(value, key); } catch {}
      }
    } catch {}
    try {
      const declared = typeof def.outputs === "function" ? def.outputs({ config, shapes: inputs, connected: [] }) : def.outputs;
      for (const [key, { kind }] of Object.entries(splitPorts(declared, "outputs", lenient).ports)) if (kind) outputs[key] = kind;
    } catch {}
    return JSON.stringify({config, inputs, outputs});
  }

  const wanted = shape => shape === "one" ? "any" : shape;

  function shape(value, path, field = false, ancestors) {
    if (["number", "boolean", "string", "sound", "any", "one"].includes(value)) return value;
    if (typeof value === "string") fail(path, `unknown shape "${value}"`);
    if (typeof value === "function") fail(path, "expected a shape. Did you mean " + value.name + "()?");
    record(value, path);
    ancestors ??= new Set();
    if (ancestors.has(value)) fail(path, "recursive type");
    ancestors.add(value);
    const result = compositeShape(value, path, field, ancestors);
    ancestors.delete(value);
    return result;
  }

  function naming(value, path) {
    if (!Object.hasOwn(value, "name")) return [];
    if (typeof value.name !== "string" || !value.name.trim()) fail(path + ".name", "expected a name");
    return ["name"];
  }

  function compositeShape(value, path, field, ancestors) {
    if (["texture", "mesh"].some((k) => Object.hasOwn(value, k)))
      return mediaShape(value, path, ancestors);
    if (Object.hasOwn(value, "fields")) {
      exactKeys(value, ["fields", ...naming(value, path)], path);
      return {
        ...value,
        fields: mapRecord(value.fields, path + ".fields", (item, key) => shape(item, key, true, ancestors)),
      };
    }
    if (Object.hasOwn(value, "optional")) {
      exactKeys(value, ["optional"], path);
      if (!field) fail(path, "optional is only valid on a struct field");
      return { optional: shape(value.optional, path + ".optional", false, ancestors) };
    }
    if (Object.hasOwn(value, "literal")) {
      exactKeys(value, ["literal"], path);
      const v = value.literal;
      if (v !== null && typeof v !== "boolean" && typeof v !== "string" && !Number.isFinite(v)) {
        fail(path, "expected a finite scalar or null literal");
      }
      return { literal: v };
    }
    for (const key of ["tuple", "union"]) {
      if (!Object.hasOwn(value, key)) continue;
      exactKeys(value, [key], path);
      if (!Array.isArray(value[key])) fail(path + "." + key, "expected a list of shapes");
      const members = Array.from(value[key], (item, i) =>
        shape(item, path + "." + key + "[" + i + "]", false, ancestors),
      );
      if (key === "tuple") return { tuple: members };
      if (!members.length) fail(path, "expected at least one union member");
      return { union: members.flatMap((member) => member.union ?? [member]) };
    }
    exactKeys(value, ["length", "items", ...value.points === true ? ["points"] : value.vector === true ? ["vector", ...naming(value, path)] : []], path);
    const { length, items } = value;
    if (value.vector && items !== "number") fail(path, "expected numbers in a vector");
    if (length !== "*" && (!Number.isInteger(length) || length < 0 || length > 0xffffffff))
      fail(path, 'expected an array length or "*"');
    const list = listShape(value, length, shape(items, path + ".items", false, ancestors));
    if (value.points && !Object.values(list.items.fields ?? { "": "any" }).every(column))
      fail(path, "expected columns of numbers, vectors, strings or booleans");
    return list;
  }

  const column = spec => ["number", "string", "boolean"].includes(spec) || spec.items === "number" ||
    !!(spec.union ?? (spec.optional && [spec.optional]))?.every(column);
  const listShape = ({ vector, name, points }, length, items) =>
    ({ length, items, ...vector && { vector }, ...name && { name }, ...points && { points } });

  function outOfUse({ when }, declared, config, names) {
    const facts = Object.freeze({ config, connected: Object.freeze([...names]) });
    return Object.entries(when).filter(([key, rule]) => {
      if (!Object.hasOwn(declared, key) && !Object.hasOwn(config, key)) fail("when." + key, "unknown setting or input");
      return !rule(facts);
    }).map(([key]) => key);
  }

  function resolveInputs(kind, overrides, names = [], savedGroups = {}) {
    const def = definitions.get(kind);
    if (!def) fail(kind, "unknown node kind");
    const [given, seen] = parted(overrides, def.view), [others, own] = parted(given, Object.keys(def.config));
    def.sees({ ...def.look, ...seen });
    const fixed = def.validate({ ...def.config, ...own });
    const { ports: declared, roles: stated, words } = splitPorts(def.inputs(Object.freeze({ config: fixed })), "inputs");
    const many = Object.keys(declared).filter(key => declared[key].many);
    for (const name of Object.keys(others))
      if (!def.open && !many.some(key => declared[key].held && memberOf(key)(name))) fail(`config.${name}`, "unknown option");
    const ports = Object.create(null), groups = Object.create(null), locals = Object.create(null), settings = {};
    function open(name, { kind, value, held }) {
      ports[name] = kind;
      if (!held) return;
      if (!Object.hasOwn(fixed, name)) {
        settings[name] = suited(kind, snapshot(value, name), name);
        if (Object.hasOwn(others, name)) try { settings[name] = suited(kind, others[name], name); } catch (error) {
          if (!def.open) throw error;
        }
      }
      locals[name] = (Object.hasOwn(fixed, name) ? fixed : settings)[name];
    }
    for (const [key, port] of Object.entries(declared)) {
      if (!port.many) {
        open(key, port);
        continue;
      }
      const path = "inputs." + key, member = memberOf(key), { kind, min, stays } = port;
      if (!key.trim() || /[0-9]$/.test(key)) fail(path, "group name must end in a non-digit");
      if (Object.keys(declared).some(member)) fail(path, "numbered port name is reserved");
      const place = name => Number(name.slice(key.length)), saved = stays && Object.hasOwn(savedGroups, key) ? savedGroups[key] : null;
      const known = saved?.members.map(id => key + id) ?? [...Array.from({ length: min }, (_, i) => key + i), ...names, ...stays ? Object.keys(others) : []].filter(member);
      const members = saved ? known : [...new Set(known)].sort((a, b) => place(a) - place(b));
      if (saved && (members.length < min || new Set(members).size !== members.length || saved.next > 0x100000000 || saved.members.some(id => id >= saved.next)))
        fail(path, "invalid saved input identities");
      groups[key] = { shape: kind, members, ...stays && { stays, min } };
      for (const name of members) open(name, { ...port, value: numbered(port, place(name)) });
    }
    const config = Object.keys(settings).length ? shut({ ...fixed, ...settings }, def.hidden) : fixed;
    const idle = outOfUse(def, declared, config, names);
    if (def.delay !== undefined && ports[def.delay] !== "number")
      fail("delay", "expected a numeric duration input");
    const owners = Object.fromEntries(Object.entries(groups).flatMap(([key, { members }]) => members.map(name => [name, key])));
    const unused = [...idle, ...Object.keys(ports).filter(key => idle.includes(owners[key]))];
    const { title, inputs: printed } = def.labels({ config, connected: names });
    return { config, inputs: ports, variadic: groups, locals, unused, roles: inputRoles(ports, locals, stated, owners, unused),
      labels: { title, inputs: printLabels(printed, ports, groups) }, words: { inputs: words }, outputs: {} };
  }

  function misfits(kind, overrides) {
    const { config, validate, inputs, view, look, sees } = definitions.get(kind);
    const holds = (keys) => {
      const [plain, seen] = parted(Object.fromEntries(keys.map((key) => [key, overrides[key]])), view);
      try {
        validate({ ...config, ...plain });
        sees({ ...look, ...seen });
        return true;
      } catch {
        return false;
      }
    };
    const keys = Object.keys(overrides);
    let fit = keys.filter((key) => Object.hasOwn(config, key) || Object.hasOwn(look, key));
    if (!holds(fit)) fit = fit.reduce((kept, key) => holds([...kept, key]) ? [...kept, key] : kept, []);
    const others = keys.filter(key => !Object.hasOwn(config, key) && !Object.hasOwn(look, key));
    if (others.length) try {
      const fixed = { ...config, ...Object.fromEntries(fit.map(key => [key, overrides[key]])) };
      const { ports } = splitPorts(inputs(Object.freeze({ config: fixed })), "inputs"), many = Object.keys(ports).filter(key => ports[key].many);
      fit = fit.concat(others.filter(key => {
        const port = ports[key] ?? ports[many.find(name => memberOf(name)(key))];
        try { return port?.held && suited(port.kind, overrides[key], key) !== undefined; } catch { return false; }
      }));
    } catch {}
    return keys.filter((key) => !fit.includes(key));
  }

  function feedbackShape(spec) {
    if (!spec.union) return spec;
    const unique = new Map();
    const variable = new Set(spec.union.filter(s => s.items && s.length === "*")
      .map(s => JSON.stringify(s.items)));
    for (const member of spec.union) {
      if (member.literal === null) continue;
      if (member.items && typeof member.length === "number" && variable.has(JSON.stringify(member.items))) continue;
      unique.set(JSON.stringify(member), member);
    }
    if (unique.size === 0) return { literal: null };
    if (unique.size === 1) return unique.values().next().value;
    return { union: Array.from(unique.values()) };
  }

  function resolveOutputs({ outputs, hidden }, config, shapes, connected, feedback = false) {
    const { ports, words } = splitPorts(outputs(Object.freeze({
      config: shut(config, hidden), shapes: freezeTree(shapes),
      connected: Object.freeze(connected),
    })), "outputs");
    const declared = Object.fromEntries(Object.entries(ports).map(([key, { kind }]) => [key, feedback ? feedbackShape(kind) : kind]));
    return [declared, words];
  }

  function mediaMatches(spec, value, path) {
    const key = spec.texture ? "texture" : "mesh";
    if (!buffers.has(value) || !value[key]) fail(path, "expected a " + (key === "mesh" ? key : "picture"));
    for (const [k, expected] of Object.entries(spec[key])) {
      const actual = value[key][k];
      if (key === "mesh") {
        if (!Object.hasOwn(value.mesh, k)) fail(path, "missing mesh attribute " + k);
        const matches =
          expected === "number"
            ? actual === "number"
            : actual !== "number" && expected.length === actual.length;
        if (!matches) fail(path, "incompatible attribute " + k);
      } else if (expected !== "*" && actual !== expected) fail(path, "incompatible " + key + "." + k);
    }
    return value;
  }

  function simple(fields, value) {
    const prototype = Object.getPrototypeOf(value), checked = {};
    if (prototype !== Object.prototype && prototype !== null) return;
    for (const name in value) {
      const item = value[name], spec = fields[name];
      if (item !== null && !matches(spec, item) || spec === undefined) return;
      checked[name] = item === 0 ? 0 : item;
    }
    for (const name in fields) if (!Object.hasOwn(checked, name)) return;
    return checked;
  }

  function checkedRecord(fields, value, path, ports = false, loose = null, wide = false) {
    plain(value, path);
    const last = wide && trimmed.get(value);
    if (last && last.fields === fields) return last.checked;
    const checked = {};
    let same = !ports && Object.isFrozen(value);
    for (const name in fields) {
      const spec = fields[name];
      if (!Object.hasOwn(value, name)) {
        if (spec.optional) continue;
        fail(path, "missing " + name);
      }
      const item = value[name] === 0 ? 0 : value[name];
      const fit = (ports && item === null) || matches(spec, item)
        ? item : loose && quick(loose, name, item) || checkedValue(spec.optional ?? spec, ports ? compact(item, spec) : item, path + "." + name, wide);
      if (ports && lists.isTable(item)) lists.tell(fit, item);
      if (loose && !loose[name] && fit !== null && typeof fit === "object" && !valued(spec)) loose[name] = lists.layoutFor(fit);
      put(checked, name, fit);
      same &&= Object.is(fit, value[name]);
    }
    if (!wide) for (const name in value) if (!Object.hasOwn(fields, name)) fail(path, "unexpected " + name);
    if (ports) return checked;
    const names = Object.keys(checked), given = Object.keys(value);
    if (same && given.length === names.length && names.every((name, i) => name === given[i])) return value;
    if (same) trimmed.set(value, { fields, checked });
    return Object.freeze(checked);
  }

  function valueShape(value) {
    if (isSound(value)) return "sound";
    if (Array.isArray(value)) return tuple(...value.map(valueShape));
    if (value && typeof value === "object") return struct(mapRecord(value, "value", valueShape));
    return literal(value);
  }

  function matches(spec, value) {
    return spec === "sound" ? isSound(value) : typeof value === spec && (spec !== "number" || Number.isFinite(value));
  }

  const types = new Map(), known = new WeakMap(), trimmed = new WeakMap(), lasting = Symbol("lasting");
  const scalars = new WeakMap();
  function common(spec) {
    if (typeof spec === "string") return spec;
    const key = JSON.stringify(spec);
    let type = types.get(key);
    if (!type) {
      type = { ...spec };
      if (spec.fields) type.fields = mapRecord(spec.fields, "fields", common);
      for (const part of ["items", "optional"]) if (spec[part]) type[part] = common(spec[part]);
      for (const part of ["tuple", "union"]) if (spec[part]) type[part] = spec[part].map(common);
      const inner = spec.fields ? Object.values(spec.fields) : spec.tuple ?? [spec.items];
      type[lasting] = inner.some(item => typeof item === "object");
      if (types.size >= 1000) types.clear();
      types.set(key, Object.freeze(type));
    }
    return type;
  }

  function checkedValue(spec, value, path, wide = false) {
    if (value === 0) value = 0;
    if (matches(spec, value) || spec[lasting] && known.get(value) === spec) return value;
    if (spec === "any") {
      if (whole(value) || lists.isHoled(value) || lists.isNested(value)) return value;
      return snapshot(value, path, true);
    }
    if (typeof spec === "string")
      fail(path, `expected ${spec}, got ${value === null ? "nothing" : typeof value === "number" ? value : typeof value}`);
    if (spec.texture || spec.mesh) return mediaMatches(spec, value, path);
    if (Object.hasOwn(spec, "literal")) {
      if (value !== spec.literal) fail(path, "expected literal " + JSON.stringify(spec.literal));
      return value;
    }
    if (spec.union) {
      const last = known.get(value), less = wide && trimmed.get(value);
      if (spec.union.some(member => member === last || matches(member, value) || Object.hasOwn(member, "literal") && member.literal === value)) return value;
      if (less && spec.union.some(member => member.fields === less.fields)) return less.checked;
      const failures = [];
      for (const member of spec.union) {
        try {
          return checkedValue(member, value, path, wide);
        } catch (error) {
          if (!(error instanceof TypeError)) throw error;
          failures.push(error.message);
        }
      }
      fail(path, "no union member matched (" + failures.join(" | ") + ")");
    }
    if (spec.fields) return passed(spec, checkedRecord(spec.fields, value, path, false, null, wide));
    const few = scalarsOf(spec, value);
    if (few) return few;
    if (lists.isTable(value)) return checkedValue(spec, lists.tableOf(value), path, wide) && value;
    if (!Array.isArray(value) && !lists.isPacked(value)) fail(path, "expected an array");
    const length = value.length;
    const expected = spec.tuple ? spec.tuple.length : spec.length;
    if (typeof expected === "number" && length !== expected)
      fail(path, `expected length ${expected}, got ${length}`);
    if (lists.isPacked(value)) {
      const strict = value.rows || spec.tuple || valued(spec.items), made = strict && fitting(spec, value, wide);
      if (made) return passed(spec, made);
      if (!value.rows && !spec.tuple && !(strict && value.far)) {
        const [checked] = value.kinds().map(([i, item]) => checkedValue(spec.items, item, `${path}[${i}]`, wide));
        if (!strict) return value.layout.bare ? value : value.only(Object.keys(checked));
      }
      value = lists.open(value);
    }
    const long = length >= LONG && typeof spec.items === "string" && spec.items !== "any";
    if (long && scalars.get(value) === spec.items) return value;
    const copy = [];
    let marked = lists.isHoled(value), same = true;
    const holed = marked;
    for (let i = 0; i < length; i++) {
      const type = spec.tuple ? spec.tuple[i] : spec.items, item = value[i];
      if (item === undefined && !Object.hasOwn(value, i)) fail(`${path}[${i}]`, "missing array item");
      const sure = type.fields && known.get(item) === type ? item : scalarsOf(type, item);
      if (sure) {
        same &&= sure === item;
        copy.push(sure);
        continue;
      }
      const checked = item === 0 && type === "number" ? 0 : matches(type, item) || holed && item === null ? item
        : checkedValue(type, item, `${path}[${i}]`, wide);
      if (checked === null || lists.isHoled(checked) || lists.isPacked(checked) || lists.isNested(checked)) marked = true;
      same &&= Object.is(checked, item);
      copy.push(checked);
    }
    const checked = marked ? lists.seal(copy) : same && Object.isFrozen(value) ? value : Object.freeze(copy);
    if (long) scalars.set(checked, spec.items);
    return passed(spec, checked);
  }

  function scalarsOf({ items, length }, value) {
    if (typeof items !== "string" || !Array.isArray(value)) return null;
    const count = value.length;
    if (count >= LONG || typeof length === "number" && length !== count) return null;
    for (let i = 0; i < count; i++) {
      const item = value[i];
      if (typeof item !== items || items === "number" && (item * 0 !== 0 || Object.is(item, -0))) return null;
    }
    return Object.isFrozen(value) ? value : Object.freeze([...value]);
  }

  const numeric = new WeakMap();
  function valued(spec) {
    if (typeof spec === "string") return false;
    if (Object.hasOwn(spec, "literal")) return spec.literal !== null;
    if (!numeric.has(spec))
      numeric.set(spec, (spec.union ?? spec.tuple ?? (spec.fields ? Object.values(spec.fields) : [spec.optional ?? spec.items])).some(part => part && valued(part)));
    return numeric.get(spec);
  }

  const { rowsOf, rowsLike } = makeRows({ whole: value => whole(value), isMarked: lists.isMarked });
  function* rowsIn(spec, list) {
    if (spec === "any") yield* [rowsLike(list), rowsOf(spec)];
    for (const part of spec.union ?? (spec.optional ? [spec.optional] : [])) yield* rowsIn(part, list);
    if (spec.items && !spec.points) yield* spec.items === "any" ? rowsIn("any", list) : [rowsOf(spec.items)];
  }

  function fitting({ items, points }, value, wide) {
    if (value.rows && items === "any") return value;
    const layout = !items || points ? null : rowsOf(items);
    return layout && (layout === value.layout ? value : lists.again(value, layout, wide));
  }

  const mayMiss = spec => spec.union ? spec.union.some(mayMiss) : !!spec.items && items.empties(spec.items);
  const compact = (value, spec) => ArrayBuffer.isView(value) ? lists.numbers(value) ?? (value.length === undefined ? value : Array.from(value)) : Array.isArray(value) ? value.length >= LONG && lists.pack(value, mayMiss(spec) || undefined, list => rowsIn(spec, list)) || value : lists.tableOf(value) ?? value;

  const quick = (loose, name, item) => item !== null && typeof item === "object" && loose[name]?.copy(item);

  function mayBeLong(spec) {
    if (typeof spec === "string") return spec === "any";
    if (spec.union) return spec.union.some(mayBeLong);
    if (spec.optional) return mayBeLong(spec.optional);
    return !!spec.items && (!(spec.length < LONG) || mayBeLong(spec.items));
  }

  const tabled = spec => !!(spec?.points || spec?.union?.some(tabled));
  const holdsKind = (spec, kind) => spec.union ? spec.union.some(part => holdsKind(part, kind)) : spec.optional ? holdsKind(spec.optional, kind)
    : spec === kind || !!spec.items && !!kind.items && (spec.length === "*" || spec.length === kind.length);
  const handed = new WeakMap();

  function tableFor(spec, value) {
    for (const member of spec.union ?? [spec]) try {
      if (!member.points) return checkedValue(member, value, "", true) && null;
      const { fields } = member.items, names = Object.keys(fields);
      if (!lists.isPacked(value) && !Array.isArray(value)) continue;
      if (lists.isPacked(value) && !value.rows ? value.layout.bare : (value.rows ?? value).some(item => item !== null && (typeof item !== "object" || Array.isArray(item)))) continue;
      const { points, columns } = lists.table(value, Object.fromEntries(names.map(name => [name, widthOf(fields[name])])));
      if (names.every(name => points[name] ? holdsKind(fields[name], points[name]) || points[name] === "any" && holdsEach(fields[name], columns[name]) : fields[name].optional))
        return lists.table(value);
    } catch { continue; }
    return null;
  }

  const holdsEach = (spec, column) => lists.dataOf(column).every(x => x === undefined || checkedValue(spec, x, "", true) !== undefined);

  const flat = ["number", "string", "boolean"];
  const widthOf = spec => spec.union || spec.optional ? widthOf(spec.optional ?? spec.union[0]) : spec.items ? spec.length === "*" ? 1 : spec.length
    : -flat.indexOf(spec);
  const roomOf = spec => Math.max(1, widthOf(spec));

  function hand(spec, value) {
    if (value === null || typeof value !== "object" || !tabled(spec)) return lists.lend(value);
    let known = handed.get(value);
    if (known?.spec !== spec) handed.set(value, known = { spec, made: tableFor(spec, value) });
    if (!known.made && spec.points) throw new Refused("Every item needs the same kind of values");
    return known.made ?? lists.lend(value);
  }

  const longPorts = specs => Object.keys(specs).filter(name => mayBeLong(specs[name]));

  function passed(spec, value) {
    if (spec[lasting]) known.set(value, spec);
    return value;
  }

  function ticksFor(seconds, hz) {
    const ticks = Math.min(Math.max(0, seconds) * hz, 2 ** 52), nearest = Math.round(ticks);
    return ticks > nearest * (1 + 1e-12) ? nearest + 1 : nearest;
  }

  const [RAW, PAST, DRAFT] = ["inputs", "previous", "draft"].map(Symbol);
  const unseen = () => {};
  const abilities = {
    short: {
      get [RAW]() { return this.inputs; },
      get [PAST]() { return this.previous; },
    },
    every: {
      get forward() {
        return input => {
          if (!Object.hasOwn(this[RAW], input)) fail("forward", "unknown input " + input);
          return this[RAW][input];
        };
      },
      get column() { return (input, field, type) => lists.lend(lists.columnOf(this[RAW][input], field, type)); },
      get listen() {
        return value => {
          clocks.note();
          return sound.listen(value, this[DRAFT].clock.tick);
        };
      },
      get realTime() {
        return () => {
          const clock = this[DRAFT].clock ?? {};
          clocks.note();
          return clock.date ??= clock.began == null ? clocks.date() : clock.began + clock.tick * 1000 / clock.simulationHz;
        };
      },
      get openSound() { return sound.open; },
      get openFilm() { return film.open; },
      get openLive() { return eyes.open; },
      get report() {
        return value => {
          const draft = this[DRAFT];
          draft.told = snapshot(value, "report", true);
          draft.report?.(draft.told);
        };
      },
    },
    speaker: {
      get play() { return (sound, device = null) => { (this[DRAFT].played ??= []).push({ sound, device }); }; },
    },
    drives: {
      get drive() {
        return (control, value) => {
          if (typeof control !== "string") fail("drive", "expected the name of a control");
          (this[DRAFT].driven ??= []).push([control, freezeTree(snapshot(value, "drive"))]);
        };
      },
    },
    saves: {
      get saver() { return savers.here(); },
    },
    answers: {
      get arrived() { return this[DRAFT].came ?? null; },
    },
    background: {
      get signal() { return this[DRAFT].signal; },
      get again() { return !!this[DRAFT].again; },
      get exporting() { return !!this[DRAFT].exporting; },
      get watchFile() {
        return path => {
          if (typeof path !== "string" || !path.trim()) fail("watchFile", "expected the path of a file or a folder");
          const files = this[DRAFT].files ??= new Map(), file = resolve(path);
          if (!files.has(file)) files.set(file, disk.stamp(file));
          return file;
        };
      },
      get againIn() {
        return seconds => {
          if (!(seconds >= 0)) fail("againIn", "expected a number of seconds");
          this[DRAFT].due = Math.min(this[DRAFT].due ?? Infinity, clocks.now() + 1000 * seconds);
        };
      },
      get warn() {
        return text => {
          if (typeof text !== "string" || !text.trim()) fail("warn", "expected a text");
          if (compiled || this[DRAFT].exporting) warned.push([watch.node?.id, text]);
        };
      },
    },
    remembers: {
      get changed() { return key => this[PAST] !== null && !sameValue(this[PAST].inputs[key], this[RAW][key]); },
      get rises() { return key => this[PAST]?.inputs[key] === false && this[RAW][key] === true; },
      get saveState() {
        return value => {
          const draft = this[DRAFT];
          draft.state = draft.mould?.copy(value) || snapshot(value, "saveState", true);
        };
      },
    },
    everyTick: {
      get tick() { return this[DRAFT].clock.tick; },
      get delta() { return this[DRAFT].clock.delta; },
      get simulationHz() { return this[DRAFT].clock.simulationHz; },
      get ticksFor() { return seconds => ticksFor(seconds, this.simulationHz); },
      get rest() { return () => { this[DRAFT].rest = true; }; },
      get recordTrace() {
        if (this[DRAFT].quiet) return unseen;
        const scalar = n => Array.isArray(n) ? n.map(scalar) : Number.isFinite(n) || typeof n === "boolean" ? n : null;
        return (input, output) => { this[DRAFT].point = [this.tick / this.simulationHz, scalar(input), scalar(output)]; };
      },
    },
  };

  class Past {
    #raw; #inputs; #outputs;
    constructor(raw, inputs, outputs) {
      this.#raw = raw;
      this.#inputs = inputs;
      this.#outputs = outputs;
      Object.freeze(this);
    }
    get inputs() { return this.#inputs(this.#raw.inputs); }
    get outputs() { return this.#outputs(this.#raw.outputs); }
    get config() { return this.#raw.config; }
    get state() { return this.#raw.state; }
  }

  function able(base, { remembers, background, speaker, drives, saves, everyTick, answers }, long) {
    const able = { every: true, background, speaker, drives, saves, everyTick, answers, remembers, short: !long };
    for (const [name, members] of Object.entries(abilities))
      if (able[name]) Object.defineProperties(base, Object.getOwnPropertyDescriptors(members));
    return base;
  }

  function contextOf(def, config, shapes, wants, gives) {
    const { remembers } = def, taken = longPorts(wants), given = longPorts(gives);
    const long = taken.length > 0 || remembers && given.length > 0;
    const [take, give] = [[wants, taken], [gives, given]].map(([specs, names]) => values =>
      lists.view(values, (value, name) => hand(specs[name], value), names, name => !tabled(specs[name])));
    function Context(inputs, clock, previous, draft) {
      this.inputs = long ? take(inputs) : inputs;
      if (remembers) this.previous = long && previous ? new Past(previous, take, give) : previous;
      if (long) {
        this[RAW] = inputs;
        this[PAST] = previous;
      }
      this[DRAFT] = draft;
      draft.clock = clock;
    }
    Context.prototype = able(Object.create(null, Object.getOwnPropertyDescriptors({ config, shapes, connected: def.connected })), def, long);
    return Context;
  }

  function swiftOf(def, config, shapes) {
    const base = able(Object.create(null, Object.getOwnPropertyDescriptors({ config, shapes, connected: def.connected,
      get [RAW]() { return this[DRAFT].inputs; },
      get [PAST]() { return this[DRAFT].last; },
    })), def, true);
    return (clock, draft) => {
      const context = Object.create(base, { [DRAFT]: { value: draft } }), given = { inputs: null, previous: null };
      draft.clock = clock;
      for (const name in base) given[name] = context[name];
      return given;
    };
  }

  function runNode({ def, Context }, inputs, outputs, clock, previous = null, draft = {}) {
    let value;
    sound.begin();
    if (watch.node) watch.node.draft = draft;
    try {
      value = def.execute(Object.freeze(new Context(inputs, clock, previous, draft)));
    } catch (error) {
      lists.settle();
      throw error;
    }
    if (def.background)
      return value.then(value => endRun(def, outputs, value, draft.loose), error => {
        lists.settle();
        throw error;
      });
    return endRun(def, outputs, value, draft.loose);
  }

  const spoiled = () => fail("inputs", "a node must not change a list that it gets. Change a copy, such as [...list]");

  function endRun(def, outputs, value, loose) {
    if (!lists.settle(def)) spoiled();
    return checkedOutputs(def, outputs, value, loose);
  }

  function checkedOutputs(def, outputs, value, loose) {
    if (value === null) return emptyOutputs(outputs);
    if (value === undefined)
      fail("outputs", "execute returned undefined. Did you forget to return a value?");
    if (typeof value.then === "function")
      fail("outputs", "expected a plain object, not a promise. Declare async execute() to run it in the background");
    if (typeof value !== "object" || Array.isArray(value)) {
      const names = Object.keys(outputs);
      const example = names.map(name => JSON.stringify(name) + ": value").join(", ");
      fail("outputs", "execute must return named outputs. Try return {" + example + "}");
    }
    try {
      return loose && simple(outputs, value) || checkedRecord(outputs, value, "outputs", true, loose);
    } catch (error) {
      for (const name in outputs) {
        const [first, ...outer] = holeIn(outputs[name], value[name])?.reverse() ?? [];
        if (first !== undefined) throw new Refused(`Item ${first} of ${outer.map(i => `item ${i} of `).join("")}“${sentence(name)}” is empty. If that is meant, give back withGaps(list).`);
      }
      throw error;
    }
  }

  function holeIn(spec, value) {
    if (spec.union) return spec.union.map(part => holeIn(part, value)).find(Boolean);
    if (!spec.items || !Array.isArray(value) || lists.isHoled(value)) return;
    const at = items.empties(spec.items) ? -1 : value.indexOf(null);
    if (at >= 0) return [at];
    for (const [i, item] of value.entries()) {
      const inner = holeIn(spec.items, item);
      if (inner) return [i, ...inner];
    }
  }

  function localValues(raw, locals, wired) {
    const values = { ...raw };
    for (const [key, value] of Object.entries(locals)) {
      if (!wired.has(key)) values[key] = value;
    }
    return values;
  }

  function shapeIn(value, exact) {
    if (value === null) return literal(null);
    if (isSound(value)) return "sound";
    if (typeof value !== "object") return exact || typeof value === "boolean" ? literal(value) : typeof value;
    if (value.mesh && buffers.has(value)) return { mesh: {} };
    if (value.texture && buffers.has(value)) return { texture: { width: value.texture.width, height: value.texture.height } };
    if (!Array.isArray(value) && !lists.isPacked(value)) return { fields: mapRecord(value, "value", () => "any") };
    const kinds = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i))
      .filter(item => item !== null).map(item => typeof item === "boolean" ? "boolean" : shapeIn(item));
    const [items = "any"] = kinds;
    return { length: value.length, items: kinds.every(kind => sameValue(kind, items)) ? items : "any" };
  }

  function misfit(label, spec, value) {
    const wrong = (type, item) => {
      try { return checkedValue(type, item, label, true) === undefined; } catch { return true; }
    };
    const parts = spec.fields ?? spec.mesh, within = spec.fields ? value : value?.mesh;
    if (parts && within && typeof within === "object" && !Array.isArray(within)) {
      const missing = Object.keys(parts).find(key => !parts[key].optional && !Object.hasOwn(within, key));
      if (missing) return `${label} needs “${missing}”, but it is missing.`;
      const bad = spec.fields && Object.keys(parts).find(key => Object.hasOwn(value, key) && wrong(parts[key].optional ?? parts[key], value[key]));
      if (bad) return misfit(`“${bad}” in ${label}`, parts[bad].optional ?? parts[bad], value[bad]);
    }
    if (spec.items && Array.isArray(value) && (spec.length === "*" || spec.length === value.length)) {
      const i = value.findIndex(item => item !== null && wrong(spec.items, item));
      if (i >= 0) return misfit(`item ${i} of ${label}`, spec.items, value[i]);
    }
    const exact = [spec, ...spec.union ?? []].some(type => type.literal != null);
    return `${label} needs ${inWords(spec)}, but ${inWords(shapeIn(value, exact))} arrived.`;
  }

  const forms = [value => value, lists.flat, lists.sole, value => lists.sole(lists.flat(value))];
  function fitted(spec, value, name) {
    if (typeof value !== "object" && spec.items && !spec.vector) value = lists.sole(value);
    let refused;
    for (const form of forms) try {
      return checkedValue(spec, form(value), name, true);
    } catch (error) {
      if (!(error instanceof TypeError)) throw error;
      refused ??= error;
    }
    throw refused;
  }

  function spreads(spec, value, name) {
    if (!Array.isArray(value) && !lists.isPacked(value)) return false;
    const [item] = Array.from({ length: Math.min(value.length, 100) }, (_, i) => lists.at(value, i)).filter(item => item !== null);
    if (item === undefined) return false;
    try { return fitted(spec, item, name) !== undefined; } catch { return spreads(spec, item, name); }
  }

  function admit(step, name, value) {
    if (value === null || !step.unsure.has(name)) return value;
    const seen = typeof value === "object" ? step.seen[name] ??= new WeakMap() : null;
    let result = seen?.get(value);
    if (!result) {
      try {
        result = { value: fitted(step.wants[name], value, name) };
      } catch (error) {
        if (!(error instanceof TypeError)) throw error;
        const way = spreads(step.wants[name], value, name) ? " A Pick in between gives it one at a time." : "";
        result = { error: sentenceOf(step.labels[name], step.wants[name], value, way) };
      }
      seen?.set(value, result);
    }
    if (result.error) throw result.error;
    return result.value;
  }

  function resolveValues(step, raw, refused) {
    const values = { ...step.fixed };
    for (let i = 0; i < raw.length; i++) {
      const [name] = step.wires[i];
      let value = step.flat.has(name) ? lists.flat(raw[i]) : raw[i];
      if (value !== null && step.single.has(name)) value = lists.sole(value);
      values[name] = step.parts.has(name) || typeof value !== "object" && !step.unsure.has(name) ? value
        : items.mend(step, name, value, refused);
    }
    return Object.freeze(values);
  }

  function settingsOf(def, config, look) {
    return def.view.length ? Object.freeze({ ...config, ...def.sees({ ...def.look, ...look }) }) : config;
  }

  function regard(step, look) {
    step.settings = settingsOf(step.def, step.config, look);
    step.layout = undefined;
    if (step.displayTimeout) retry(step, "displayTimeout");
    return step;
  }

  function buildPlan(order, changed, previous) {
    const entries = new Map(changed.map(entry => [entry.id, entry]));
    const plan = new Map();
    for (const id of order) {
      const old = previous?.plan.get(id);
      const entry = entries.get(id);
      if (!entry) {
        plan.set(id, old ?? fail(id, "missing plan entry"));
        continue;
      }
      if (!entry.kind) {
        plan.set(id, regard(old ?? fail(id, "missing plan entry"), entry.look));
        continue;
      }
      const { kind, sources, actual: shapes, feedback, unsure = [], single = [], flat = [], spread = [], interface: spec } = entry;
      const { config, variadic } = spec, inputs = mapRecord(spec.inputs, "inputs", wanted), outputs = mapRecord(spec.outputs, "outputs", common);
      const def = { ...definitions.get(kind), connected: Object.freeze(Object.keys(sources)) };
      const bindings = Object.keys(inputs).map((name) => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      shut(config, def.hidden);
      freezeTree(shapes);
      const self = { def, Context: contextOf(def, config, shapes, inputs, outputs) };
      const draws = feedback != null || !!def.remembers, holds = !def.background && (draws ||
        def.delay !== undefined && (Object.hasOwn(sources, def.delay) || spec.locals?.[def.delay] !== 0));
      function run(values, clock, previous, draft) {
        const result = runNode(self, values, outputs, clock, previous, draft);
        if (holds) pictures.hold(result, draws);
        if (def.remembers && draft.state) pictures.hold(draft.state, true);
        return result;
      }

      const calm = !def.background && !def.speaker && !def.drives && !def.saves && !def.connect, stateless = calm && !holds && !def.everyTick;
      const signature = JSON.stringify([kind, sources, spec, shapes, spread, single, flat]);
      const reusable = old?.signature === signature ? old : undefined;
      const settings = settingsOf(def, config, entry.look);
      const locals = freezeTree(spec.locals ?? {});
      const wired = new Set(def.connected);
      const step = {
        id, kind,
        feedback,
        spread,
        wants: inputs,
        labels: spec.labels.inputs,
        roles: spec.roles ?? {},
        bindings,
        wires: bindings.filter(([, from]) => from),
        fixed: localValues(Object.fromEntries(bindings.map(([name]) => [name, null])), locals, wired),
        def,
        swift: calm && def.delay === undefined && spread.length === 1 &&
          !(def.remembers && longPorts(inputs).some(name => !spread[0].includes(name))) && swiftOf(def, config, shapes),
        alone: stateless ? run : undefined,
        locals,
        wired,
        parts: new Set(spread.flat()),
        unsure: new Set(unsure),
        single: new Set(single),
        flat: new Set(flat),
        seen: Object.create(null),
        delaySource: def.delay === undefined ? undefined : sources[def.delay],
        run,
        signature,
        sink: Object.keys(outputs).length === 0 && !def.window || def.saves,
        layout: reusable && sameValue(reusable.settings, settings) ? reusable.layout : undefined,
        clockTick: reusable?.clockTick,
        timeout: reusable?.timeout,
        displayTimeout: reusable?.displayTimeout,
        past: reusable?.past,
        media: reusable?.media ?? { timed: false, last: null, look: def.preview === old?.def.preview ? old?.media.look : undefined },
        variadic,
        config,
        settings,
        shapes,
        outputs,
        entry,
      };
      if (def.delay !== undefined) step.run = items.later(step, run);
      if (spread.length) step.run = items.spread(step, step.run);
      plan.set(id, step);
    }
    let index = 0;
    for (const step of plan.values()) step.index = index++;
    return plan;
  }

  function sizeOf(value, held = false) {
    if (typeof value === "string") return 24 + value.length * 2;
    if (value === null || typeof value !== "object") return 8;
    if (lists.isPacked(value)) return lists.sizeOf(value, sizeOf);
    if (buffers.has(value)) {
      return held && value.texture ? 32 : pictures.bytesOf(value);
    }
    if (lists.isTable(value)) return sizeOf(lists.tableOf(value), held);
    let bytes = 32;
    if (Array.isArray(value)) {
      for (const item of value) bytes += sizeOf(item, held);
    } else {
      for (const key of Object.keys(value)) bytes += 16 + key.length * 2 + sizeOf(value[key], held);
    }
    return bytes;
  }

  function kept(value, prior) {
    if (!prior || value === prior) return value;
    let copy;
    for (const name in value) {
      const list = lists.adopt(value[name], prior[name]);
      if (list !== value[name]) (copy ??= { ...value })[name] = list;
    }
    return copy ?? value;
  }

  function excuse(draft, error, clock, ticks = 0) {
    const text = trace(error);
    if (error?.passing) draft.passing = { error: text, late: error.passing === "late", until: clock ? clock.tick + Math.max(ticks, clock.simulationHz / 2) : 0 };
    return text;
  }

  const TRIES = 7;

  function goOn(quietly = false) {
    const { draft, clock } = watch.node ?? {}, late = !quietly || !draft?.ticking;
    if (!draft || !clock) return false;
    if (late || !draft.passing) draft.passing = { late, partly: late, until: clock.tick };
    return true;
  }

  const drawn = {
    get last() { return watch.node?.draft?.drawn; },
    set last(value) { if (watch.node?.draft) watch.node.draft.drawn = value; },
  };

  function stillWaits(passing, old, tick) {
    if (!passing?.late) return false;
    if (passing.partly) return true;
    passing.times = 1 + (old?.passing?.times ?? 0);
    if (passing.times > TRIES) return false;
    passing.until = tick;
    return true;
  }

  function evaluate(step, raw, old, clock, strict, state) {
    const refused = [], inputs = resolveValues(step, raw, refused);
    if (step.def.connect && !step.def.answers) {
      const sample = { raw, inputs, value: old?.value ?? emptyOutputs(step.outputs) };
      try {
        if (refused.length) throw refused[0];
        pictures.land(inputs);
        sample.rows = step.spread.length ? items.rows(step, inputs) : [inputs];
      } catch (error) {
        if (strict) throw strictly(step, error);
        sample.error = trace(error);
      }
      return sample;
    }
    if (step.def.background && !strict && refused.length)
      return { raw, inputs, value: emptyOutputs(step.outputs), error: trace(refused[0]), refused: true };
    const last = () => old ? items.carried(step, old.value, old.inputs, inputs) : emptyOutputs(step.outputs);
    if (step.def.background && !strict)
      return { raw, inputs, value: last(), error: old?.error, job: old?.job ?? { id: step.id } };
    if (step.def.heavy && !strict && !refused.length && sizeOf(inputs, true) >= step.def.heavy)
      return { raw, inputs, value: last(), error: old?.error, job: old?.job ?? { id: step.id }, previous: old?.previous ?? null };
    const start = probe.on ? probe.now() : 0;
    const previous = old?.previous ?? null, spread = step.spread.length > 0, delays = step.def.delay !== undefined;
    const draft = { state: previous?.state ?? null, came: old?.came, drawn: old?.drawn, ticking: state.ticking, rest: false };
    if (spread) draft.fresh = !!(old?.timed || step.media.timed || state.force);
    if (delays) [draft.waits, draft.full] = [new Map(), state.full];
    const { tick } = clock;
    let timeout;
    if (step.timeout) {
      if (mustWait(step, raw, old, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    enter(step, raw, { clock });
    step.media.last = watch.node;
    if (!step.def.background) sound.enter(step.id);
    clocks.enter(tick, clock.simulationHz);
    try {
      if (refused.length) throw refused[0];
      if (timeout) throw new Retold(timeout.error);
      const value = step.def.background ? background.wait(step, inputs, clock, draft, previous)
        : Object.freeze(kept(step.run(inputs, clock, previous, draft), old?.value));
      if (strict && draft.fault) throw new Retold(draft.fault);
      let tracePoints = old?.traced === items.picks ? old.tracePoints : undefined;
      if (!strict && draft.point) {
        const points = tracePoints ?? [];
        const left = draft.point[0] - TRACE_SECONDS;
        let first = Math.max(0, points.length - 511);
        while (first + 1 < points.length && points[first + 1][0] <= left) first++;
        tracePoints = points.slice(first);
        tracePoints.push(draft.point);
      }
      const still = stillWaits(draft.passing, old, tick);
      const passing = draft.passing ?? (old?.passing?.until > tick ? old.passing : undefined);
      return {
        raw, inputs, value, waits: draft.waits, error: still ? undefined : draft.fault ?? passing?.error, passing,
        tick, timed: clocks.leave() || !!draft.timed, tracePoints, traced: items.picks, told: draft.told, played: draft.played, driven: draft.driven, drawn: draft.drawn, rest: draft.rest,
          ...step.def.answers && { came: old?.came, rows: spread ? items.rows(step, inputs) : [inputs] },
        previous: step.def.remembers || spread || delays
          ? Object.freeze({ inputs, outputs: value, config: step.config, state: draft.state }) : null,
      };
    } catch (error) {
      if (strict) throw strictly(step, error);
      const timed = clocks.leave(), text = excuse(draft, error, clock), still = stillWaits(draft.passing, old, tick);
      return { raw, inputs, previous: error?.passing === "gone" ? null : previous, tick, timed: timeout ? timeout.timed : timed, value: (delays || still) && old ? old.value : emptyOutputs(step.outputs),
        tracePoints: old?.tracePoints, traced: old?.traced, told: still ? old?.told : undefined, error: still ? undefined : timeout?.error ?? text, timeout, passing: draft.passing, drawn: old?.drawn };
    } finally {
      if (probe.on) probe.add("execute", step.id, start);
      sound.leave();
      leave(null);
    }
  }

  const pictures = makePictures({ lists, light, buffers, sheet, watch, Undrawn, Retold, trace, fail, goOn, drawn });
  const items = makeItems({ lists, rowsOf, mustMatch, sameValue, sizeOf: value => sizeOf(value, true), emptyOutputs, ticksFor, freezeTree, excuse, admit, valued, hand, spoiled, hold: pictures.hold, spot: sound.spot, disk, clocks });
  const crowded = (count, bytes) => count >= 65536 || bytes >= 128 * 1024 * 1024;
  const Simulation = makeScheduler({
    evaluate, resolveValues, sameValue, emptyOutputs, portioned, items, each, holds: step => io.holds(step), awake: id => io.awake(id), begin(clock) { moment = clock; }, tidy, crowded,
  });
  let compiled;

  function tidy(sim, state) {
    pictures.tidy([{ plan: sim.plan, state }, ...[live, compiled].filter(Boolean)],
      [grabbed?.inputs ?? null, ...exposed.values().flatMap(ports => ports.values()), ...savers.holds()]);
  }

  function compile(order, entries, hz) {
    compiled = new Simulation(buildPlan(order, entries), hz, undefined, true);
    compiled.began = clocks.date();
    const beats = [];
    warned.length = 0;
    pictures.patient("export");
    film.patient(true);
    savers.still();
    sound.reset();
    const attempt = time => {
      try {
        return compiled.advance(time, { strict: true, limit: compiled.sounds ? 1 : Infinity, observe: time != null });
      } catch (error) {
        return { error };
      }
    };
    return time => withFreshBuffers(() => {
      const sim = compiled, { speakers, wanted } = sim;
      for (;;) {
        const { state, progress, error } = attempt(time), wants = sound.wants();
        film.flush(ranAt(sim));
        if (wants.length) return JSON.stringify({ wants, beats: beats.splice(0), warned: warned.splice(0) });
        if (error) throw error;
        if (progress.steps) beats.push(...sounds({ state, speakers }));
        if (progress.reached) {
          const values = Object.create(null);
          for (const [id, { value }] of state.observed ?? state.samples)
            if (!wanted) values[id] = lists.bare(expose(id, value));
            else if (wanted.node === id) values[id] = expose(id, { [wanted.port]: value[wanted.port] ?? null });
          const response = JSON.stringify({ values, wants, beats, warned });
          sim.state = state;
          beats.length = warned.length = 0;
          return response;
        }
        sim.state = state;
        if (sound.listens()) return JSON.stringify({ wants, beats: beats.splice(0), warned: warned.splice(0) });
      }
    });
  }

  function exportOnly(wanted, sound, shown) {
    const needed = feeders(compiled, wanted.node, sound), plan = new Map([...compiled.plan].filter(([id]) => needed.has(id)));
    for (const step of plan.values()) if (step.def.connect && Object.keys(step.outputs).length && !inFilm(step)) throw strictly(step, LIVE + "fixed value instead");
    const { hz, began } = compiled;
    exporting = true;
    compiled = Object.assign(new Simulation(plan, hz, undefined, true), { began, wanted });
    for (const [id, came] of Object.entries(shown)) if (plan.has(id)) compiled.state.samples.set(id, { came: freezeTree(came) });
  }

  function sameValue(a, b) {
    if (a === b || Object.is(a, b)) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    if (lists.isPacked(a) || lists.isPacked(b)) return lists.equal(a, b);
    if (Array.isArray(a)) {
      return Array.isArray(b) && a.length === b.length && a.every((v, i) => sameValue(v, b[i]));
    }
    if (Array.isArray(b)) return false;
    if (lists.isTable(a) && lists.isTable(b)) return sameValue(lists.tableOf(a), lists.tableOf(b));
    if ("resourceId" in a || "resourceId" in b) {
      if (buffers.has(a) || buffers.has(b))
        return buffers.has(a) && buffers.has(b) && a.resourceId === b.resourceId;
    }
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length &&
      keys.every((key) => Object.hasOwn(b, key) && sameValue(a[key], b[key]));
  }

  const received = (step, value) => step.spread?.length && !step.def.connect ? items.receive(step, value) : Object.freeze(checkedOutputs(step.def, step.outputs, value));
  const bulk = value => buffers.has(value) || lists.isPacked(value) || lists.isTable(value);
  const whole = value => bulk(value) || isSound(value);
  const io = makeIO({ lists, sameValue, sizeOf, emptyOutputs, trace, whole, crowded, outside: clocks.outside, wall: clocks.wall, outputs: received });

  function standalone(kind, config, given, draft) {
    const { config: settings, inputs: declared, locals, unused } =
      resolveInputs(kind, config, Object.keys(given));
    const values = Object.fromEntries(Object.entries(given).filter(([key]) => !unused.includes(key)));
    const raw = freezeTree(
      Object.fromEntries(
        Object.keys(declared).map((name) => [
          name,
          Object.hasOwn(values, name) ? values[name] : null,
        ]),
      ),
    );
    const def = definitions.get(kind);
    const wired = new Set(Object.keys(values));
    const inputs = Object.freeze(localValues(raw, locals, wired));
    for (const key of Object.keys(values)) {
      if (["any", "one"].includes(declared[key])) declared[key] = valueShape(values[key]);
      const variants = declared[key]?.union;
      if (variants?.every(s => s.items === "number" && Number.isInteger(s.length))) {
        if (values[key] === null) declared[key] = { literal: null };
        else if (Array.isArray(values[key])) {
          const branch = variants.find(s => s.length === values[key].length);
          if (branch) declared[key] = branch;
        }
      }
    }
    const [outputs] = resolveOutputs(def, settings, declared, Object.keys(values));
    const instance = { ...def, connected: Object.freeze(Object.keys(values)) };
    const clock = { tick: 0, delta: 0, simulationHz: defaultHz };
    if (def.background && spawn)
      return background.wait({ id: kind, def: instance, outputs, call: [kind, config, values] }, null, clock, {});
    return runNode({ def: instance, Context: contextOf(instance, settings, declared, declared, outputs) }, inputs, outputs, clock, null, draft);
  }

  function sounds({ state: { tick, samples }, speakers }) {
    const beat = sound.collect(tick, speakers.flatMap(({ id }) => samples.get(id)?.played ?? []));
    return beat ? [beat] : [];
  }

  function driven({ state: { samples }, drivers }) {
    const now = {};
    for (const { id } of drivers)
      for (const [control, value] of samples.get(id)?.driven ?? [])
        now[control] = Array.isArray(now[control]) && Array.isArray(value) ? [...now[control], ...value] : value;
    for (const control of refused.keys())
      if (!Object.hasOwn(now, control)) refused.delete(control);
    if (said && sameValue(said, now)) return [];
    said = now;
    return [now];
  }

  function faultOf(id) {
    return io.error(id) ?? pages.fault(id) ?? cameras.fault(id) ?? savers.fault(id) ?? live.state.samples.get(id)?.driven?.map(([control]) => refused.get(control)).find(Boolean);
  }

  function touch(news) {
    for (const [control, , trouble] of news) {
      if (!said || !Object.hasOwn(said, control)) continue;
      if (trouble) refused.set(control, trouble);
      else refused.delete(control);
      learned = true;
    }
    io.touch(news, id => (live.state.observed?.get(id) ?? live.glance(id))?.value ?? null);
  }

  const ranAt = ({ plan }) => id => {
    const step = plan.get(id);
    return step && (step.media.last?.start ?? 0);
  };

  function advance(time, options) {
    const news = film.news().union(eyes.news()).union(savers.news());
    if (news.size) revive(news);
    const batch = background.advance(live, time, options), { state, progress } = batch;
    for (const reels of [film, eyes, sound]) reels.flush(ranAt(live));
    const opening = sound.opening() + film.waiting() + (live.began == null ? savers.busy() : 0);
    live.state = state;
    if (savers.flush(ranAt(live))) pictures.flush();
    if (learned && !progress.steps) progress.io_changed = true;
    learned = false;
    if (opening || eyes.runs()) {
      progress.running = (progress.running ?? 0) + opening;
      progress.next ??= (state.tick + 1) / live.hz;
    }
    if (sound.follows()) progress.look = Math.min(progress.look ?? 1, 1);
    doors.soon();
    return progress;
  }

  let glanced = {};
  function inWindow(id) {
    const { state } = live, step = live.plan.get(id);
    if (!step) return;
    if (glanced.state !== state) glanced = { state };
    let samples = state.observed ?? state.samples;
    if (!samples.has(id)) samples = glanced[id] ??= live.watch([id]);
    const { image } = seen(step, samples.get(id))?.inputs ?? {};
    return certain([image], step, samples) ? { image, fit: step.def.window.fit } : undefined;
  }

  function lacks(step, samples, met = new Set()) {
    return step.wires.some(([, { node, port }]) => {
      const sample = samples.get(node);
      if (met.has(node) || sample?.value?.[port] != null) return false;
      met.add(node);
      return live.state.tick < 0 || !!(sample?.error ?? sample?.passing ?? faultOf(node)) || lacks(live.plan.get(node), samples, met);
    });
  }

  const certain = (values, step, samples) => !values.includes(undefined) && !(values.includes(null) && lacks(step, samples));

  function inCamera(id) {
    const { state: { observed, samples }, plan } = live, step = plan.get(id), { inputs } = seen(step, (observed ?? samples).get(id)) ?? {};
    if (!inputs) return;
    const { image } = inputs, { fit, ...ports } = step.def.camera, name = inputs[ports.name], on = inputs[ports.on];
    return certain([image, name, on], step, observed ?? samples) ? { image, on, name: name?.trim() || step.def.title, fit } : undefined;
  }

  let casting = {};
  function castingIds() {
    const { plan } = live;
    if (casting.plan !== plan) casting = { plan, ids: [...plan.values()].filter(({ def }) => def.camera).map(({ id }) => id) };
    return casting.ids;
  }

  function workedOut() {
    const { tick, edited, observed } = live.state;
    return tick < 0 || !edited || !!observed;
  }

  const noticed = () => { learned = true; };
  const doors = makeDoors({ clocks, trace, ready: workedOut, news: noticed, fitted(image, size, fit = graphics("resize.js").whole) {
    const picture = fit(image, size);
    if (!picture?.texture) fail("fit", "expected a picture");
    const remote = graphics("pass.js").remoteOf(picture);
    pictures.enlist(remote.desk);
    return remote;
  }, flush() {
    pictures.flush();
    tidy(live, live.state);
  } });
  const pages = makePages({ sharing, seen: inWindow, doors });
  const cameras = makeCameras({ ...reels, viewer, sameValue, seen: inCamera, ids: castingIds, news: noticed, doors });

  const learn = news => revive(sound.learn(news));

  function sentBy() {
    const ids = [...io.sent() ?? [], ...cameras.sent()];
    return ids.length ? ids : undefined;
  }

  function revive(ids) {
    const { state } = live, samples = new Map(state.samples);
    for (const id of ids) {
      const sample = samples.get(id);
      if (sample) samples.set(id, { ...sample, raw: undefined, timed: true });
    }
    live.state = { ...state, samples, observed: undefined, previews: undefined, edited: true };
    learned = true;
  }

  const background = makeBackground({
    io, clocks, probe, sameValue, emptyOutputs, portioned, freezeTree, trace, Retold, pack, unpack, opening, spawn, each, pictures, items, disk, kept, watch, warned,
    outputs: received,
    perform: ({ id, entry, call }, inputs, previous, draft) => call ? standalone(...call, draft)
      : buildPlan([id], [entry]).get(id).run(inputs, null, previous, draft),
  });
  let live = new Simulation(new Map(), defaultHz), learned = false, said;
  const refused = new Map();
  let published = new Map();

  function wireValue(value, depth = 0) {
    if (value === undefined) return "Unavailable";
    if (typeof value === "string") {
      const text = value.length > 120 ? value.slice(0, 120).toWellFormed() + "…" : value;
      return JSON.stringify(text);
    }
    if (value === null || typeof value !== "object") return String(value);
    if (isSound(value)) return "sound";
    if (lists.isTable(value)) value = lists.tableOf(value);
    if (buffers.has(value)) {
      if (value.texture) {
        const { width, height } = value.texture;
        return width + " × " + height;
      }
      return value.vertices + " vertices";
    }
    if (depth >= 3) return "…";
    const limit = depth ? 3 : 6;
    const child = (v) => wireValue(v, depth + 1);
    if (Array.isArray(value) || lists.isPacked(value)) {
      const items = Array.from({ length: Math.min(limit, value.length) }, (_, i) => child(lists.at(value, i)));
      if (value.length > limit) items.push("… +" + (value.length - limit));
      return "[" + items.join(", ") + "]";
    }
    const fields = [];
    for (const key in value) {
      if (!Object.hasOwn(value, key)) continue;
      if (fields.length === limit) {
        fields.push("…");
        break;
      }
      fields.push(key.slice(0, 40) + ": " + child(value[key]));
    }
    return "{" + fields.join(", ") + "}";
  }

  function inputsOf(id) {
    const { samples, observed = samples } = live.state;
    const sample = observed.get(id) ?? live.glance(id);
    return seen(live.plan.get(id), sample)?.inputs ?? {};
  }

  const works = (step, sample) => background.busy(step, sample) || !!sample?.passing?.late && !sample.error;

  function seen(step, sample) {
    if (!sample || !step?.spread.length)
      return step?.def.delay === undefined || !sample ? sample : { ...sample, delayWindow: sample.previous?.state?.window };
    return { ...sample, busy: works(step, sample),
      ...items.shown(step, sample.inputs, sample.value, sample.previous) };
  }

  function refresh(requested, time) {
    const visible = new Set(requested);
    const { state, progress, groups } = live.advance(time, { requested: [...requested, ...pages.ids()], observe: time != null });
    const samples = state.observed ?? state.samples;
    const errors = Object.create(null), updates = Object.create(null), next = new Map();
    for (const group of groups) {
      for (const { id } of group) {
        const sample = samples.get(id);
        if (!sample) continue;
        const error = sample.error ?? faultOf(id);
        if (error) errors[id] = error;
        const value = expose(id, sample.value);
        if (!visible.has(id)) continue;
        if (published.get(id) !== value) updates[id] = lists.bare(value);
        next.set(id, value);
      }
    }
    const removed = Array.from(published.keys()).filter((id) => !next.has(id));
    const response = JSON.stringify({ updates, removed, errors, animate: progress.next != null });
    live.state = state;
    published = next;
    doors.soon();
    return response;
  }

  const TRACE_SECONDS = 4;
  const scrolls = (points, cursor) => points?.at(-1)[0] > cursor - TRACE_SECONDS;
  const sent = { rows: new Map(), flowing: null, serial: 0, numbers: new WeakMap(), texts: new Map(), met: new WeakSet() }, BRIEFLY = 1024;

  const inPieces = item => written.has(item) || item !== null && typeof item === "object" && !(item.length > 1024) &&
    pictures.find(item) >= PIECE && Object.values(item).some(inPieces);

  const reads = (shows, port) => shows === true || shows.includes(port);
  const UNREAD = "shows of this node leaves out this port, so its display gets the size only";

  function mediaData(bytes, value, read, words) {
    if (value === null) return [null, words ? null : bytes(read instanceof Uint8Array ? read : new Uint8Array(serialize(read))), words ? read : undefined];
    if (value === false) try {
      return read ? [false, bytes(Array.isArray(read) ? spelled.get(read) ?? spell(read) : lists.numbersOf(read)), Array.isArray(read)] : [false, null, UNREAD];
    } catch (error) {
      return [false, null, trace(error)];
    }
    if (value.handle) {
      const { handle, width, height, format, data, error, note = error } = value;
      return [handle, data ? [width, height, format, bytes(data)] : null, note, !!error];
    }
    const samples = data => Object.fromEntries(Object.entries(columnsOf(data)).map(([k,v]) => [k,bytes(v)]));
    const data = buffers.get(value);
    if (data instanceof Undrawn) {
      if (!read) return [value, null, UNREAD];
      try {
        return [value, samples(data.read())];
      } catch (error) {
        return [value, null, trace(error), true];
      }
    }
    return [value, samples(data)];
  }

  const reportOf = (step, sample) => background.report(step, sample) ?? (step?.spread.length ? items.toldBy(step, sample?.previous?.state) : sample?.told) ?? null;
  const lookOf = (step, sample) => !sample || sample.error && !step?.spread.length ? undefined : step?.media.look;

  const SHARE = 1 / 8;
  function keepLook(step, { start, look, draft }, fault = null) {
    const at = clocks.wall(), took = at - start, cost = Math.min(took, step.media.look?.took ?? 0);
    step.media.look = { made: null, ...look, fault, at, took, cost, drawn: draft.drawn, late: !!draft.passing };
  }

  function lookAt(step, { raw, inputs, value }, report, { wait, count }) {
    const { id, def, settings: config, shapes, media: { look: old } } = step, { preview, connected } = def;
    const basis = [config, shapes, connected, inputs, value, report];
    if (old && !old.late && sameValue(old.basis, basis)) return;
    const rest = old && !wait ? old.cost * (sameValue(old.basis[0], config) ? count / SHARE : 1) : 0;
    if (clocks.wall() - old?.at < rest) return void (old.late = true);
    const open = (specs, values) => lists.view(values, (value, name) => hand(specs[name], value));
    const look = { basis }, start = probe.on ? probe.now() : 0;
    let fault;
    enter(step, raw, { clock: moment, draft: { drawn: old?.drawn }, look });
    try {
      const made = clocks.within(moment, () => snapshot(preview(Object.freeze({
        inputs: open(step.wants, inputs), outputs: open(step.outputs, value), config, shapes, connected, report,
      })) ?? null, "preview", true), () => {});
      if (!lists.settle(def)) spoiled();
      look.made = made;
    } catch (error) {
      lists.settle();
      fault = trace(error);
    }
    keepLook(step, watch.node, fault);
    leave(null);
    if (probe.on) probe.add("preview", id, start);
  }

  function wantedIn(id, step, { inputs, value, all }, facts, room) {
    const wanted = [], seen = new Set(), { shows } = step.def;
    const add = (path, room) => handle => {
      if (!handle.texture || seen.has(handle)) return;
      seen.add(handle);
      wanted.push([path + wanted.length, handle, room]);
    };
    for (const ports of [inputs, value]) for (const port in ports) if (reads(shows, port))
      pictures.find(ports === value ? cardTexture(id, ports[port]) : ports[port], add(port + ".", room));
    for (const ports of [all?.inputs, all?.outputs]) for (const port in ports) if (reads(shows, port))
      pictures.find(ports[port], add("all " + port + ".", pictures.roomFor(ports[port].length, room)));
    let count = 0;
    pictures.find(facts, ({ texture }) => { if (texture) count++; });
    pictures.find(facts, add("facts ", pictures.roomFor(count, room)));
    return wanted;
  }

  function drawPictures(visible, picks, wait, rooms) {
    const { samples, previews = samples, observed = previews } = live.state;
    items.pick(picks);
    pictures.sweep();
    const count = visible.filter(id => live.plan.get(id)?.def.preview).length;
    each(visible, id => {
      const step = live.plan.get(id), shows = step?.def.shows, looks = !!step?.def.preview;
      const sample = seen(step, observed.get(id)), old = sent.rows.get(id);
      if (!sample || !shows?.length && shows !== true && !looks) return;
      const known = old?.shows === shows ? old : null, report = reportOf(step, sample);
      if (looks && (!sample.error || step.spread.length)) lookAt(step, sample, report, { wait, count });
      const preview = lookOf(step, sample)?.made ?? null;
      const room = rooms ? rooms[id] ?? pictures.TINY : pictures.ROOM;
      if (known && pictures.fits(id, room) && !pictures.late(id) && known.inputs === sample.inputs && known.value === sample.value && known.report === report && known.preview === preview) return;
      pictures.follow(id, wantedIn(id, step, sample, [report, preview], room), wait, room);
      for (const [ports, before] of [[sample.inputs, known?.inputs], [sample.value, known?.value]])
        for (const port in ports) if (ports[port] !== before?.[port] && reads(shows, port)) pictures.find(ports[port], mold);
    });
    pictures.flush();
    tidy(live, live.state);
  }

  function mold(handle) {
    if (handle.desk) try { handle.read(); } catch {}
    const data = buffers.get(handle);
    if (handle.mesh) try { columnsOf(data instanceof Undrawn ? data.read() : data); } catch {}
  }

  function previewSnapshot({visible, inspect, layout, picks, fresh, last}) {
    items.pick(picks);
    if (fresh) {
      sent.rows.clear();
      sent.flowing = null;
    }
    sent.serial = Math.max(sent.serial, last);
    const { state } = live, samples = state.observed ?? state.previews ?? state.samples;
    const errors = Object.create(null), flowing = [];
    if (!layout) {
      const near = new Set(visible);
      for (const group of live.demand(inspect ? [...visible, inspect.node] : visible)) {
        for (const {id} of group) {
          const sample = samples.get(id);
          if (!sample) continue;
          const error = sample.error ?? faultOf(id) ?? (near.has(id) ? lookOf(live.plan.get(id), sample)?.fault : null);
          if (error) errors[id] = error;
          for (const port of Object.keys(sample.value)) {
            if (sample.value[port] !== null) flowing.push(id, port);
          }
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
    for (const id of visible) {
      const old = sent.rows.get(id), step = live.plan.get(id), sample = seen(step, samples.get(id));
      const inputs = sample?.inputs ?? null, value = sample?.value ?? null, points = sample?.tracePoints;
      const { delayWindow, item, all, busy = works(step, sample) } = sample ?? {};
      const shows = step?.def.shows, looks = pictures.shownIn(id), report = reportOf(step, sample), look = lookOf(step, sample), preview = look?.made ?? null;
      const error = sample?.error ?? faultOf(id) ?? look?.fault ?? null;
      late ||= pictures.late(id) || !!look?.late || busy && !step.storage && !step.def.background && !sample.job;
      if (old && old.looks.length === looks.list.length && old.looks.every((view, i) => view === looks.list[i]) &&
          old.delayWindow === delayWindow && old.points === points && old.shows === shows && old.busy === busy &&
          old.report === report && old.preview === preview && old.error === error && sameValue(old.item, item) && sameValue(old.inputs, inputs) &&
          sameValue(old.value, value) && sameValue(old.all, all)) {
        Object.assign(old, { inputs, value, all });
        continue;
      }
      const numbers = new Set(), groups = [inputs, value, all?.inputs, all?.outputs], parts = [inputs, value, all, report, preview];
      ports = new Set(groups.flatMap(group => Object.values(group ?? {})));
      const plain = pictures.isLight(report) && pictures.isLight(preview) && ports.values().every(pictures.isLight);
      const lent = (part, ...how) => lend(part, numbers, () => how);
      let read = shows;
      const text = JSON.stringify(parts, plain ? undefined : function (key, item) {
        if (this === inputs || this === value || this === all?.inputs || this === all?.outputs) read = reads(shows, key);
        else if (this === parts) read = item === report || item === preview;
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
        const data = buffers.get(item), part = item.texture ? read && looks.parts.get(item) || pictures.blank(item, UNREAD)
          : data instanceof Undrawn && !read ? data : item;
        return "\0" + lent(part, item.texture ? part : item, read);
      }).slice(0, -1) + "," + JSON.stringify([points, delayWindow, busy, item, error]).slice(1);
      next.set(id, { inputs, value, points, delayWindow, shows, busy, item, all, report, preview, error, plain, text, media: [...numbers], looks: looks.list });
    }
    const blocks = [], counts = [];
    const contents = [];
    each([...media], ([number, item]) => {
      const first = blocks.length;
      const data = mediaData(a => blocks.push(a) - 1 - first, ...item);
      counts.push([blocks.length - first, !!data[0]?.texture]);
      contents.push([number, data]);
    });
    const json = '{"rows":[' + Array.from(next, ([id, row]) =>
      "[" + JSON.stringify(id) + "," + row.text + "," + JSON.stringify(row.media) + "," + row.plain + "]").join() + "]," +
      JSON.stringify({
        media: contents, blocks: counts,
        tick: Math.max(0, state.tick), errors,
        sample: inspect ? wireValue(samples.get(inspect.node)?.value[inspect.port]) : undefined,
        flowing: steady ? undefined : flowing, late,
      }).slice(1);
    for (const [id, { plain, text, ...row }] of next) sent.rows.set(id, row);
    if (!steady) sent.flowing = flowing;
    return blocks.length ? { json, blocks } : json;
  }

  const shown = { rows: new Map(), media: new Map(), lists: new Map(), displays: new Map(), parts: new Map(), counts: new Map(), dropped: [], serial: 0, pass: 0 };

  function release(used) {
    for (const part of used) {
      const entry = shown.counts.get(part);
      if (--entry.count) continue;
      shown.counts.delete(part);
      shown.parts.delete(entry.content);
      shown.dropped.push(part);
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
    if (!known || root !== was && known.pass !== sheet.pass && !known.used.every(number => shown.counts.has(number))) {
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
      sharedRoots.set(root, known = { copy: element(root, was, sharedRoots.get(was)?.copy), used, pass: sheet.pass });
    }
    for (const number of known.used) sheet.used.push(number);
    return known.copy;
  }

  function shareParts(widget, sheet) {
    const copy = { ...widget };
    if (widget.widget) copy.widget = shareParts(widget.widget, sheet);
    if (widget.children) copy.children = widget.children.map(child => shareParts(child, sheet));
    if (widget.root) copy.root = shareRoot(widget.root, sheet);
    return copy;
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
    clocks.enter(Math.max(0, tick), live.hz);
    const { begin, gesture, x, y, dx = 0, dy = 0 } = values ?? {};
    if (begin || gesture !== "drag" || grabbed?.id !== id || grabbed.name !== name)
      grabbed = { id, name, start: step.settings, from: { x, y }, dx, dy, touched: new Set() };
    const { start, touched } = grabbed;
    const event = { ...values, config: step.settings, start, ...edit && { first: step.def.config[values.binding] } };
    if (!edit) {
      if (event.rules?.words) event.text = toolkit.editedWords(event);
      else if (event.rules && ["type", "drag"].includes(event.gesture)) event.value = toolkit.editedNumber(event);
      if (event.path !== undefined) event.path = toolkit.readPath(event.path).map(part => /^(0|[1-9]\d*)$/.test(part) ? Number(part) : part);
      Object.assign(event, { from: grabbed.from, dx: dx - grabbed.dx, dy: dy - grabbed.dy });
      Object.assign(event, toolkit.hand(event));
      event.inputNames = step.bindings.map(([name]) => name);
      event.connected = step.def.connected;
      event.inputs = grabbed.inputs ??= lists.view(localValues(inputs(), step.locals, step.wired), (value, key) => tabled(step.wants[key]) ? hand(step.wants[key], value) : lists.open(value));
    }
    const updates = mapRecord(handler(freezeTree(event)), "action", snapshot);
    if (!edit && (Object.keys(updates).length || !event.dx && !event.dy)) for (const key of touched) if (!Object.hasOwn(updates, key)) updates[key] = start[key];
    const [, seen] = parted(updates, step.def.view);
    step.def.sees({ ...step.def.look, ...seen });
    for (const [key, value] of Object.entries(updates)) {
      if (!Object.hasOwn(step.settings,key)) fail("action","unknown setting " + key);
      if (step.wired.has(key) && Object.hasOwn(step.locals,key) || sameValue(value, step.settings[key])) delete updates[key];
      else touched.add(key);
    }
    return updates;
  }

  const BRIEF = 50;
  let held, foresees;
  function steer(id, { begin, steps }, tick) {
    const { cache } = shown.rows.get(id) ?? {};
    if (begin) [held, foresees] = [live.plan.get(id), true];
    if (held?.id !== id || !cache) fail(id, "no sample to draw the control from");
    for (const [name, event] of steps)
      held = withSettings(held, name === null ? event : act(held, name, event, tick, () => cache.inputs));
    const inputs = Object.freeze(localValues(cache.inputs, held.locals, held.wired));
    return { step: held, cache: Object.freeze({ ...cache, inputs }) };
  }

  function foresee({ step, cache }, tick) {
    if (!foresees || !step.alone || step.run === live.plan.get(step.id)?.run || cache.all || cache.error || JSON.stringify(step.outputs).includes('"sound"') ||
        pictures.isCarrier(step)) return { step, cache };
    const draft = {};
    enter(step, undefined, {});
    clocks.enter(tick, live.hz);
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

  const showsClock = () => live.plan.values().some(step => step.clockTick !== undefined);

  function joined(text) {
    if (!shown.lists.has(text)) {
      const read = JSON.parse(text), numbers = read.columns ?? read, parts = numbers.map(number => shown.media.get(number));
      shown.lists.set(text, [numbers, read.columns ? unposted({ ...read, columns: parts }) : Object.freeze(lists.mark([].concat(...parts)))]);
    }
    return shown.lists.get(text)[1];
  }

  const lentPart = number => shown.media.get(Number(number));

  function paintSnapshot({fresh, whole, tick, playhead, visible, rows, media, motion, windows, held, panel, faces, ahead}, blocks) {
    if (fresh) {
      for (const key of ["rows", "media", "lists", "displays", "parts", "counts"]) shown[key].clear();
      shown.dropped = [];
    }
    for (const [number, [handle, data, height, rgba], first] of media) {
      const bytes = s => blocks[first + s];
      const floats = s => new Float32Array(bytes(s).buffer);
      if (handle === null) {
        shown.media.set(number, data === null ? freezeTree(height) : settle(deserialize(bytes(data)), lentPart));
        continue;
      }
      if (handle === false) {
        shown.media.set(number, data === null ? { desk: true, read: () => fail("points", height) }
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
        buffers.set(handle, new pictures.Seen(view, height, rgba));
      } else buffers.set(handle, data === null ? new Undrawn(() => fail("mesh", height), 0)
        : handle.mesh ? Object.fromEntries(Object.entries(data).map(([k,v]) => [k,floats(v)])) : floats(data));
      shown.media.set(number, freezeTree(handle));
    }
    for (const [id, [inputs, value, all, report, preview, tracePoints, delayWindow, busy, item, error], numbers, plain] of rows) {
      const revive = item => {
        if (typeof item === "string") return !item.startsWith("\0") ? item
          : item[1] === "\0" ? item.slice(1) : item[1] === "[" || item[1] === "{" ? joined(item.slice(1))
          : shown.media.get(Number(item.slice(1)));
        if (Array.isArray(item)) return lists.mark(item.map(revive));
        return item && typeof item === "object" ? Object.fromEntries(Object.entries(item).map(([k,v]) => [k,revive(v)])) : item;
      };
      const read = plain ? item => item : revive;
      shown.rows.set(id, {
        cache: inputs && freezeTree({inputs:read(inputs), value:read(value), tracePoints:tracePoints ?? undefined, delayWindow, busy, item:item ?? undefined, all:all ? read(all) : undefined, report:read(report), preview:read(preview), error}),
        media: numbers,
      });
    }
    if (rows.length && shown.media.size) {
      const used = new Set();
      for (const row of shown.rows.values()) for (const number of row.media) used.add(number);
      for (const number of shown.media.keys()) if (!used.has(number)) shown.media.delete(number);
      for (const [key, [numbers]] of shown.lists) if (!numbers.every(number => used.has(number))) shown.lists.delete(key);
    }
    const cursor = Math.max(tick, Simulation.tickAt(playhead ?? 0, live.hz)) / live.hz;
    const steered = ahead && foresee(watch.limit(() => steer(visible[0], ahead, tick)), tick);
    const staged = new Map(), painted = [];
    const now = clocks.wall();
    let animate = false, transitioning = false, settling = false;
    const pass = ++shown.pass, number = data => {
      const content = data instanceof Print ? data : JSON.stringify(data);
      let number = shown.parts.get(content) ?? staged.get(content);
      if (number === undefined) staged.set(content, number = ++shown.serial);
      return number;
    };
    each(visible, id => {
      const pulled = ahead !== undefined || id === held, opened = panel?.node === id ? panel.key : null;
      const { step, cache } = steered ?? { step: live.plan.get(id), cache: shown.rows.get(id)?.cache };
      const old = shown.displays.get(id), asked = faces?.[id];
      const points = cache?.tracePoints;
      if (points?.length > 1 && scrolls(points, cursor)) animate = true;
      if (old && !old.moving && old.step === step && old.settings === step.settings && old.cache === cache && old.toolkit === toolkit && sameValue(old.windows, windows) && old.pulled === pulled && old.opened === opened && sameValue(old.asked, asked) &&
          old.timeout === step.displayTimeout && !(old.until <= now)) {
        settling ||= old.until !== undefined;
        return;
      }
      const start = probe.on ? probe.now() : 0;
      const frame = { now, moving: false, still: motion === false, ...old?.step.kind === step.kind && { tracks: old.tracks, view: old.view, beside: asked && old.beside } };
      const lacking = pictures.missing.length, display = describe(step, cache, tick, cursor, frame, windows, pulled, opened, asked);
      if (pictures.missing.length > lacking) {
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
          panel: display.panel?.surface ? { ...display.panel, surface: shareParts(display.panel.surface, sheet) } : display.panel,
          faces: display.faces?.map(face => ({ ...face, widget: shareParts(face.widget, sheet) })),
        } : display);
      painted.push([id, {
        step, settings: step.settings, cache, toolkit, windows, pulled, opened, asked, timeout: step.displayTimeout, text, used: sheet.used, roots: sheet.roots,
        tracks: frame.tracks, view: frame.view, beside: frame.beside, until: frame.until,
        moving: moving || display.error !== undefined || step.clockTick !== undefined || !!step.layout?.animation || !!step.layout?.traced,
      }]);
      if (probe.on) probe.add("display", id, start);
    });
    for (const [content, number] of staged) {
      shown.parts.set(content, number);
      shown.counts.set(number, { content, count: 0 });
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
    for (const [content, number] of staged) {
      if (typeof content === "string") parts.push("[" + number + "," + content + "]");
      else {
        prints.push([number, content.number]);
        if (content.number === undefined) contents.push(content.bytes);
      }
    }
    const { dropped } = shown;
    shown.dropped = [];
    const json = '{"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":' + JSON.stringify(prints) + ',"dropped":' + JSON.stringify(dropped) + ',"missing":' + JSON.stringify([...new Set(pictures.missing.splice(0))]) +
      ',"animate":' + animate + ',"transitioning":' + transitioning + ',"settling":' + settling + ',"awake":' + showsClock() + "}";
    return contents.length ? { json, blocks: contents } : json;
  }

  function apart(frame, make) {
    if (!frame) return make();
    const { now, still } = frame;
    motionFrame = frame.beside = { now, still, moving: false, tracks: frame.beside?.tracks };
    try { return make(); } finally {
      frame.moving ||= motionFrame.moving;
      motionFrame = frame;
    }
  }

  function describe(step, cache, tick = Math.max(0, live.state.tick), cursor = tick / live.hz, frame, windows, pulled = false, opened = null, asked) {
    if (!step) fail("display", "unknown node");
    const { settings: config, shapes, outputs, bindings } = step;
    const display = step.def.display ?? (context => toolkit.defaultDisplay(context, key => step.def.rules[key]?.kind ?? step.wants[key], sentence));
    const busy = cache?.busy ?? works(step, cache);
    const facts = {
      busy, item: cache?.all?.at ?? 0, report: cache?.report ?? reportOf(step, cache), preview: cache?.preview ?? null, error: reason(cache?.error ?? faultOf(step.id)),
      windows: { monitors: windows?.monitors ?? [], open: windows?.open[step.id] ?? null }, pulled, opened,
    };
    const panel = opened === null ? undefined : { name: opened };
    const input = name => cache?.inputs[name] ?? null;
    const result = (name) => cache?.value?.[name] ?? null;
    const whole = (side, name) => cache?.all ? cache.all[side][name] ?? [] : [side === "inputs" ? input(name) : result(name)];
    const { displayTimeout } = step;
    if (displayTimeout) {
      displayTimeout.cache ??= cache;
      displayTimeout.waiting = displayTimeout.cache !== cache && displayTimeout.wait < Infinity;
      if (!displayTimeout.waiting || clocks.wall() < displayTimeout.until) {
        step.clockTick = undefined;
        return { widgets: [], panel, error: displayTimeout.error, busy: busy || undefined };
      }
      retry(step, "displayTimeout");
    }
    motionFrame = frame;
    mediaErrors = step.layout?.mediaErrors ?? new Set();
    let { clockTick } = step;
    enter(step, undefined, { display: true, cache });
    clocks.enter(tick, live.hz);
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
        const known = key => {
          if (typeof key !== "string" || !Object.hasOwn(outputs, key)) fail("display", "unknown output " + key);
        };
        const output = key => {
          known(key);
          const value = result(key);
          results.set(key, value);
          return value?.texture ? cardTexture(step.id, value) : hand(step.outputs[key], value);
        };
        const everyItem = (side, key) => {
          if (!step.def.all.includes(key)) fail("display", `to read every item of ${key}, add it to the list "all" of the node`);
          const value = whole(side, key);
          wholes.push([side, key, value]);
          return lists.lend(value);
        };
        output.all = key => {
          known(key);
          return everyItem("outputs", key);
        };
        const ports = Object.fromEntries(
          bindings.map(([key, source]) => [
            key,
            Object.freeze({
              connected: !!source,
              required: !step.roles[key],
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
          config, ports: Object.freeze(ports), output, accent:step.def.accent,
          get busy() { return told.busy = facts.busy; },
          get item() { return told.item = facts.item; },
          get report() { return told.report = facts.report; },
          get preview() { return told.preview = facts.preview; },
          get error() { return told.error = facts.error; },
          get windows() { return told.windows = facts.windows; },
          hold(view, fits) {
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
        const free = port => !anchors.input.has(port), row = port => ui.ports(ui.readout(ui.input(port)), { input: port });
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
        const own = surface, faces = asked && apart(frame, () => asked.flatMap(ask => {
          const part = parts.find(({ key }) => key === ask.key);
          if (!part) return [];
          const { widget, least } = toolkit.alone(toolkit.within(grown, part.path), ask.room, context), copy = snapshot(widget, "display");
          open(copy);
          return [{ ...ask, least, widget: copy }];
        }));
        if (faces) lists.settle(step);
        step.layout = { widgets, surface: own, parts, asked, faces, mediaErrors, facts: told, moving: frame?.moving, until: frame?.until, traced: scrolls(cache?.tracePoints, cursor), tracksDelay, window, animation, reads: [...reads], results: [...results], wholes };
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
        if (value?.texture && !reads(step.def.shows, key)) return wireValue(value);
        return lists.isPacked(value) && value.length > 12 ? plural(value.length, "item") : lists.open(value);
      };
      const shape = ({ kind, key }) => (kind === "input" ? shapes : outputs)[key];
      const env = { config, read, shape, ...data };
      const widgets = editorUi ? step.layout.widgets.map((widget, i) => toolkit.lower(widget, env, String(i))) : step.layout.widgets;
      if (panel) panel.surface = step.layout.surface;
      const { parts, faces } = step.layout;
      const lowered = faces && apart(frame, () => faces.map(face => ({ ...face, widget: toolkit.lower(face.widget, env, "~" + face.key) })));
      return { widgets, panel, parts, faces: lowered, ...data, item: cache?.item, media_error: [...mediaErrors].join("\n\n") || undefined, busy: busy || undefined };
    } catch (error) {
      lists.settle();
      return { widgets: [], panel, item: cache?.item, error: trace(error),
        media_error: [...mediaErrors].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = mediaErrors = cardError = undefined;
      step.clockTick = clocks.leave() ? tick : clockTick;
      leave(null);
    }
  }

  return (payload, module) => {
    const [operation, arg, config, values, extra, more] = payload;
    switch (operation) {
      case "installUi": {
        const next = compileUi(arg);
        if (!next.ui || !next.gp || typeof next.lower !== "function" || typeof next.compose !== "function")
          fail("ui", "invalid toolkit");
        toolkit = next;
        editorUi = config ?? editorUi;
        for (const step of live.plan.values()) {
          step.layout = undefined;
          step.displayTimeout = undefined;
        }
        return;
      }
      case "uiAction": {
        const step = live.plan.get(arg) ?? fail("action", "unknown node " + arg);
        return JSON.stringify(act(step, config, values, live.state.tick, () => inputsOf(arg)));
      }
      case "disable": {
        const step = live.plan.get(arg);
        if (step) disable(step, { display: config }, true);
        return;
      }
      case "clearBuffers":
        exposed.clear();
        compiled = undefined;
        pictures.patient("tick");
        film.patient(false);
        exporting = false;
        return;
      case "buffer": {
        let buffer;
        each([exposed.get(arg)?.get(config)], handle => { buffer = bufferFor(handle, values); });
        return buffer instanceof Float16Array ? Float32Array.from(buffer) : buffer;
      }
      case "picture": return picture(arg, config);
      case "photo": return photo(arg, config);
      case "feeds": return feeds(arg);
      case "check": return JSON.stringify(checked(arg, config, values));
      case "clearDefinition":
        lastDefinition = null;
        return;
      case "register":
        return register(arg, module.default, payload);
      case "recoverPorts":
        return recoverPorts();
      case "misfits":
        return JSON.stringify(misfits(arg, config));
      case "inputs":
        return JSON.stringify(resolveInputs(arg, config, values, extra));
      case "outputs": {
        const def = definitions.get(arg), [ports, words] = resolveOutputs(def, config, values, extra, more);
        return JSON.stringify([ports, printLabels(def.labels({ config, connected: extra }).outputs, ports), words]);
      }
      case "execute":
        return withFreshBuffers(() => JSON.stringify(lists.bare(expose(arg, standalone(arg, config, values)))));
      case "look":
        regard(live.plan.get(arg) ?? fail(arg, "unknown node"), config);
        return;
      case "previewPlan":
        live.plan = buildPlan(arg, config, live.hz === values ? live : undefined);
        live.hz = values;
        forgetRows(live.plan);
        return;
      case "forget":
        film.reset();
        eyes.reset();
        live.plan = new Map();
        forgetRows(live.plan);
        return;
      case "draw": return drawPictures(arg, config, values, extra);
      case "snapshot": return previewSnapshot(arg);
      case "paintSnapshot": case "paintAhead": return paintSnapshot(arg, config);
      case "live": {
        exposed.clear();
        const prior = live.hz === values ? live : undefined;
        const next = new Simulation(buildPlan(arg, config, prior), values, prior);
        if (!prior) {
          io.sync();
          published.clear();
        }
        live = next;
        forgetRows(live.plan);
        io.sync(live.plan);
        background.sync(live.plan, live.state);
        return;
      }
      case "preview": {
        const plan = buildPlan(arg.map(step => step.id), arg);
        return JSON.stringify(Object.fromEntries(Array.from(plan, ([id, step]) => [id, describe(step, undefined, 0)])));
      }
      case "portCap":
        return JSON.stringify(toolkit.portCap());
      case "refresh":
        return withFreshBuffers(() => refresh(arg, config));
      case "shutdown":
        io.sync();
        savers.end();
        return background.shutdown();
      case "settle":
        return background.settle(arg).then(String);
      case "serve":
        return background.serve(arg, config);
      case "reset":
        io.sync();
        io.sync(live.plan);
        for (const step of live.plan.values()) {
          step.timeout = step.displayTimeout = step.past = undefined;
        }
        live = new Simulation(live.plan, live.hz);
        background.sync(live.plan);
        sound.reset();
        film.reset();
        eyes.reset();
        savers.reset();
        listens = false;
        published.clear();
        exposed.clear();
        return;
      case "touch": return touch(arg);
      case "windows": return JSON.stringify(pages.arrange(arg));
      case "webcams": return JSON.stringify(cameras.lines());
      case "listens": return String(listens);
      case "perform":
        cameras.play(arg);
        return String([eyes, savers].map(devices => devices.play(arg)).some(Boolean));
      case "move":
        for (const { request } of definitions.values()) if (request[3]) request[3] = arg(request[3]);
        film.reset();
        return sound.move(arg);
      case "learn": return learn(arg);
      case "hear": return sound.receive(arg, config, values);
      case "advance": {
        exposed.clear();
        const progress = advance(arg, config);
        return JSON.stringify({ ...progress, beats: progress.steps ? sounds(live) : [], driven: progress.steps ? driven(live) : [], wants: sound.wants(), watched: io.watched(), sent: sentBy(), taken: savers.taken() });
      }
      case "play": {
        exposed.clear();
        const [slice, began, busy] = config, end = clocks.wall() + slice;
        Object.assign(live, { began, busy });
        if (extra) sound.receive(...extra, more);
        let steps = 0, io_changed = false;
        const beats = [], drives = [];
        for (;;) {
          const progress = advance(arg, { limit: 1, awake: values });
          steps += progress.steps;
          if (progress.steps) {
            beats.push(...sounds(live));
            drives.push(...driven(live));
          }
          io_changed ||= !!progress.io_changed;
          if (progress.reached || progress.listening || began !== null && (progress.running || sound.listens()) || clocks.wall() >= end)
            return JSON.stringify({ ...progress, steps, io_changed, beats, driven: drives, wants: sound.wants(), watched: io.watched(), sent: sentBy(), taken: savers.taken() });
        }
      }
      case "export": return exportOnly(arg, config, values);
      case "compile":
        exposed.clear();
        return compile(arg, config, values);
      default:
        fail(operation, "unknown operation");
    }
  };
};
