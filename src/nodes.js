(({
  simulation: makeScheduler, io: makeIO, background: makeBackground, items: makeItems, pictures: makePictures,
  lists, watch, api, defaultHz, probe, clocks, spawn,
}) => {
  const { audio, color, isDimension, isList, literal, mesh, struct, texture, tuple, ui, vector } = api;
  const definitions = new Map();
  let lastDefinition;
  let toolkit, editorUi = false;
  let motionFrame;
  let mediaErrors;
  let grabbed;
  Object.defineProperty(globalThis, Symbol.for("gemma.ui"), {get: () => toolkit});

  const images = new WeakMap();
  function pixelMatrix({ width, height, rgba: pixels }) {
    if (!(pixels instanceof Uint8Array) || pixels.length !== width * height * 4)
      fail("image", "invalid RGBA buffer");
    const image = { width, height, rgba: pixels };
    const rows = new Array(height);
    for (let y = 0; y < height; y++) {
      let cached;
      Object.defineProperty(rows, y, {
        enumerable: true,
        get() {
          const previous = cached?.deref();
          if (previous) return previous;
          const row = new Array(width), { rgba } = image;
          for (let x = 0, i = y * width * 4; x < width; x++, i += 4) {
            row[x] = Object.freeze([
              rgba[i] / 255,
              rgba[i + 1] / 255,
              rgba[i + 2] / 255,
              rgba[i + 3] / 255,
            ]);
          }
          Object.freeze(row);
          cached = new WeakRef(row);
          return row;
        },
      });
    }
    images.set(rows, image);
    return Object.freeze(rows);
  }

  class Undrawn {
    #make;
    #maker;
    #layered;
    #expired;
    constructor(make, size, samples = null, remote = null) {
      this.#make = make;
      this.remote = remote;
      this.size = size;
      this.samples = samples;
      if (make && watch.node?.raw) this.#maker = watch.node;
    }
    get layered() {
      return this.#layered ??= !!this.#maker?.raw.some(value => !isPlain(value));
    }
    get byteLength() {
      return this.samples || this.layered ? this.size : 0;
    }
    get origin() { return this.#maker?.raw; }
    #run(work) {
      const frame = this.#maker, maker = live.plan.get(frame?.id), expired = this.#expired ?? maker?.timeout?.error;
      if (expired) throw Error(expired);
      const reader = watch.node, own = frame && (reader?.id !== frame.id || reader.display), shut = reader?.shut;
      if (reader) reader.shut = false;
      if (own) enter(frame.step, frame.raw, { data: this });
      const start = probe.on ? probe.now() : 0;
      try {
        const result = own ? this.#shoot(frame, work) : work();
        if (own) finished++;
        return result;
      } finally {
        if (own) leave(reader);
        if (reader) reader.shut = shut;
        if (probe.on && maker && maker.id !== reader?.id) probe.add("execute", maker.id, start);
      }
    }
    #shoot(frame, work) {
      const { media } = frame.step;
      return clocks.within(media.last === frame ? moment : frame.clock, work, () => { media.timed = true; });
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
        if (!this.#run(() => this.remote.keep())) this.read();
        this.#maker = null;
        return;
      }
      if (this.layered) this.read();
    }
    glance(width, height, wait) {
      return this.#run(() => this.remote.glance(width, height, wait));
    }
    send() {
      return !!this.remote && this.#run(() => this.remote.send());
    }
    expire(error) { this.#expired = error; }
    failure() {
      try {
        this.read();
        return null;
      } catch (error) {
        if (!this.#maker && !this.failed) throw error;
        return this.failed ?? trace(error);
      }
    }
  }

  let finished = 0, now = 0, moment;
  function enter(step, raw, { clock, data, display = false, cache }) {
    watch.node = { step, id: step.id, raw, clock, data, display, shut: display, cache, start: now || clocks.wall(), inner: 0 };
    now = 0;
    watch.beat(2 * step.index + (display ? 2 : 1));
  }

  function leave(outer) {
    if (outer) outer.inner += clocks.wall() - watch.node.start;
    watch.node = outer;
    if (!outer) watch.beat(0);
  }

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
    const { data } = frame ?? {}, progress = data ?? finished;
    const guilty = frame && clocks.wall() - frame.start - frame.inner >= watch.budget;
    if (!guilty && !seen.has(progress)) {
      seen.add(progress);
      if (data) try { each([data], data => data.read()); } catch {}
      return;
    }
    const step = live.plan.get(frame?.id);
    if (!step) throw error;
    disable(step, { ...frame, timed });
    data?.expire(step.timeout.error);
  }

  const seconds = ms => Number((ms / 1000).toPrecision(2)) + " s";

  function disable(step, { display, raw, timed, cache }, stuck = false) {
    const key = display ? "displayTimeout" : "timeout", past = step.past?.[key], now = clocks.wall();
    const wait = stuck ? Infinity : past && now < past.until + past.wait ? 2 * past.wait : 5 * watch.budget;
    const error = step.id + (display ? ".display " : ".execute ") + (stuck ? "stopped responding, so the engine had to start again"
      : "timed out after " + seconds(watch.budget)) + ". It runs again when an input or a setting changes, or after Reset.";
    step[key] = { error, raw, timed, cache, wait, until: now + wait, moving: false, waiting: false };
  }

  function retry(step, key) {
    (step.past ??= {})[key] = step[key];
    step[key] = undefined;
  }

  const sameValues = (a, b) => a.every((value, i) => sameValue(value, b[i]));

  function mustWait(step, raw, old, { edited, ticking }) {
    const { timeout } = step;
    timeout.raw ??= raw;
    const same = sameValues(raw, timeout.raw), clock = timeout.timed || step.def.stateful;
    if (!same && old?.raw && !sameValues(raw, old.raw)) {
      if (edited && !(ticking && timeout.moving)) return false;
      if (!edited) timeout.moving = true;
    }
    timeout.waiting = (!same || clock) && timeout.wait < Infinity;
    return !timeout.waiting || clocks.wall() < timeout.until;
  }

  const buffers = new WeakMap();
  let nextResource = 0;
  function resource(spec, data, extra = {}) {
    const handle = freezeTree({ ...spec, ...extra, resourceId: ++nextResource });
    buffers.set(handle, data);
    return handle;
  }

  function extent(n, path, min = 0) {
    if (!Number.isInteger(n) || n < min || n > 0xffffffff) fail(path, "invalid dimension " + n);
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
    const key = Object.hasOwn(value, "texture") ? "texture" : "audio";
    exactKeys(value, [key], path);
    const options = record(value[key], path);
    const fields =
      key === "texture" ? ["format", "width", "height"] : ["channels", "sampleRate", "frames"];
    exactKeys(options, fields, path);
    for (const field of fields) {
      const v = options[field];
      if (field === "format") {
        if (!["rgba8", "r8", "r32f", "rgba16f"].includes(v)) fail(path, "expected rgba8, r8, r32f or rgba16f");
      } else if (v !== "*" && !isDimension(v)) {
        extent(v, path + "." + field, field === "frames" ? 0 : 1);
      }
    }
    return { [key]: { ...options } };
  }

  function packed(value, Type, path) {
    if (!(value instanceof Type) && !Array.isArray(value)) fail(path, "expected packed data");
    if (Array.isArray(value)) {
      for (const n of value) {
        if (
          !Number.isFinite(n) ||
          (Type === Uint8Array && (!Number.isInteger(n) || n < 0 || n > 255))
        )
          fail(path, "invalid sample");
      }
    }
    const copy = new Type(value);
    if (Type === Float32Array)
      for (let i = 0; i < copy.length; i++) if (!Number.isFinite(copy[i])) fail(path, "non-finite sample");
    return copy;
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
    if (Type === Float32Array)
      for (let i = 0; i < size; i++) if (!Number.isFinite(data[i])) fail(path, "non-finite sample");
    return data;
  }

  function createTexture(options, samples, preview) {
    const spec = mediaShape(texture(options), "texture");
    const { width, height, format } = spec.texture;
    const size =
      extent(width, "width", 1) * extent(height, "height", 1) * (format.startsWith("rgba") ? 4 : 1);
    const Type = format.endsWith("f") ? Float32Array : Uint8Array;
    const remote = samples?.desk ? samples : null;
    if (remote || typeof samples === "function") {
      if (remote) pictures.enlist(remote.desk);
      const draw = () => wellFormed(remote ? pictures.samplesOf(format, remote.read()) : samples(), Type, size, "texture").slice();
      const handle = resource(spec, new Undrawn(draw, size * Type.BYTES_PER_ELEMENT, null, remote));
      if (preview && watch.node) cardTextures.set(handle, { owner: watch.node.id, preview });
      return handle;
    }
    if (samples?.length !== size) fail("texture", "incorrect sample count");
    const data = packed(samples, Type, "texture");
    pictures.grow(data.byteLength);
    return resource(spec, data);
  }

  const colored = new WeakMap(), repainted = new WeakMap();
  function colors(gray) {
    const known = colored.get(gray);
    if (known) return known;
    const { width, height } = gray.texture, count = width * height;
    const data = new Undrawn(() => {
      let levels;
      try {
        levels = bufferFor(gray);
      } catch (error) {
        data.failed = trace(error);
        throw error;
      }
      const rgba = new Uint32Array(count);
      for (let i = 0; i < count; i++) rgba[i] = 0xff000000 + 0x10101 * levels[i];
      return new Uint8Array(rgba.buffer);
    }, 4 * count);
    const handle = resource(texture({ width, height }), data);
    colored.set(gray, handle);
    return handle;
  }

  function painted(spec, value) {
    if (value === null || typeof value !== "object") return value;
    if (spec.optional) return painted(spec.optional, value);
    if (spec.union) {
      const options = spec.union.map(member => painted(member, value)).filter(option => option !== undefined);
      return options.length && !options.includes(value) ? options[0] : value;
    }
    if (spec.texture) {
      const format = value.texture?.format;
      return format === spec.texture.format ? value : format === "r8" ? colors(value) : undefined;
    }
    const list = Array.isArray(value);
    if (list ? !spec.items && !spec.tuple : !spec.fields) return undefined;
    const known = repainted.get(value);
    if (known?.spec === spec) return known.copy;
    const part = (item, key) => painted((list ? spec.tuple?.[key] ?? spec.items : spec.fields[key]) ?? "any", item) ?? item;
    const copy = list ? lists.seal(value.map(part))
      : Object.freeze(Object.fromEntries(Object.entries(value).map(([key, item]) => [key, part(item, key)])));
    repainted.set(value, { spec, copy });
    return copy;
  }

  const paint = (step, name, value) => step.gray.has(name) ? painted(step.shapes[name], value) ?? value : value;

  function createAudio({ channels, sampleRate, ...rest }, samples) {
    extent(channels, "channels", 1);
    extent(sampleRate, "sampleRate", 1);
    const data = packed(samples, Float32Array, "audio");
    const frames = extent(data.length / channels, "frames");
    exactKeys(rest, [], "audio");
    return resource(audio({ channels, sampleRate, frames }), data);
  }

  function createMesh(attributes, columns, vertices) {
    const spec = mediaShape(mesh(attributes), "mesh");
    const widthOf = attr => attr === "number" ? 1 : attr.length;
    const build = columns => {
      exactKeys(record(columns, "mesh"), Object.keys(spec.mesh), "mesh");
      return Object.fromEntries(
        Object.entries(columns).map(([key, column]) => {
          const values = packed(column, Float32Array, "mesh." + key);
          const count = extent(values.length / widthOf(spec.mesh[key]), key);
          vertices ??= count;
          if (vertices !== count) fail(key, "inconsistent vertex count");
          return [key, values];
        }),
      );
    };
    if (vertices !== undefined || typeof columns === "function") extent(vertices, "vertices");
    const size = Object.values(spec.mesh).reduce((sum, attr) => sum + widthOf(attr), 0) * Float32Array.BYTES_PER_ELEMENT;
    const data = typeof columns === "function" ? new Undrawn(() => build(columns()), vertices * size) : build(columns);
    return resource(spec, data, { vertices });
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
      .filter(value => value?.texture?.format === "rgba8" && buffers.has(value));
    let view;
    each([handles], handles => { view = pictures.portrait(handles, wait, telling); });
    pictures.flush();
    return view ? { json: JSON.stringify([view.width, view.height]), blocks: [view.data] } : JSON.stringify(view === undefined ? "late" : null);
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

  function bufferFor(handle, attribute) {
    const data = buffers.get(handle);
    if (!data) fail("resource", "expected a live resource handle");
    if (handle.mesh && !Object.hasOwn(handle.mesh, attribute)) fail("mesh", "expected an attribute name");
    if (!handle.mesh && attribute != null) fail("resource", "only meshes have attributes");
    const samples = data instanceof Undrawn ? data.read() : data;
    return handle.mesh ? samples[attribute] : samples;
  }

  function readBuffer(handle, attribute) {
    if (handle?.texture && watch.node?.shut)
      fail("readBuffer", "a display gets a small version of a picture from glance(picture)");
    return bufferFor(handle, attribute).slice();
  }

  function mediaError(handle) {
    if (!mediaErrors) fail("mediaError", "only a display can go on without a picture");
    const data = buffers.get(handle);
    if (!data && !images.has(handle)) fail("resource", "expected a live resource handle");
    const error = data instanceof pictures.Seen || data?.remote ? pictures.faultOf(handle)
      : data instanceof Undrawn ? data.failure() : null;
    if (error !== null) mediaErrors.add(error);
    return error;
  }

  function textureFromPixels(pixels) {
    if (pixels === null) return null;
    const image = images.get(pixels);
    if (image) {
      const { width, height, rgba } = image;
      return resource(texture({ width, height }), rgba);
    }
    if (!Array.isArray(pixels)) fail("texture", "expected an RGBA matrix");
    const height = extent(pixels.length, "height", 1);
    const width = extent(pixels[0]?.length, "width", 1);
    const bytes = new Uint8Array(width * height * 4);
    let at = 0;
    for (const row of pixels) {
      if (!Array.isArray(row) || row.length !== width) fail("texture", "ragged matrix");
      for (const pixel of row) {
        if (pixel.length !== 4) fail("texture", "expected RGBA pixels");
        for (const n of pixel) {
          if (!Number.isFinite(n) || n < 0 || n > 1) fail("texture", "expected normalized pixels");
          bytes[at++] = Math.round(n * 255);
        }
      }
    }
    return resource(texture({ width, height }), bytes);
  }

  function texturePixels(handle) {
    if (handle === null) return null;
    if (handle?.texture?.format !== "rgba8") fail("texture", "expected rgba8");
    return pixelMatrix({ ...handle.texture, rgba: bufferFor(handle) });
  }

  function shared(data) {
    if (data.buffer instanceof SharedArrayBuffer) return data;
    const moved = new data.constructor(new SharedArrayBuffer(data.byteLength));
    moved.set(data);
    return moved;
  }

  function lend(item, sends) {
    const image = images.get(item);
    if (image) {
      image.rgba = shared(image.rgba);
      return { image };
    }
    const held = buffers.get(item), late = held instanceof Undrawn;
    const parcel = sends && late && !held.samples && held.send();
    if (parcel) return { handle: item, parcel, size: held.size };
    let data = late ? held.read() : held;
    if (item.mesh) {
      for (const key of Object.keys(data)) data[key] = shared(data[key]);
    } else {
      data = shared(data);
      if (late) held.samples = data;
      else buffers.set(item, data);
    }
    return { handle: item, data, size: late ? held.size : undefined };
  }

  function pack(root, { known = [], sends = false } = {}) {
    const places = new Map(known.map((item, place) => [item, BigInt(place)])), media = [];
    const copy = item => {
      if (item === null || typeof item !== "object") return item;
      if (!places.has(item)) {
        if (Array.isArray(item) && !images.has(item)) return item.map(copy);
        if (!images.has(item) && !buffers.has(item) && !lists.isPacked(item))
          return Object.fromEntries(Object.entries(item).map(([key, value]) => [key, copy(value)]));
        places.set(item, BigInt(places.size));
        media.push(lists.isPacked(item) ? { list: item.data, rows: item.rows, cols: item.cols, holed: lists.isHoled(item) } : lend(item, sends));
      }
      return places.get(item);
    };
    return { value: isPlain(root) ? root : copy(root), media, handles: places.keys().toArray() };
  }

  function unpack({ value, media }, known = []) {
    const handles = known.concat(media.map(({ image, handle, data, size, parcel, list, rows, cols, holed }) =>
      list ? lists.load(list, rows, cols, holed) : image ? pixelMatrix(image) : resource(handle, size === undefined ? data
        : new Undrawn(parcel ? () => pictures.receive(handle.texture.format, parcel) : null, size, data))));
    const revive = item => {
      if (typeof item === "bigint") return handles[item];
      if (Array.isArray(item)) return lists.mark(item.map(revive));
      return item && typeof item === "object"
        ? Object.fromEntries(Object.entries(item).map(([key, value]) => [key, revive(value)])) : item;
    };
    return { value: handles.length ? revive(value) : value, handles };
  }

  Object.defineProperty(globalThis, Symbol.for("gemma.media"), {
    value: Object.freeze({
      createTexture, createAudio, createMesh, readBuffer, glance: handle => pictures.glance(handle), print: bytes => new Print(bytes), mediaError, textureFromPixels, texturePixels,
      equalValues: sameValue, withGaps: lists.mark,
    }),
  });

  function imageShape(spec, value, dims) {
    const dimensions = images.get(value);
    if (!dimensions || spec.items?.items?.items !== "number") return;
    const { width, height } = dimensions;
    const matches = (shape, n) => typeof shape.length !== "number" || shape.length === n;
    if (matches(spec, height) && matches(spec.items, width) && matches(spec.items.items, 4)) {
      bindLength(spec.length, height, dims, "image.height");
      bindLength(spec.items.length, width, dims, "image.width");
      bindLength(spec.items.items.length, 4, dims, "image.channels");
      return { length: height, items: { length: width, items: { length: 4, items: "number" } } };
    }
  }

  function fail(path, message) {
    throw new TypeError(`${path}: ${message}`);
  }

  function compileUi(source) {
    const lines = source.split("\n");
    const files = [];
    lines.forEach((line, i) => {
      const marker = "// @gemma-ui ";
      if (line.startsWith(marker)) files.push({ name: line.slice(marker.length), start: i + 1 });
    });
    const locate = stack => stack.replace(/ui\.js(?:, <anonymous>)?:(\d+):/g, (match, n) => {
      const line = Number(n) - 3;
      const file = files.findLast(f => f.start < line);
      return file ? "ui/" + file.name + ":" + (line - file.start) + ":" : match;
    });
    try {
      const build = new Function("currentMotion", '"use strict";\n' + source +
        '\nreturn {ui,gp,instruments,lower,expand,defaultDisplay,editNumber,formatNumber,formatField,weightLabels};\n//# sourceURL=ui.js');
      return { ...build(() => motionFrame), locate };
    } catch (error) {
      if (error instanceof SyntaxError) {
        for (const [i, file] of files.entries()) {
          const end = i + 1 < files.length ? files[i + 1].start - 1 : lines.length;
          try {
            new Function('"use strict";\n' + lines.slice(file.start, end).join("\n"));
          } catch (e) {
            fail("ui/" + file.name, e.message);
          }
        }
      }
      if (typeof error?.stack === "string") error.stack = locate(error.stack);
      throw error;
    }
  }

  function trace(error) {
    try {
      const stack = error?.stack;
      if (typeof stack === "string" && stack) return toolkit?.locate(stack) ?? stack;
    } catch {}
    try {
      return String(error) || "Empty exception";
    } catch {
      return "Unprintable JavaScript exception";
    }
  }

  function callbackError(id, phase, error) {
    const detail = trace(error);
    const wrapped = new Error(id + ": " + phase + " threw " + detail.split("\n", 1)[0]);
    wrapped.stack = id + ": " + phase + " threw " + detail;
    return wrapped;
  }

  function reason(error) {
    if (!error) return null;
    const [, item, text] = /^((?:Item \d+ of \d+: )*)(.*)$/s.exec(error.split(/\n\s+at /, 1)[0]);
    return item + text.replace(/^.*?: \w+ threw /, "").replace(/^(\w*Error: )+/, "");
  }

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
    constructor(bytes) {
      this.bytes = bytes;
      Object.freeze(this);
    }
    toJSON() { return Bun.hash(this.bytes).toString(36); }
  }

  function snapshot(value, path, ancestors) {
    if (isScalar(value)) return value === 0 ? 0 : value;
    if (value === undefined) fail(path, "has no value");
    if (typeof value === "number") fail(path, "expected a finite number, got " + value);
    if (typeof value === "function") fail(path, "unexpected function. Did you mean " + value.name + "()?");
    if (typeof value !== "object") fail(path, "expected plain data, got " + typeof value);
    if (value instanceof Print) return value;
    ancestors ??= new Set();
    if (ancestors.has(value)) fail(path, "recursive reference");
    ancestors.add(value);
    let copy;
    if (Array.isArray(value)) {
      copy = [];
      for (const item of value)
        copy.push(item === 0 ? 0 : isScalar(item) ? item : snapshot(item, path + "[" + copy.length + "]", ancestors));
    } else {
      const kind = Object.getPrototypeOf(value)?.constructor;
      if (kind && kind !== Object) fail(path, "expected plain data, got " + (kind.name || "a class"));
      copy = {};
      for (const key of Object.keys(record(value, path))) {
        const item = value[key];
        put(copy, key, item === 0 ? 0 : isScalar(item) ? item : snapshot(item, path + "." + key, ancestors));
      }
    }
    ancestors.delete(value);
    return copy;
  }

  function validator(defaults, rules, locals) {
    const custom = typeof rules === "function";
    const fields = custom || rules === undefined ? {} : record(rules, "validate");
    for (const key of Object.keys(fields)) {
      if (!Object.hasOwn(defaults, key)) fail("validate." + key, "unknown setting");
    }
    const checks = [];
    for (const [key, value] of Object.entries(defaults)) {
      const path = "config." + key;
      const explicit = Object.hasOwn(fields, key);
      if (!explicit && (locals.has(key) || !["string", "boolean", "number"].includes(typeof value))) continue;
      const rule = explicit ? fields[key] : typeof value;
      if (typeof rule === "function") {
        checks.push((config) => {
          if (rule(config[key]) !== true) fail(path, rule.message ?? "validation failed");
        });
      } else {
        const spec = shape(rule, "validate." + key);
        checks.push((config, dims) => checkedValue(spec, config[key], path, dims));
      }
    }
    return (config) => {
      freezeTree(config);
      const dims = {};
      for (const check of checks) check(config, dims);
      if (custom) {
        const result = rules(Object.freeze({ config }));
        if (result === false) fail("config", "validation failed");
        if (result !== undefined && result !== true)
          fail("validate", "expected synchronous validation");
      }
      return config;
    };
  }

  function declaration(value, key) {
    if (typeof value === "function") return value;
    if (key === "display") {
      if (!Array.isArray(value)) fail(key, "expected an array of widgets or a function");
    } else record(value, key);
    const data = snapshot(value, key);
    return () => data;
  }

  const definitionKeys = [
    "name", "description", "tags", "icon", "accent", "housing", "config", "inputs", "outputs", "labels",
    "validate", "display", "actions", "execute", "connect", "stateful", "retainOnDisconnect", "delay", "pixels", "all", "events",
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

  function defaultDisplay(context, locals) {
    return toolkit.defaultDisplay(context, locals);
  }

  const defaultIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <path d="M9 2 16 9 9 16 2 9Z" fill="none" stroke="currentColor" stroke-width="1.5"/>
  </svg>`;

  function checkRole(name, path) {
    if (!["required", "override", "optional"].includes(name))
      fail(path, "role must be required, override or optional");
  }

  function splitRoles(declarations) {
    const ports = Object.create(null), roles = Object.create(null);
    for (const [key, field] of Object.entries(record(declarations, "inputs"))) {
      const stated = field !== null && typeof field === "object" && Object.hasOwn(field, "role");
      if (stated) {
        exactKeys(field, ["role", "port"], "inputs." + key);
        checkRole(field.role, "inputs." + key);
        roles[key] = field.role;
      }
      ports[key] = stated ? field.port : field;
    }
    return [ports, roles];
  }

  function inputRoles(ports, locals, stated, components, groups) {
    const roles = Object.create(null), owners = Object.create(null);
    for (const [key, names] of Object.entries(components)) for (const name of names) owners[key + "." + name] = key;
    for (const [key, { members }] of Object.entries(groups)) for (const name of members) owners[name] = key;
    const own = key => stated[key] ?? (locals[key] != null ? "override" : undefined);
    for (const key of Object.keys(ports)) {
      const role = own(key) ?? own(owners[key]);
      if (role && role !== "required") roles[key] = role;
    }
    return roles;
  }

  function checkLabels(labels) {
    exactKeys(labels, Object.keys(labels).filter(side => ["inputs", "outputs"].includes(side)), "labels");
    return Object.fromEntries(["inputs", "outputs"].map(side => [side,
      mapRecord(labels[side] ?? {}, "labels." + side, (label, path) => {
        if (typeof label !== "function" && (typeof label !== "string" || !label.trim()))
          fail(path, "expected a name to print or a function of the row");
        return label;
      })]));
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

  function printLabels(stated, ports, components, groups = {}) {
    const labels = Object.create(null);
    const print = key => typeof stated[key] === "string" ? stated[key] : sentence(key) || key;
    for (const key of [...Object.keys(ports), ...Object.keys(groups)]) labels[key] = print(key);
    for (const [key, names] of Object.entries(components)) {
      for (const name of names) labels[key + "." + name] = sentence(name);
    }
    for (const [key, { members, weights }] of Object.entries(groups)) {
      members.forEach((name, i) => {
        const place = members.length > 1 ? " " + (i + 1) : "";
        labels[name] = typeof stated[key] === "function" ? String(stated[key](i, members.length)) : print(key) + place;
        if (weights !== undefined) labels[weights + "." + name] = "Weight" + place;
      });
    }
    return labels;
  }

  const bundle = names => (/^r,g,b(,a)?$/.test(names.join()) ? color : vector)(names.length);

  function expandPorts(declarations, side, config) {
    const ports = Object.create(null), groups = Object.create(null);
    for (const [key, field] of Object.entries(record(declarations, side))) {
      const local = side === "inputs" && field && Object.hasOwn(field, "input");
      const spec = local ? field.input : field;
      if (!spec || !Object.hasOwn(spec, "components")) {
        ports[key] = field;
        continue;
      }
      const names = spec.components === "*" && Array.isArray(config[key])
        ? config[key].map((_, i) => String(i)) : spec.components;
      if (!Array.isArray(names) || new Set(names).size !== names.length ||
          names.some((n) => typeof n !== "string" || !n || n.includes(".")))
        fail(side + "." + key, "expected distinct component names");
      groups[key] = names;
      const type = bundle(names);
      ports[key] = local ? { ...field, input: type } : type;
      for (const name of names) {
        const child = key + "." + name;
        if (Object.hasOwn(declarations, child)) fail(child, "reserved component port");
        ports[child] = "number";
      }
    }
    return [ports, groups];
  }

  function withComponents(def, inputs = {}, outputs = {}) {
    const compounds = new Map();
    for (const key of new Set([...Object.keys(inputs), ...Object.keys(outputs)])) {
      const incoming = Object.hasOwn(inputs, key), outgoing = Object.hasOwn(outputs, key);
      if (incoming && outgoing && !sameValue(inputs[key], outputs[key]))
        fail(key, "component names must match");
      const names = incoming ? inputs[key] : outputs[key];
      compounds.set(key, { names, ports: names.map(name => key + "." + name), inputs: incoming, outputs: outgoing,
        resize: def.locals.get(key)?.resize, rgb: names.join() === "r,g,b" });
    }
    return { ...def, compounds };
  }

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
      housing = "panel",
      config: defaults = {},
      inputs: inputSpec = {},
      outputs: outputSpec = {},
      execute = () => null,
      connect,
      display: layout = defaultDisplay,
      stateful = false,
      retainOnDisconnect,
      delay,
      labels = {},
      pixels = typeof layout === "function" && layout !== defaultDisplay,
      all = [],
      events = [],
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
    if (!["panel", "pedal", "console", "meter"].includes(housing))
      fail("housing", "expected panel, pedal, console or meter");
    if (!Array.isArray(tags) || !tags.every((tag) => typeof tag === "string" && tag.trim()))
      fail("tags", "expected a list of non-empty strings");
    if (typeof pixels !== "boolean" && !(Array.isArray(pixels) && pixels.every(port => typeof port === "string")))
      fail("pixels", "expected a boolean or a list of ports");
    if (!Array.isArray(all) || !all.every(port => typeof port === "string")) fail("all", "expected a list of ports");
    if (!Array.isArray(events) || !events.every(port => typeof port === "string")) fail("events", "expected a list of outputs");
    if (events.length && connect === undefined) fail("events", "only a node with connect receives events");
    if (Object.hasOwn(definition, "execute") && typeof definition.execute !== "function")
      fail("execute", "expected a function");
    if (connect !== undefined) {
      if (typeof connect !== "function") fail("connect", "expected a function");
      if (Object.hasOwn(definition, "execute") || stateful || delay !== undefined)
        fail("connect", "provide either a live connection or an execute callback");
    }
    const background = Object.prototype.toString.call(execute) === "[object AsyncFunction]";
    if (delay !== undefined && (typeof delay !== "string" || !delay))
      fail("delay", "expected the name of an input with seconds");
    if (delay !== undefined && background)
      fail("delay", "an async execute has no fixed delay. Connect a Delay node to an output instead");
    if (typeof stateful !== "boolean") fail("stateful", "expected a boolean");
    if (retainOnDisconnect !== undefined && (!stateful || typeof retainOnDisconnect !== "string" || !retainOnDisconnect))
      fail("retainOnDisconnect", "expected an input name on a stateful node");
    const saved = mapRecord(defaults, "config", snapshot);
    const inputs = declaration(inputSpec, "inputs");
    const outputs = declaration(outputSpec, "outputs");
    const locals = new Map();
    if (typeof inputSpec !== "function") {
      for (const [key, field] of Object.entries(splitRoles(inputs())[0])) {
        if (!field || !Object.hasOwn(field, "input")) continue;
        if (Object.hasOwn(saved, key)) fail(key, "already declared in config");
        const names = field.input?.components;
        const spec = names === "*" ? vector() : Array.isArray(names) ? bundle(names) : field.input;
        Object.defineProperty(saved, key, { value: field.value, enumerable: true });
        locals.set(key, {
          shape: shape(spec, "inputs." + key), resize: names === "*",
          components: !!names, rgb: Array.isArray(names) && names.join() === "r,g,b",
        });
      }
    }
    const display = layout === defaultDisplay
      ? (ctx) => defaultDisplay(ctx, locals)
      : declaration(layout, "display");
    const actions = mapRecord(definition.actions ?? {}, "actions", (handler, path) => {
      if (typeof handler !== "function") fail(path, "expected an action handler");
      return handler;
    });
    const check = validator(saved, definition.validate, locals);
    function validate(config) {
      const dims = {};
      for (const [key, local] of locals) {
        checkedValue(local.shape, config[key], "config." + key, dims);
      }
      return check(config);
    }
    const config = validate(saved);
    definitions.set(kind, {
      config, inputs, outputs, execute, connect, validate, display, actions, accent, delay, pixels, all, events, locals,
      labels: labelsOf(labels),
      background, request, stateful: stateful && !background, remembers: stateful,
    });
    return JSON.stringify({
      name: name.trim(),
      name_is_default: definition.name === undefined,
      retain_on_disconnect: retainOnDisconnect,
      connected: connect !== undefined,
      delay,
      config,
      description,
      tags: tags.map((tag) => tag.trim()),
      icon: icon.trim(),
      housing,
      accent: parseInt(accent.slice(1), 16),
    });
  }

  function recoverPorts() {
    const def = lastDefinition;
    let config = {}, inputs = {}, outputs = {};
    try { config = mapRecord(def.config ?? {}, "config", snapshot); } catch {}
    try {
      const declared = typeof def.inputs === "function" ? def.inputs({ config, requested: [] }) : def.inputs;
      for (const [key, value] of Object.entries(splitRoles(declared)[0])) {
        try {
          if (value && Object.hasOwn(value, "input")) config[key] = snapshot(value.value, key);
          const [expanded] = expandPorts({ [key]: value }, "inputs", config);
          for (const [port, item] of Object.entries(expanded))
            inputs[port] = shape(item?.input ?? item, port);
        } catch {}
      }
    } catch {}
    try {
      const declared = typeof def.outputs === "function" ? def.outputs({ config, shapes: inputs, connected: [] }) : def.outputs;
      for (const [key, value] of Object.entries(declared)) {
        try {
          const [expanded] = expandPorts({ [key]: value }, "outputs", config);
          for (const [port, item] of Object.entries(expanded)) outputs[port] = shape(item, port);
        } catch {}
      }
    } catch {}
    return JSON.stringify({config, inputs, outputs});
  }

  function shape(value, path, field = false, ancestors) {
    if (["number", "boolean", "string", "any"].includes(value)) return value;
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
    if (["texture", "audio", "mesh"].some((k) => Object.hasOwn(value, k)))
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
    exactKeys(value, ["length", "items", ...value.vector === true ? ["vector", ...naming(value, path)] : []], path);
    const { length, items } = value;
    if (value.vector && items !== "number") fail(path, "expected numbers in a vector");
    if (
      length !== "*" &&
      !isDimension(length) &&
      (!Number.isInteger(length) || length < 0 || length > 0xffffffff)
    ) {
      fail(path, 'expected an array length or "*"');
    }
    return listShape(value, length, shape(items, path + ".items", false, ancestors));
  }

  const listShape = ({ vector, name }, length, items) => ({ length, items, ...vector && { vector }, ...name && { name } });

  function resolveInputs(kind, overrides, names = [], savedGroups = {}) {
    const def = definitions.get(kind);
    if (!def) fail(kind, "unknown node kind");
    for (const name of Object.keys(overrides)) {
      if (!Object.hasOwn(def.config, name)) fail(`config.${name}`, "unknown option");
    }
    const config = def.validate({ ...def.config, ...overrides });
    const { inputs } = def;
    const [declared, stated] = splitRoles(inputs(Object.freeze({ config, requested: Object.freeze([...names]) })));
    const [declarations, components] = expandPorts(declared, "inputs", config);
    const ports = Object.create(null);
    const groups = Object.create(null);
    const locals = Object.create(null);
    const groupBindings = new Set();
    for (const [key, spec] of Object.entries(declarations)) {
      const path = "inputs." + key;
      if (spec && Object.hasOwn(spec, "input")) {
        exactKeys(spec, ["input", "value"], path);
        ports[key] = shape(spec.input, path);
        locals[key] = def.locals.has(key) ? config[key] : checkedValue(ports[key], spec.value, path, {});
        continue;
      }
      if (!spec || !Object.hasOwn(spec, "variadic")) {
        ports[key] = shape(spec, path);
        continue;
      }
      const backed = Object.hasOwn(spec, "items");
      exactKeys(spec, backed ? ["variadic", "items", "min"] :
        Object.hasOwn(spec, "weights") ? ["variadic", "weights"] : ["variadic"], path);
      if (!key.trim() || /[0-9]$/.test(key)) fail(path, "group name must end in a non-digit");
      const { weights } = spec;
      if (weights !== undefined) {
        if (typeof weights !== "string" || !Object.hasOwn(config, weights) ||
            !config[weights] || typeof config[weights] !== "object" || Array.isArray(config[weights])) {
          fail(path, "weights must name a weight setting");
        }
        if (groupBindings.has(weights)) fail(path, "each group needs its own weight setting");
        groupBindings.add(weights);
      }
      const member = (name) => name.startsWith(key) &&
        /^(0|[1-9][0-9]*)$/.test(name.slice(key.length)) &&
        Number(name.slice(key.length)) <= 0xffffffff;
      if (Object.keys(declarations).some(member)) fail(path, "numbered port name is reserved");
      const item = shape(spec.variadic, path);
      if (backed) {
        const { items, min } = spec;
        if (typeof items !== "string" || !Object.hasOwn(config, items) || !Array.isArray(config[items]))
          fail(path, "items must name a list setting");
        if (groupBindings.has(items)) fail(path, "each group needs its own list setting");
        groupBindings.add(items);
        if (!Number.isSafeInteger(min) || min < 0 || min > config[items].length)
          fail(path, "invalid minimum input count");
        const saved = Object.hasOwn(savedGroups, key) ? savedGroups[key] : null;
        const ids = saved ? saved.members : config[items].map((_, i) => i);
        if (saved && (ids.length < min || new Set(ids).size !== ids.length ||
            saved.next > 0x100000000 || ids.some(id => id >= saved.next)))
          fail(path, "invalid saved input identities");
        const members = ids.map(i => {
          const name = key + i;
          const value = config[items][i] ?? null;
          ports[name] = item;
          locals[name] = value === null ? null : checkedValue(item, value, name, {});
          return name;
        });
        groups[key] = { shape: item, members, items, min };
        continue;
      }
      const members = names.filter(member).sort((a, b) =>
        Number(a.slice(key.length)) - Number(b.slice(key.length)));
      groups[key] = { shape: item, members, weights };
      for (const name of members) ports[name] = item;
      if (weights !== undefined) {
        for (const name of members) {
          const port = weights + "." + name;
          if (Object.hasOwn(declarations, port)) fail(path, "reserved weight port " + port);
          ports[port] = "number";
          locals[port] = checkedValue("number", config[weights][name] ?? 1, port, {});
        }
      }
    }
    if (def.delay !== undefined && ports[def.delay] !== "number")
      fail("delay", "expected a numeric duration input");
    return { config, inputs: ports, variadic: groups, locals, roles: inputRoles(ports, locals, stated, components, groups),
      labels: { inputs: printLabels(def.labels({ config, connected: names }).inputs, ports, components, groups) },
      input_components: components, outputs: {} };
  }

  function misfits(kind, overrides) {
    const { config, validate } = definitions.get(kind);
    const holds = (keys) => {
      const settings = keys.map((key) => [key, overrides[key]]);
      try {
        validate({ ...config, ...Object.fromEntries(settings) });
        return true;
      } catch {
        return false;
      }
    };
    const keys = Object.keys(overrides);
    let fit = keys.filter((key) => Object.hasOwn(config, key));
    if (!holds(fit)) fit = fit.reduce((kept, key) => holds([...kept, key]) ? [...kept, key] : kept, []);
    return keys.filter((key) => !fit.includes(key));
  }

  function freezeTree(value) {
    if (value !== null && typeof value === "object" && !Object.isFrozen(value)) {
      for (const child of Array.isArray(value) ? value : Object.values(value)) {
        if (child !== null && typeof child === "object") freezeTree(child);
      }
      Object.freeze(value);
    }
    return value;
  }

  function mapLengths(spec, transform, declared) {
    if (typeof spec === "string" || Object.hasOwn(spec, "literal") || spec.mesh) return spec;
    if (declared?.optional && !spec.optional) declared = declared.optional;
    if (spec.optional)
      return { optional: mapLengths(spec.optional, transform, declared?.optional) };
    if (spec.fields)
      return {
        ...spec,
        fields: Object.fromEntries(
          Object.entries(spec.fields).map(([k, v]) => [
            k,
            mapLengths(v, transform, declared?.fields?.[k]),
          ]),
        ),
      };
    if (spec.tuple || spec.union) {
      const key = spec.tuple ? "tuple" : "union";
      return {
        [key]: spec[key].map((v, i) =>
          mapLengths(
            v,
            transform,
            key === "union"
              ? (declared?.union?.[i] ?? declared)
              : (declared?.tuple?.[i] ?? declared?.items),
          ),
        ),
      };
    }
    if (spec.texture || spec.audio) {
      const key = spec.texture ? "texture" : "audio";
      return {
        [key]: Object.fromEntries(
          Object.entries(spec[key]).map(([k, v]) => [
            k,
            k === "format" ? declared?.[key]?.format ?? v : transform(v, declared?.[key]?.[k]),
          ]),
        ),
      };
    }
    return listShape(spec, transform(spec.length, declared?.length), mapLengths(spec.items, transform, declared?.items));
  }

  function inputShapes(actual, declared) {
    return mapLengths(
      { fields: actual },
      (n, expected) => (typeof n === "number" ? n : isDimension(expected) ? expected : "*"),
      { fields: declared },
    ).fields;
  }

  function substitute(ports, dims) {
    if (!Object.keys(dims).length) return ports;
    return mapLengths({ fields: ports }, (n) => (isDimension(n) ? (dims[n.dimension] ?? n) : n))
      .fields;
  }

  function bindLength(token, n, dims, path) {
    if (!isDimension(token) || !Number.isInteger(n)) return;
    const id = token.dimension;
    if ((dims[id] ??= n) !== n)
      fail(path, `dimension N${id} expected length ${dims[id]}, got ${n}`);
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

  function resolveOutputs(outputs, config, shapes, dims, connected, feedback = false) {
    const ports = outputs(Object.freeze({
      config: freezeTree(config), shapes: freezeTree(substitute(shapes, dims)),
      connected: Object.freeze(connected),
    }));
    const [expanded, components] = expandPorts(ports, "outputs", config);
    const declared = substitute(mapRecord(expanded, "outputs", shape), dims);
    if (feedback) {
      for (const key of Object.keys(declared)) declared[key] = feedbackShape(declared[key]);
    }
    return [declared, components];
  }

  function hasLength(spec, test) {
    if (typeof spec === "string") return false;
    if (spec.texture || spec.audio) return Object.values(spec.texture ?? spec.audio).some(test);
    if (spec.optional) return hasLength(spec.optional, test);
    if (spec.items) return test(spec.length) || hasLength(spec.items, test);
    const members = spec.union ?? spec.tuple ?? (spec.fields && Object.values(spec.fields));
    return !!members && members.some((v) => hasLength(v, test));
  }

  function variable(spec) {
    return hasLength(spec, (n) => n === "*" || isDimension(n));
  }

  function mediaMatches(spec, value, path, dims) {
    const key = spec.texture ? "texture" : spec.audio ? "audio" : "mesh";
    if (!buffers.has(value) || !value[key]) fail(path, "expected a live " + key + " handle");
    for (const [k, expected] of Object.entries(spec[key])) {
      const actual = value[key][k];
      if (key === "mesh") {
        if (!Object.hasOwn(value.mesh, k)) fail(path, "missing mesh attribute " + k);
        const matches =
          expected === "number"
            ? actual === "number"
            : actual !== "number" && expected.length === actual.length;
        if (!matches) fail(path, "incompatible attribute " + k);
      } else if (isDimension(expected)) bindLength(expected, actual, dims, path);
      else if (expected !== "*" && actual !== expected) fail(path, "incompatible " + key + "." + k);
    }
    return value;
  }

  const unionMembers = new WeakMap();

  function specialize(spec, values, dims) {
    if (!variable(spec)) return spec;
    values = values.filter((value) => value != null);
    if (!values.length) return spec;
    if (spec.texture || spec.audio) {
      const key = spec.texture ? "texture" : "audio";
      const refined = { ...spec[key] };
      for (const [field, token] of Object.entries(refined)) {
        if (token !== "*" && !isDimension(token)) continue;
        const sizes = values.map((v) => v[key][field]);
        for (const n of sizes) bindLength(token, n, dims, field);
        if (sizes.every((n) => n === sizes[0])) refined[field] = sizes[0];
      }
      return { [key]: refined };
    }
    if (values.length === 1) {
      const image = imageShape(spec, values[0], dims);
      if (image) return image;
    }
    if (spec.optional) return { optional: specialize(spec.optional, values, dims) };
    if (spec.union) {
      return {
        union: spec.union.map((member, index) => {
          if (!variable(member)) return member;
          const samples = values.filter((value) => {
            if (unionMembers.has(value)) return unionMembers.get(value) === index;
            const sameKind = (other) => {
              if (Array.isArray(value) || lists.isPacked(value)) return other.items || other.tuple;
              if (buffers.has(value))
                return (
                  (other.texture && value.texture) ||
                  (other.audio && value.audio) ||
                  (other.mesh && value.mesh)
                );
              return typeof value === "object" && other.fields;
            };
            return sameKind(member) && spec.union.filter(sameKind).length === 1;
          });
          return specialize(member, samples, dims);
        }),
      };
    }
    if (spec.fields) {
      return {
        ...spec,
        fields: Object.fromEntries(
          Object.entries(spec.fields).map(([key, field]) => [
            key,
            specialize(
              field,
              values.map((value) => (Object.hasOwn(value, key) ? value[key] : undefined)),
              dims,
            ),
          ]),
        ),
      };
    }
    if (spec.tuple) {
      return {
        tuple: spec.tuple.map((item, i) =>
          specialize(
            item,
            values.map((value) => lists.at(value, i)),
            dims,
          ),
        ),
      };
    }
    const length = values[0].length;
    if (isDimension(spec.length))
      for (const value of values) bindLength(spec.length, value.length, dims, "inputs");
    const even = typeof spec.length !== "number" && values.every((value) => value.length === length);
    return listShape(spec, even ? length : spec.length,
      variable(spec.items) ? specialize(spec.items, values.flatMap(list => lists.isPacked(list) ? [sampleOf(list)] : list), dims) : spec.items);
  }

  function refinesLength(expected, actual, dims, path) {
    if (expected === "*" || expected === actual) return true;
    if (!isDimension(expected)) return false;
    if (isDimension(actual)) return expected.dimension === actual.dimension;
    if (typeof actual !== "number") return false;
    bindLength(expected, actual, dims, path);
    return true;
  }

  function checkRefinement(expected, actual, path, dims) {
    if (expected === actual) return;
    if (Object.hasOwn(expected, "literal") && expected.literal === actual.literal) return;
    if (expected.mesh && actual.mesh) {
      checkRefinement({ fields: expected.mesh }, { fields: actual.mesh }, path, dims);
    } else if ((expected.texture && actual.texture) || (expected.audio && actual.audio)) {
      const key = expected.texture ? "texture" : "audio";
      for (const [k, v] of Object.entries(expected[key]))
        if (!refinesLength(v, actual[key][k], dims, path))
          fail(path, "incompatible " + key + "." + k);
    } else if (expected.optional && actual.optional) {
      checkRefinement(expected.optional, actual.optional, path + ".optional", dims);
    } else if ((expected.tuple && actual.tuple) || (expected.union && actual.union)) {
      const key = expected.tuple ? "tuple" : "union";
      if (expected[key].length !== actual[key].length) {
        fail(path, "output shape conflicts with the compiled declaration");
      }
      expected[key].forEach((member, i) =>
        checkRefinement(member, actual[key][i], path + "." + key + "[" + i + "]", dims),
      );
    } else if (expected.fields && actual.fields) {
      exactKeys(actual.fields, Object.keys(expected.fields), path);
      for (const [name, field] of Object.entries(expected.fields)) {
        checkRefinement(field, actual.fields[name], `${path}.${name}`, dims);
      }
    } else if (
      expected.items &&
      actual.items &&
      refinesLength(expected.length, actual.length, dims, path)
    ) {
      checkRefinement(expected.items, actual.items, path + ".items", dims);
    } else {
      fail(path, "output shape conflicts with the compiled declaration");
    }
  }

  function checkedRecord(fields, value, path, dims, ports = false, loose = false) {
    plain(value, path);
    const checked = {};
    let found = 0;
    for (const name of Object.keys(fields)) {
      const spec = fields[name];
      if (!Object.hasOwn(value, name)) {
        if (spec.optional) continue;
        fail(path, "missing " + name);
      }
      const item = value[name] === 0 ? 0 : value[name];
      found++;
      put(checked, name, (ports && item === null) || matches(spec, item)
        ? item : loose && rowOf(spec, item) || checkedValue(spec.optional ?? spec, ports ? compact(item) : item, path + "." + name, dims));
    }
    const names = Object.keys(value);
    if (names.length > found) {
      for (const name of names) {
        if (!Object.hasOwn(fields, name)) fail(path, "unexpected " + name);
      }
    }
    return ports ? checked : Object.freeze(checked);
  }

  function valueShape(value) {
    if (Array.isArray(value)) return tuple(...value.map(valueShape));
    if (value && typeof value === "object") return struct(mapRecord(value, "value", valueShape));
    return literal(value);
  }

  function matches(spec, value) {
    return typeof value === spec && (spec !== "number" || Number.isFinite(value));
  }

  const types = new Map(), known = new WeakMap(), lasting = Symbol("lasting");
  const scalars = new WeakMap(), samples = new WeakMap();
  const { LONG } = lists;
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
      type[lasting] = inner.some(item => typeof item === "object") && !hasLength(spec, isDimension);
      if (types.size >= 1000) types.clear();
      types.set(key, Object.freeze(type));
    }
    return type;
  }

  function checkedValue(spec, value, path, dims) {
    if (value === 0) value = 0;
    if (matches(spec, value) || spec[lasting] && known.get(value) === spec) return value;
    if (spec === "any") {
      if (buffers.has(value) || images.has(value) || lists.isPacked(value) || lists.isHoled(value) || lists.isNested(value)) return value;
      return freezeTree(snapshot(value, path));
    }
    if (typeof spec === "string")
      fail(path, `expected ${spec}, got ${typeof value === "number" ? value : typeof value}`);
    if (spec.texture || spec.audio || spec.mesh) return mediaMatches(spec, value, path, dims);
    if (Object.hasOwn(spec, "literal")) {
      if (value !== spec.literal) fail(path, "expected literal " + JSON.stringify(spec.literal));
      return value;
    }
    if (spec.union) {
      const failures = [];
      for (const [index, member] of spec.union.entries()) {
        try {
          const branch = { ...dims };
          let checked = checkedValue(member, value, path, branch);
          Object.assign(dims, branch);
          if (checked !== null && typeof checked === "object") {
            if (unionMembers.has(checked) && unionMembers.get(checked) !== index) {
              if (buffers.has(checked)) {
                const data = buffers.get(checked);
                checked = Object.freeze({ ...checked });
                buffers.set(checked, data);
              } else if (images.has(checked)) {
                checked = pixelMatrix(images.get(checked));
              } else if (lists.isPacked(checked)) {
                checked = twinOf(checked, samples.get(checked));
              } else {
                checked = Object.freeze(Array.isArray(checked) ? [...checked] : { ...checked });
              }
            }
            unionMembers.set(checked, index);
          }
          return checked;
        } catch (error) {
          if (!(error instanceof TypeError)) throw error;
          failures.push(error.message);
        }
      }
      fail(path, "no union member matched (" + failures.join(" | ") + ")");
    }
    if (spec.fields) return passed(spec, checkedRecord(spec.fields, value, path, dims));
    if (lists.isPacked(value) && (spec.tuple || valued(spec.items))) value = lists.open(value);
    if (!Array.isArray(value) && !lists.isPacked(value)) fail(path, "expected an array");
    if (imageShape(spec, value, dims)) return value;
    const length = value.length;
    const expected = spec.tuple ? spec.tuple.length : spec.length;
    bindLength(expected, length, dims, path);
    if (typeof expected === "number" && length !== expected)
      fail(path, `expected length ${expected}, got ${length}`);
    if (lists.isPacked(value)) return checkedList(spec.items, value, path, dims);
    const long = length >= LONG && typeof spec.items === "string" && spec.items !== "any";
    if (long && scalars.get(value) === spec.items) return value;
    const copy = [];
    let marked = lists.isHoled(value);
    const holed = marked;
    for (let i = 0; i < length; i++) {
      const type = spec.tuple ? spec.tuple[i] : spec.items, item = value[i];
      if (item === undefined && !Object.hasOwn(value, i)) fail(`${path}[${i}]`, "missing array item");
      const checked = item === 0 && type === "number" ? 0 : matches(type, item) || holed && item === null ? item
        : checkedValue(type, item, `${path}[${i}]`, dims);
      if (checked === null || lists.isHoled(checked) || lists.isPacked(checked) || lists.isNested(checked)) marked = true;
      copy.push(checked);
    }
    if (marked) lists.seal(copy);
    else Object.freeze(copy);
    if (long) scalars.set(copy, spec.items);
    return passed(spec, copy);
  }

  const numeric = new WeakMap();
  function valued(spec) {
    if (typeof spec === "string") return false;
    if (Object.hasOwn(spec, "literal")) return typeof spec.literal === "number";
    if (!numeric.has(spec))
      numeric.set(spec, (spec.union ?? spec.tuple ?? [spec.optional ?? spec.items]).some(part => part && valued(part)));
    return numeric.get(spec);
  }

  const compact = value => Array.isArray(value) && value.length >= LONG && !images.has(value) && lists.pack(value) || value;

  const fitsRow = (spec, n) => spec.items === "number" ? spec.length === n : !!spec.union?.some(part => fitsRow(part, n));

  function rowOf(spec, value) {
    if (!Array.isArray(value) || value.length >= LONG || !fitsRow(spec, value.length)) return;
    const row = [];
    for (let i = 0; i < value.length; i++) {
      const n = value[i];
      if (typeof n !== "number" || !Number.isFinite(n)) return;
      row.push(n + 0);
    }
    return row;
  }

  const sampleOf = list => samples.get(list)?.value ?? list.first();

  function twinOf(list, sample) {
    const twin = lists.twin(list);
    samples.set(twin, sample);
    return twin;
  }

  function checkedList(spec, list, path, dims) {
    const value = checkedValue(spec, list.first(), path + "[0]", dims), old = samples.get(list);
    if (old && old.spec !== spec) return twinOf(list, { spec, value });
    samples.set(list, { spec, value });
    return list;
  }

  function mayBeLong(spec) {
    if (typeof spec === "string") return spec === "any";
    if (spec.union) return spec.union.some(mayBeLong);
    if (spec.optional) return mayBeLong(spec.optional);
    return !!spec.items && (!(spec.length < LONG) || mayBeLong(spec.items));
  }

  const longPorts = specs => Object.keys(specs).filter(name => mayBeLong(specs[name]));

  function passed(spec, value) {
    if (spec[lasting]) known.set(value, spec);
    return value;
  }

  function ticksFor(seconds, hz) {
    if (!(seconds >= 0 && seconds < Infinity)) throw RangeError("Expected 0 or more seconds, got " + seconds);
    const nearest = Math.round(seconds * hz);
    const ticks = seconds > nearest / hz * (1 + 1e-12) ? nearest + 1 : nearest;
    if (!Number.isSafeInteger(ticks)) throw RangeError("Duration exceeds simulation time range");
    return ticks;
  }

  const [ID, RAW, PAST, OUTPUTS, CLOCK, DRAFT] = ["id", "inputs", "previous", "outputs", "clock", "draft"].map(Symbol);
  const abilities = {
    short: {
      get [RAW]() { return this.inputs; },
      get [PAST]() { return this.previous; },
    },
    every: {
      get hasOutput() { return name => Object.hasOwn(this[OUTPUTS], name); },
    },
    background: {
      get signal() { return this[DRAFT].signal; },
      get report() { return value => { this[DRAFT].report?.(snapshot(value, this[ID] + ".report")); }; },
    },
    remembers: {
      get changed() { return key => this[PAST] !== null && !sameValue(this[PAST].inputs[key], this[RAW][key]); },
      get rises() { return key => this[PAST]?.inputs[key] === false && this[RAW][key] === true; },
      get saveState() { return value => { this[DRAFT].state = freezeTree(snapshot(value, this[ID] + ".state")); }; },
    },
    forgets: {
      get forward() {
        return (input, output = input) => {
          if (!Object.hasOwn(this[RAW], input)) fail(this[ID], "unknown forwarded input " + input);
          return { [output]: this[RAW][input] };
        };
      },
    },
    stateful: {
      get tick() { return this[CLOCK].tick; },
      get frame() { return this[CLOCK].frame; },
      get delta() { return this[CLOCK].delta; },
      get simulationHz() { return this[CLOCK].simulationHz; },
      get ticksFor() { return seconds => ticksFor(seconds, this.simulationHz); },
      get recordTrace() {
        const scalar = n => Number.isFinite(n) || typeof n === "boolean" ? n : null;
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
    get inputs() { return lists.view(this.#raw.inputs, this.#inputs); }
    get outputs() { return lists.view(this.#raw.outputs, this.#outputs); }
    get config() { return this.#raw.config; }
    get state() { return this.#raw.state; }
  }

  function contextOf(id, def, config, shapes, wants, gives) {
    const { remembers, background, stateful } = def, taken = longPorts(wants), given = longPorts(gives);
    const long = taken.length > 0 || remembers && given.length > 0;
    function Context(inputs, outputs, clock, previous, draft) {
      this.inputs = long ? lists.view(inputs, taken) : inputs;
      if (remembers) this.previous = long && previous ? new Past(previous, taken, given) : previous;
      if (long) {
        this[RAW] = inputs;
        this[PAST] = previous;
      }
      this[OUTPUTS] = outputs;
      this[CLOCK] = clock;
      this[DRAFT] = draft;
    }
    const able = { every: true, background, stateful, remembers, forgets: !remembers, short: !long };
    Context.prototype = Object.create(null, Object.getOwnPropertyDescriptors({ config, shapes, connected: def.connected, [ID]: id }));
    for (const [name, members] of Object.entries(abilities))
      if (able[name]) Object.defineProperties(Context.prototype, Object.getOwnPropertyDescriptors(members));
    return Context;
  }

  function runNode({ id, def, Context }, inputs, outputs, clock, dims, previous = null, draft = {}) {
    let value;
    try {
      value = def.execute(Object.freeze(new Context(inputs, outputs, clock, previous, draft)));
    } catch (error) {
      throw brokenRun(id, error);
    }
    if (def.background)
      return value.then(value => endRun(id, def, outputs, value, dims, draft.loose), error => { throw brokenRun(id, error); });
    return endRun(id, def, outputs, value, dims, draft.loose);
  }

  function brokenRun(id, error) {
    lists.settle();
    return callbackError(id, "execute", error);
  }

  function endRun(id, def, outputs, value, dims, loose) {
    if (!lists.settle()) fail(id + ".inputs", "a node must not change a list that it gets. Change a copy, such as [...list]");
    return checkedOutputs(id, def, outputs, value, dims, loose);
  }

  function checkedOutputs(id, def, outputs, value, dims, loose) {
    if (value === null) return emptyOutputs(outputs);
    if (value === undefined)
      fail(id + ".outputs", "execute returned undefined. Did you forget to return a value?");
    if (typeof value.then === "function")
      fail(id + ".outputs", "expected a plain object, not a promise. Declare async execute() to run it in the background");
    if (typeof value !== "object" || Array.isArray(value)) {
      const names = Object.keys(outputs);
      const example = names.map(name => JSON.stringify(name) + ": value").join(", ");
      fail(id + ".outputs", "execute must return named outputs. Try return {" + example + "}");
    }
    for (const [key, group] of def.compounds) {
      if (!group.outputs) continue;
      value = { ...value };
      group.ports.forEach((port, i) => { value[port] = value[key]?.[i] ?? null; });
    }
    return checkedRecord(outputs, value, id + ".outputs", dims, true, loose);
  }

  function localValues(raw, locals, wired) {
    const values = { ...raw };
    for (const [key, value] of Object.entries(locals)) {
      if (!wired.has(key)) values[key] = value;
    }
    return values;
  }

  function resolveValues(step, raw) {
    const values = { ...step.fixed };
    for (let i = 0; i < raw.length; i++) {
      const [name] = step.wires[i], value = raw[i];
      values[name] = typeof value === "object" && !step.parts.has(name) ? items.mend(step, name, value) : value;
    }
    return step.spread.length ? Object.freeze(values) : joinComponents(step.def, values, step.wired);
  }

  function joinComponents(def, values, wired) {
    for (const [key, group] of def.compounds) {
      if (!group.inputs) continue;
      const channels = group.ports.map((port, i) => {
        if (!wired.has(port)) values[port] = lists.at(values[key], i);
        return values[port];
      });
      if (group.rgb) {
        for (let i = 0; i < channels.length; i++) {
          if (channels[i] !== null) channels[i] = Math.max(0, Math.min(1, channels[i]));
        }
      }
      values[key] = channels.includes(null) || (!channels.length && values[key] === null)
        ? null : Object.freeze(channels);
    }
    return Object.freeze(values);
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
      const { kind, sources, actual, dimensions = {}, patterns, feedback, spread = [], interface: spec } = entry;
      const { config, inputs, variadic } = spec, outputs = mapRecord(spec.outputs, "outputs", common);
      const { input_components, output_components } = spec;
      const def = withComponents(definitions.get(kind), input_components, output_components);
      def.connected = Object.freeze(Object.keys(sources));
      const bindings = Object.keys(inputs).map((name) => [
        name,
        Object.hasOwn(sources, name) ? sources[name] : null,
      ]);
      const shapes = inputShapes(actual, patterns ?? inputs);
      const formats = spec => JSON.stringify(spec).match(/"format":"\w+"/g)?.join();
      const gray = new Set(Object.keys(shapes).filter(name => formats(shapes[name]) !== formats(actual[name])));
      const constraints = Object.entries(patterns ?? {}).filter(
        ([name, pattern]) => Object.hasOwn(sources, name) && hasLength(pattern, isDimension),
      );
      const dynamic =
        Object.values(shapes).some(variable) ||
        constraints.some(([, pattern]) =>
          hasLength(pattern, (n) => isDimension(n) && dimensions[n.dimension] === undefined),
        );
      freezeTree(config);
      const open = Object.keys(shapes).filter(name => variable(shapes[name]) || constraints.some(([key]) => key === name));
      let resolved, asked = constraints.length > 0 || Object.values(shapes).some(spec => hasLength(spec, isDimension));
      const declared = ({ shapes, ...context }) => def.outputs(Object.freeze({
        ...context,
        get shapes() {
          asked = true;
          return shapes;
        },
      }));

      function resolve(values) {
        if (resolved && (!resolved.from.length || resolved.from.every((value, i) => value === values[open[i]]))) return resolved;
        const dims = { ...dimensions };
        let contract = outputs;
        for (const [name, pattern] of constraints) specialize(pattern, [values[name]], dims);
        if (dynamic && !def.remembers && feedback == null) {
          const concrete = specialize({ fields: substitute(shapes, dims) }, [values], dims).fields;
          let groups;
          try {
            [contract, groups] = resolveOutputs(declared, config, concrete, dims, Object.keys(sources));
          } catch (error) {
            throw callbackError(id, "outputs", error);
          }
          for (const [key, names] of Object.entries(groups)) {
            if (def.compounds.get(key)?.outputs) continue;
            for (const name of names) delete contract[key + "." + name];
          }
          checkRefinement({ fields: outputs }, { fields: contract }, `${id}.outputs`, dims);
          if (!asked) contract = mapRecord(contract, "outputs", common);
        }
        return resolved = { contract, dims, from: asked ? open.map(name => values[name]) : [] };
      }

      const self = { id, def, Context: contextOf(id, def, config, freezeTree(substitute(shapes, dimensions)), inputs, outputs) };
      const binds = Object.values(outputs).some(spec => hasLength(spec, isDimension));
      const draws = feedback != null || !!(def.stateful || def.remembers), holds = !def.background && (draws ||
        def.delay !== undefined && (Object.hasOwn(sources, def.delay) || spec.locals?.[def.delay] !== 0));
      function run(values, clock, previous, draft) {
        const { contract, dims } = resolve(values);
        const result = runNode(self, values, contract, clock, binds ? { ...dims } : dims, previous, draft);
        if (holds) pictures.hold(result, draws);
        return result;
      }

      const signature = JSON.stringify([kind, sources, spec, shapes, dimensions, patterns, spread]);
      const reusable = old?.signature === signature ? old : undefined;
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
        dimensions,
        locals,
        wired,
        gray,
        parts: new Set(spread.flat()),
        delaySource: def.delay === undefined ? undefined : sources[def.delay],
        run,
        signature,
        sink: Object.keys(outputs).length === 0,
        layout: reusable?.layout,
        clockTick: reusable?.clockTick,
        timeout: reusable?.timeout,
        displayTimeout: reusable?.displayTimeout,
        past: reusable?.past,
        media: reusable?.media ?? { timed: false, last: null },
        history: reusable?.history ?? new Map(),
        display: def.display,
        variadic,
        config,
        shapes: freezeTree(substitute(shapes, dimensions)),
        outputs,
        entry,
      };
      if (spread.length) step.run = items.spread(step, run);
      plan.set(id, step);
    }
    let index = 0;
    for (const step of plan.values()) step.index = index++;
    return plan;
  }

  function sizeOf(value, held = false) {
    if (typeof value === "string") return 24 + value.length * 2;
    if (value === null || typeof value !== "object") return 8;
    if (lists.isPacked(value)) return value.data.byteLength;
    if (images.has(value)) return images.get(value).rgba.byteLength;
    if (buffers.has(value)) {
      if (held && value.texture) return 32;
      const data = buffers.get(value);
      return data.byteLength ?? Object.values(data).reduce((n, a) => n + a.byteLength, 0);
    }
    let bytes = 32;
    if (Array.isArray(value)) {
      for (const item of value) bytes += sizeOf(item, held);
    } else {
      for (const key of Object.keys(value)) bytes += 16 + key.length * 2 + sizeOf(value[key], held);
    }
    return bytes;
  }

  function delayTicksOf(delay, inputs, clock) {
    try {
      return ticksFor(inputs[delay], clock.simulationHz);
    } catch (error) {
      fail(delay, error.message);
    }
  }

  function evaluate(step, raw, old, clock, strict, state) {
    const inputs = resolveValues(step, raw);
    if (step.def.connect) {
      const sample = { raw, inputs, value: old?.value ?? emptyOutputs(step.outputs) };
      try {
        pictures.land(inputs);
        sample.rows = step.spread.length ? items.rows(step, inputs) : [inputs];
      } catch (error) {
        if (strict) throw error;
        sample.error = trace(error);
      }
      return sample;
    }
    if (step.def.background && !strict)
      return { raw, inputs, value: old?.value ?? emptyOutputs(step.outputs), error: old?.error, job: old?.job ?? { id: step.id } };
    const start = probe.on ? probe.now() : 0;
    const previous = old?.previous ?? null, spread = step.spread.length > 0;
    const draft = { state: previous?.state ?? null };
    if (spread) {
      draft.fresh = !!(old?.timed || step.media.timed || state.force);
      if (step.def.delay !== undefined) draft.waits = new Map();
    }
    const { tick } = clock;
    const { delay } = step.def;
    let delayTicks = 0, timeout;
    if (delay !== undefined && !spread && inputs[delay] === null) return { raw, inputs, previous, tick, value: emptyOutputs(step.outputs), delayTicks };
    if (step.timeout) {
      if (mustWait(step, raw, old, state)) ({ timeout } = step);
      else retry(step, "timeout");
    }
    enter(step, raw, { clock });
    step.media.last = watch.node;
    clocks.enter(tick, clock.simulationHz);
    try {
      if (delay !== undefined && !spread) delayTicks = delayTicksOf(delay, inputs, clock);
      if (timeout) throw Error(timeout.error);
      const value = step.def.background ? background.wait(step, inputs, clock, draft, previous)
        : Object.freeze(step.run(inputs, clock, previous, draft));
      if (strict && draft.fault) throw Object.assign(Error(), { stack: draft.fault });
      let tracePoints = old?.traced === items.picks ? old.tracePoints : undefined;
      if (!strict && draft.point) {
        const points = tracePoints ?? [];
        const left = draft.point[0] - TRACE_SECONDS;
        let first = Math.max(0, points.length - 511);
        while (first + 1 < points.length && points[first + 1][0] <= left) first++;
        tracePoints = points.slice(first);
        tracePoints.push(draft.point);
      }
      const full = old?.full?.until > tick ? old.full : undefined;
      return {
        raw, inputs, value, delayTicks: spread ? undefined : delayTicks, waits: draft.waits, error: draft.fault ?? full?.error, full,
        tick, timed: clocks.leave() || !!draft.timed, tracePoints, traced: items.picks,
        pending: step.def.delay === undefined ? undefined : value,
        previous: step.def.remembers || spread
          ? Object.freeze({ inputs, outputs: value, config: step.config, state: draft.state }) : null,
      };
    } catch (error) {
      if (strict) throw error;
      const value = delayTicks > 0 && old ? old.value : emptyOutputs(step.outputs);
      const timed = clocks.leave();
      const full = error?.full && { error: trace(error), until: tick + Math.max(delayTicks, clock.simulationHz / 2) };
      return { raw, inputs, previous, tick, timed: timeout ? timeout.timed : timed, value, pending: old?.pending, tracePoints: old?.tracePoints, traced: old?.traced,
        error: timeout?.error ?? trace(error), timeout, full };
    } finally {
      if (probe.on) probe.add("execute", step.id, start);
      leave(null);
    }
  }

  const pictures = makePictures({ lists, buffers, images, Undrawn, trace, fail });
  const items = makeItems({ lists, sameValue, sizeOf: value => sizeOf(value, true), emptyOutputs, delayTicksOf, freezeTree, trace, paint, join: joinComponents });
  const Simulation = makeScheduler({
    evaluate, resolveValues, sameValue, emptyOutputs, items, each, holds: step => io.holds(step), begin(clock) { moment = clock; }, tidy,
  });
  let compiled;

  function tidy(sim, state) {
    pictures.tidy([{ plan: sim.plan, state }, ...[live, compiled].filter(Boolean)],
      [grabbed?.inputs ?? null, ...exposed.values().flatMap(ports => ports.values())]);
  }

  function compile(order, entries, hz) {
    const sim = compiled = new Simulation(buildPlan(order, entries), hz, undefined, true);
    return time => withFreshBuffers(() => {
      const batch = sim.advance(time, { strict: true, observe: time != null });
      const results = Object.create(null);
      for (const [id, sample] of batch.state.observed ?? batch.state.samples) results[id] = lists.bare(expose(id, sample.value));
      const response = JSON.stringify(results);
      sim.state = batch.state;
      return response;
    });
  }

  function sameValue(a, b) {
    if (a === b || Object.is(a, b)) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    if (lists.isPacked(a) || lists.isPacked(b)) return lists.equal(a, b);
    if (Array.isArray(a)) {
      if (!Array.isArray(b) || a.length !== b.length) return false;
      const left = images.get(a), right = left && images.get(b);
      if (!right) return a.every((v, i) => sameValue(v, b[i]));
      if (left.width !== right.width) return false;
      for (let i = 0; i < left.rgba.length; i++) {
        if (left.rgba[i] !== right.rgba[i]) return false;
      }
      return true;
    }
    if (Array.isArray(b)) return false;
    if ("resourceId" in a || "resourceId" in b) {
      if (buffers.has(a) || buffers.has(b))
        return buffers.has(a) && buffers.has(b) && a.resourceId === b.resourceId;
    }
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length &&
      keys.every((key) => Object.hasOwn(b, key) && sameValue(a[key], b[key]));
  }

  const received = (step, value) => step.spread?.length && !step.def.connect ? items.receive(step, value) : Object.freeze(checkedOutputs(step.id, step.def, step.outputs, value, { ...step.dimensions }));
  const whole = value => buffers.has(value) || images.has(value) || lists.isPacked(value);
  const io = makeIO({ lists, sameValue, sizeOf, emptyOutputs, trace, whole, outside: clocks.outside, wall: clocks.wall, outputs: received });

  function standalone(kind, config, values, draft) {
    const { config: settings, inputs: declared, locals, input_components: groups } =
      resolveInputs(kind, config, Object.keys(values));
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
    const inputs = joinComponents(withComponents(def, groups), localValues(raw, locals, wired), wired);
    const dims = {};
    for (const key of Object.keys(values)) {
      if (declared[key] === "any") declared[key] = valueShape(values[key]);
      const variants = declared[key]?.union;
      if (variants?.every(s => s.items === "number" && Number.isInteger(s.length))) {
        if (values[key] === null) declared[key] = { literal: null };
        else if (Array.isArray(values[key])) {
          const branch = variants.find(s => s.length === values[key].length);
          if (branch) declared[key] = branch;
        }
      }
    }
    const shapes = specialize({ fields: declared }, [inputs], dims).fields;
    const [outputs, projected] = resolveOutputs(def.outputs, settings, shapes, dims, Object.keys(values));
    const instance = withComponents(def, groups, projected);
    instance.connected = Object.freeze(Object.keys(values));
    const clock = { tick: 0, frame: 0, delta: 0, simulationHz: defaultHz };
    if (def.background && spawn)
      return background.wait({ id: kind, def: instance, outputs, dimensions: dims, call: [kind, config, values] }, null, clock, {});
    return runNode({ id: kind, def: instance, Context: contextOf(kind, instance, settings, shapes, declared, outputs) }, inputs, outputs, clock, dims, null, draft);
  }

  const background = makeBackground({
    io, clocks, probe, sameValue, emptyOutputs, freezeTree, trace, callbackError, pack, unpack, spawn, each, rest: pictures.rest, flush: pictures.flush,
    outputs: received,
    perform: ({ id, entry, call }, inputs, previous, draft) => call ? standalone(...call, draft)
      : buildPlan([id], [entry]).get(id).run(inputs, null, previous, draft),
  });
  let live = new Simulation(new Map(), defaultHz);
  let published = new Map();

  function wireValue(value, depth = 0) {
    if (value === undefined) return "Unavailable";
    if (typeof value === "string") {
      const text = value.length > 120 ? value.slice(0, 120).toWellFormed() + "…" : value;
      return JSON.stringify(text);
    }
    if (value === null || typeof value !== "object") return String(value);
    const image = images.get(value);
    if (image) return image.width + " × " + image.height + " RGBA";
    if (buffers.has(value)) {
      if (value.texture) {
        const { width, height, format } = value.texture;
        return width + " × " + height + " " + format;
      }
      if (value.audio) {
        const { channels, sampleRate, frames } = value.audio;
        return channels + "ch · " + sampleRate + " Hz · " + frames + " frames";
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
    const sample = observed.get(id) ?? live.preview([id]).state.observed.get(id);
    return seen(live.plan.get(id), sample)?.inputs ?? {};
  }

  function seen(step, sample) {
    if (!sample || !step?.spread.length) return sample;
    return { ...sample, busy: background.busy(step, sample),
      ...items.shown(step, sample.inputs, sample.value, sample.previous) };
  }

  function refresh(requested, time, { editor = false, inspect, present = false } = {}) {
    const visible = new Set(requested);
    const demand = inspect ? [...requested, inspect.node] : requested;
    const { state, progress, groups } = editor ? live.preview(demand, present)
      : live.advance(time, { requested: demand, observe: time != null });
    const samples = state.observed ?? state.samples;
    let animate = progress.continuous || progress.next != null;
    const errors = Object.create(null), updates = Object.create(null);
    const flowing = [], next = new Map();
    for (const group of groups) {
      for (const step of group) {
        const { id } = step;
        const sample = samples.get(id);
        if (!sample) continue;
        if (sample.error || io.error(id)) errors[id] = sample.error ?? io.error(id);
        const value = expose(id, sample.value);
        if (editor) {
          for (const port of Object.keys(value)) {
            if (value[port] !== null) flowing.push({ node: id, port });
          }
        } else if (visible.has(id)) {
          if (published.get(id) !== value) updates[id] = lists.bare(value);
          next.set(id, value);
        }
      }
    }
    if (editor) {
      const displays = describeAll(requested, String(state.tick), samples);
      animate ||= showsClock();
      const sample = inspect ? wireValue(samples.get(inspect.node)?.value[inspect.port]) : undefined;
      const response = JSON.stringify({ displays, errors, animate, sample, flowing });
      live.state = state;
      return response;
    }
    const removed = Array.from(published.keys()).filter((id) => !next.has(id));
    const response = JSON.stringify({ updates, removed, errors, animate });
    live.state = state;
    published = next;
    return response;
  }

  const TRACE_SECONDS = 4;
  const sent = { rows: new Map(), flowing: null, serial: 0, numbers: new WeakMap() };

  function isPlain(value) {
    if (typeof value === "string") return !value.startsWith("\0");
    if (value === null || typeof value !== "object") return true;
    if (images.has(value) || buffers.has(value) || lists.isPacked(value)) return false;
    if (Array.isArray(value)) return value.every(item => typeof item === "number" || isPlain(item));
    return Object.values(value).every(isPlain);
  }

  const reads = (pixels, port) => Array.isArray(pixels) ? pixels.includes(port) : pixels;
  const unread = pixels => (pixels ? "pixels of this node leaves out this port" : "this node has pixels: false") +
    ", so its display gets the size only";

  function mediaData(value, read, pixels, bytes) {
    if (lists.isPacked(value)) return [false, bytes(value.data), value.rows, value.cols, lists.isHoled(value)];
    const image = images.get(value);
    if (image) return [null, image.width, image.height, bytes(image.rgba)];
    if (value.handle) {
      const { handle, width, height, format, data, error, note = error } = value;
      return [handle, data ? [width, height, format, bytes(data)] : null, note, !!error];
    }
    const samples = data => value.mesh ? Object.fromEntries(Object.entries(data).map(([k,v]) => [k,bytes(v)])) : bytes(data);
    const data = buffers.get(value);
    if (data instanceof Undrawn) {
      if (!read) return [value, null, unread(pixels)];
      try {
        return [value, samples(data.read())];
      } catch (error) {
        return [value, null, trace(error), true];
      }
    }
    return [value, samples(data)];
  }

  function wantedIn(id, step, { inputs, value, all }) {
    const wanted = [], seen = new Set(), { pixels } = step.def;
    const add = (path, room) => handle => {
      if (!handle.texture || seen.has(handle)) return;
      seen.add(handle);
      wanted.push([path + wanted.length, handle, room]);
    };
    for (const ports of [inputs, value]) for (const port in ports) if (reads(pixels, port))
      pictures.find(ports === value ? cardTexture(id, ports[port]) : ports[port], add(port + ".", pictures.ROOM));
    for (const ports of [all?.inputs, all?.outputs]) for (const port in ports) if (reads(pixels, port))
      pictures.find(ports[port], add("all " + port + ".", pictures.roomFor(ports[port].length)));
    return wanted;
  }

  function drawPictures(visible, picks, wait) {
    const { samples, observed = samples } = live.state;
    items.pick(picks);
    each(visible, id => {
      const step = live.plan.get(id), pixels = step?.def.pixels;
      const sample = seen(step, observed.get(id)), old = sent.rows.get(id);
      if (!sample || !pixels) return;
      const known = old?.pixels === pixels ? old : null;
      if (known && !known.late && known.inputs === sample.inputs && known.value === sample.value) return;
      pictures.follow(id, wantedIn(id, step, sample), wait);
      for (const [ports, before] of [[sample.inputs, known?.inputs], [sample.value, known?.value]])
        for (const port in ports) if (ports[port] !== before?.[port] && reads(pixels, port)) pictures.find(ports[port], mold);
    });
    pictures.flush();
    tidy(live, live.state);
  }

  function mold(handle) {
    const data = buffers.get(handle);
    if (handle.mesh && data instanceof Undrawn) try { data.read(); } catch {}
  }

  function previewSnapshot({visible, inspect, layout, fresh, picks}) {
    items.pick(picks);
    if (fresh) {
      sent.rows.clear();
      sent.flowing = null;
    }
    const {state} = live;
    const samples = state.observed ?? state.samples;
    const errors = Object.create(null), flowing = [];
    if (!layout) {
      for (const group of live.demand(inspect ? [...visible, inspect.node] : visible)) {
        for (const {id} of group) {
          const sample = samples.get(id);
          if (!sample) continue;
          const error = sample.error ?? io.error(id);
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
    const next = new Map(), media = new Map();
    let late = false;
    for (const id of visible) {
      const old = sent.rows.get(id), step = live.plan.get(id), sample = seen(step, samples.get(id));
      const inputs = sample?.inputs ?? null, value = sample?.value ?? null, points = sample?.tracePoints;
      const { delayWindow, item, all, busy = background.busy(step, sample) } = sample ?? {};
      const pixels = step?.def.pixels, looks = pictures.shownIn(id), report = background.report(sample), error = sample?.error ?? io.error(id) ?? null;
      late ||= looks.late;
      if (old && old.looks.length === looks.list.length && old.looks.every((view, i) => view === looks.list[i]) &&
          old.delayWindow === delayWindow && old.points === points && old.pixels === pixels && old.busy === busy &&
          old.report === report && old.error === error && sameValue(old.item, item) && sameValue(old.inputs, inputs) &&
          sameValue(old.value, value) && sameValue(old.all, all)) {
        Object.assign(old, { inputs, value, all, late: looks.late });
        continue;
      }
      const numbers = new Set(), plain = isPlain(inputs) && isPlain(value) && (!all || isPlain(all));
      let read = pixels;
      const text = JSON.stringify([inputs, value, all], plain ? undefined : function (key, item) {
        if (this === inputs || this === value || this === all?.inputs || this === all?.outputs) read = reads(pixels, key);
        if (this === value && read) item = cardTexture(id, item);
        if (typeof item === "string" && item.startsWith("\0")) return "\0" + item;
        if (!images.has(item) && !buffers.has(item) && !lists.isPacked(item)) return item;
        const data = buffers.get(item), part = item.texture ? read && looks.parts.get(item) || pictures.blank(item, unread(pixels))
          : data instanceof Undrawn && !read ? data : item;
        if (!sent.numbers.has(part)) sent.numbers.set(part, ++sent.serial);
        const number = sent.numbers.get(part);
        numbers.add(number);
        if (!held.has(number)) media.set(number, [item.texture ? part : item, read, pixels]);
        return "\0" + number;
      }).slice(0, -1) + "," + JSON.stringify([points, delayWindow, busy, item, report, error]).slice(1);
      next.set(id, { inputs, value, points, delayWindow, pixels, busy, item, all, report, error, plain, text, media: [...numbers], looks: looks.list, late: looks.late });
    }
    const blocks = [], counts = [];
    const contents = [];
    each([...media], ([number, item]) => {
      const first = blocks.length;
      const data = mediaData(...item, a => blocks.push(a) - 1 - first);
      counts.push(blocks.length - first);
      contents.push([number, data]);
    });
    const json = '{"rows":[' + Array.from(next, ([id, row]) =>
      "[" + JSON.stringify(id) + "," + row.text + "," + JSON.stringify(row.media) + "," + row.plain + "]").join() + "]," +
      JSON.stringify({
        media: contents, blocks: counts,
        tick: Math.max(0, state.tick), stamp: layout ? false : String(state.tick), errors,
        sample: inspect ? wireValue(samples.get(inspect.node)?.value[inspect.port]) : undefined,
        flowing: steady ? undefined : flowing, late,
      }).slice(1);
    for (const [id, { plain, text, ...row }] of next) sent.rows.set(id, row);
    if (!steady) sent.flowing = flowing;
    return blocks.length ? { json, blocks } : json;
  }

  const shown = { rows: new Map(), media: new Map(), displays: new Map(), parts: new Map(), counts: new Map(), dropped: [], serial: 0 };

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

  function shareParts(widget, part) {
    const drawing = item => ({ ...item, commands: item.commands.map(part) });
    const element = item => {
      const copy = { ...item };
      const { image } = item;
      if (image?.pixels instanceof Print) copy.image = { ...image, pixels: part(image.pixels) };
      for (const key of ["style", "hover", "active", "image"]) if (copy[key] != null) copy[key] = part(copy[key]);
      if (Array.isArray(item.canvas?.commands)) copy.canvas = drawing(item.canvas);
      if (Array.isArray(item.children)) copy.children = item.children.map(element);
      return copy;
    };
    const copy = { ...widget };
    if (widget.widget) copy.widget = shareParts(widget.widget, part);
    if (Array.isArray(widget.children)) copy.children = widget.children.map(child => shareParts(child, part));
    if (widget.type === "surface" && widget.root) copy.root = element(widget.root);
    if (Array.isArray(widget.face?.commands)) copy.face = drawing(widget.face);
    return copy;
  }

  function act(step, name, values, tick, inputs) {
    const { id } = step;
    const handler = name === "$gemma.number" && values?.gesture?.kind ? toolkit.editNumber
      : Object.hasOwn(step.def.actions, name) && step.def.actions[name];
    if (!handler) fail("action", "unknown action " + name);
    clocks.enter(Math.max(0, tick), live.hz);
    const event = { ...values, config: step.config };
    if (handler !== toolkit.editNumber) {
      const { begin, x, y, dx = 0, dy = 0 } = values ?? {};
      if (begin || grabbed?.id !== id || grabbed.name !== name)
        grabbed = { id, name, start: step.config, from: { x, y }, dx, dy };
      event.start = grabbed.start;
      event.from = grabbed.from;
      event.dx = dx - grabbed.dx;
      event.dy = dy - grabbed.dy;
      event.inputNames = step.bindings.map(([name]) => name);
      event.connected = step.def.connected;
      event.inputs = grabbed.inputs ??= lists.bare(inputs());
    }
    const updates = mapRecord(handler(freezeTree(event)), "action", snapshot);
    for (const [key, value] of Object.entries(updates)) {
      if (!Object.hasOwn(step.config,key)) fail("action","unknown setting " + key);
      if (step.wired.has(key) && Object.hasOwn(step.locals,key)) {
        delete updates[key];
        continue;
      }
      const group = step.def.compounds.get(key);
      if (group?.inputs && Array.isArray(value)) {
        group.names.forEach((name,i) => {
          if (step.wired.has(key + "." + name)) value[i] = step.config[key][i];
        });
      }
    }
    return updates;
  }

  let held;
  function steer(id, { begin, steps }, tick) {
    const { cache } = shown.rows.get(id) ?? {};
    if (begin) held = live.plan.get(id);
    if (held?.id !== id || !cache) fail(id, "no sample to draw the control from");
    for (const [name, event] of steps)
      held = withSettings(held, name === null ? event : act(held, name, event, tick, () => cache.inputs));
    const inputs = localValues(cache.inputs, held.locals, held.wired);
    return { step: held, cache: Object.freeze({ ...cache, inputs: joinComponents(held.def, inputs, held.wired) }) };
  }

  function withSettings(step, updates) {
    if (Object.entries(updates).every(([key, value]) => sameValue(step.config[key], value))) return step;
    const { id, kind, entry } = step, spec = entry.interface;
    const names = new Set(step.def.connected), saved = {};
    for (const [key, { members, items }] of Object.entries(spec.variadic)) {
      for (const name of members) names.add(name);
      if (items == null) continue;
      const ids = members.map(name => Number(name.slice(key.length)));
      saved[key] = { members: ids, next: Math.max(-1, ...ids) + 1 };
    }
    const { config, locals, inputs } = resolveInputs(kind, { ...step.config, ...updates }, [...names], saved);
    if (!sameValue(Object.keys(inputs).sort(), Object.keys(spec.inputs).sort())) fail(id, "the setting changes its ports");
    const next = { ...entry, interface: { ...spec, config, locals } };
    return buildPlan([id], [next], { plan: new Map([[id, step]]) }).get(id);
  }

  const showsClock = () => live.plan.values().some(step => step.clockTick !== undefined);

  function paintSnapshot({fresh, whole, tick, playhead, stamp, visible, rows, media, entry, entry_selection, motion, ahead}, blocks) {
    if (fresh) {
      for (const key of ["rows", "media", "displays", "parts", "counts"]) shown[key].clear();
      shown.dropped = [];
    }
    for (const [number, [handle, data, height, rgba, holed], first] of media) {
      const bytes = s => blocks[first + s];
      const floats = s => new Float32Array(bytes(s).buffer);
      if (handle === false) {
        shown.media.set(number, lists.load(new Float64Array(bytes(data).buffer), height, rgba, holed));
        continue;
      }
      if (!handle) {
        shown.media.set(number, pixelMatrix({width:data, height, rgba:bytes(rgba)}));
        continue;
      }
      if (handle.texture) {
        const [width, high, format, s] = data ?? [], view = data && { width, height: high, format, data: format === "r32f" ? floats(s) : bytes(s) };
        handle.resourceId = -number;
        buffers.set(handle, new pictures.Seen(view, height, rgba));
      } else buffers.set(handle, data === null ? new Undrawn(() => fail(handle.mesh ? "mesh" : "audio", height), 0)
        : handle.mesh ? Object.fromEntries(Object.entries(data).map(([k,v]) => [k,floats(v)])) : floats(data));
      shown.media.set(number, freezeTree(handle));
    }
    for (const [id, [inputs, value, all, tracePoints, delayWindow, busy, item, report, error], numbers, plain] of rows) {
      const refs = new Map(numbers);
      const revive = item => {
        if (typeof item === "string") return !item.startsWith("\0") ? item
          : item[1] === "\0" ? item.slice(1) : shown.media.get(refs.get(Number(item.slice(1))));
        if (Array.isArray(item)) return lists.mark(item.map(revive));
        return item && typeof item === "object" ? Object.fromEntries(Object.entries(item).map(([k,v]) => [k,revive(v)])) : item;
      };
      const read = plain ? item => item : revive;
      shown.rows.set(id, {
        cache: inputs && freezeTree({inputs:read(inputs), value:read(value), tracePoints:tracePoints ?? undefined, delayWindow, busy, item:item ?? undefined, all:all ? read(all) : undefined, report, error}),
        media: refs.values().toArray(),
      });
    }
    if (rows.length && shown.media.size) {
      const used = new Set();
      for (const row of shown.rows.values()) for (const number of row.media) used.add(number);
      for (const number of shown.media.keys()) if (!used.has(number)) shown.media.delete(number);
    }
    const cursor = Math.max(tick, Simulation.tickAt(playhead ?? 0, live.hz)) / live.hz;
    const steered = ahead && watch.limit(() => steer(visible[0], ahead, tick));
    const staged = new Map(), painted = [];
    const now = clocks.wall();
    let animate = false, transitioning = false, serial = shown.serial;
    each(visible, id => {
      const { step, cache } = steered ?? { step: live.plan.get(id), cache: shown.rows.get(id)?.cache };
      const old = shown.displays.get(id);
      const draft = entry?.node === id ? Object.freeze({
        key: entry.key, path: entry.path ?? "", text: entry.text, selected: entry.selected,
        selection: Object.freeze(entry_selection ?? [entry.selected ? 0 : entry.text.length, entry.text.length]),
      }) : undefined;
      const points = cache?.tracePoints;
      if (points?.length > 1 && points.at(-1)[0] > cursor - TRACE_SECONDS) animate = true;
      if (old && !old.moving && old.step === step && old.cache === cache && old.toolkit === toolkit &&
          old.timeout === step.displayTimeout && sameValue(old.draft, draft)) return;
      const start = probe.on ? probe.now() : 0;
      const frame = motion === false ? undefined : {
        now, moving: false, tracks: old?.step.kind === step.kind ? old.tracks : undefined,
      };
      const display = describe(step, stamp, cache, tick, cursor, draft, frame);
      const moving = !!frame?.moving && display.error === undefined;
      transitioning ||= moving;
      if (step.layout?.animation || step.displayTimeout?.waiting) animate = true;
      const used = new Set();
      const part = data => {
        const content = data instanceof Print ? data : JSON.stringify(data);
        let number = shown.parts.get(content) ?? staged.get(content);
        if (number === undefined) staged.set(content, number = ++serial);
        used.add(number);
        return number;
      };
      const text = JSON.stringify(editorUi && !whole
        ? { ...display, widgets: display.widgets.map(widget => shareParts(widget, part)) } : display);
      painted.push([id, {
        step, cache, toolkit, draft, timeout: step.displayTimeout, text, used,
        tracks: frame?.tracks,
        moving: moving || display.error !== undefined || step.clockTick !== undefined || !!step.layout?.animation || !!step.layout?.traced || !!step.layout?.refs.some(ref => ref.type === "plot"),
      }]);
      if (probe.on) probe.add("display", id, start);
    });
    shown.serial = serial;
    for (const [content, number] of staged) {
      shown.parts.set(content, number);
      shown.counts.set(number, { content, count: 0 });
    }
    const changed = [], replaced = [];
    for (const [id, next] of painted) {
      const old = shown.displays.get(id);
      shown.displays.set(id, next);
      if (old?.text === next.text) continue;
      for (const number of next.used) shown.counts.get(number).count++;
      if (old) replaced.push(old.used);
      changed.push(JSON.stringify(id) + ":" + next.text);
    }
    replaced.forEach(release);
    const parts = [], prints = [], contents = [];
    for (const [content, number] of staged) {
      if (typeof content === "string") parts.push("[" + number + "," + content + "]");
      else {
        prints.push(number);
        contents.push(content.bytes);
      }
    }
    const { dropped } = shown;
    shown.dropped = [];
    const json = '{"displays":{' + changed.join() + '},"parts":[' + parts.join() + '],"prints":[' + prints.join() + '],"dropped":' + JSON.stringify(dropped) +
      ',"animate":' + animate + ',"transitioning":' + transitioning + ',"awake":' + showsClock() + "}";
    return contents.length ? { json, blocks: contents } : json;
  }

  function describeAll(ids, stamp, samples) {
    const displays = {};
    each(ids, id => { displays[id] = describe(live.plan.get(id), stamp, seen(live.plan.get(id), samples.get(id))); });
    return displays;
  }

  function describe(step, stamp, cache, tick = Math.max(0, live.state.tick), cursor = tick / live.hz, entry, frame) {
    if (!step) fail("display", "unknown node");
    const { display, config, shapes, outputs, bindings } = step;
    const busy = cache?.busy ?? background.busy(step, cache);
    const facts = {
      busy, item: cache?.all?.at ?? 0, report: cache?.report ?? background.report(cache), error: reason(cache?.error ?? io.error(step.id)),
    };
    const input = name => cache?.inputs[name] ?? null;
    const result = (name) => cache?.value?.[name] ?? null;
    const whole = (side, name) => cache?.all ? cache.all[side][name] ?? [] : [side === "inputs" ? input(name) : result(name)];
    const { displayTimeout } = step;
    if (displayTimeout) {
      displayTimeout.cache ??= cache;
      displayTimeout.waiting = displayTimeout.cache !== cache && displayTimeout.wait < Infinity;
      if (!displayTimeout.waiting || clocks.wall() < displayTimeout.until) {
        step.clockTick = undefined;
        return { widgets: [], error: displayTimeout.error, busy: busy || undefined };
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
      if (!step.layout || step.layout.moving || !sameValue(step.layout.entry, entry) || cache?.tracePoints || step.layout.traced || step.layout.animation ||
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
          return value?.texture ? cardTexture(step.id, value) : lists.lend(value);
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
                return lists.lend(value);
              },
              get all() { return everyItem("inputs", key); },
            }),
          ]),
        );
        clockTick = undefined;
        mediaErrors = new Set();
        let tracksDelay = false, animation;
        const told = {};
        const context = Object.freeze({
          config, ports: Object.freeze(ports), output, accent:step.def.accent, entry,
          get busy() { return told.busy = facts.busy; },
          get item() { return told.item = facts.item; },
          get report() { return told.report = facts.report; },
          get error() { return told.error = facts.error; },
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
        const raw = display(context);
        if (!Array.isArray(raw)) fail("display", "expected an array of widgets");
        const widgets = snapshot(raw.map(w => toolkit.expand(w, context)), "display");
        if (!lists.settle()) fail("display", "a card must not change a list that it shows. Change a copy, such as [...list]");
        const refs = [];
        const weighted = new Set();
        const anchors = { input: new Set(), output: new Set() };
        const mounts = (list, key) => list.some(w => w && typeof w === "object" &&
          (w.type === "ports" && w.input === key || mounts([w.widget, ...(w.children ?? [])], key)));
        const placed = new Set(Object.entries(step.variadic).filter(([key, group]) =>
          group.items != null || group.weights == null && mounts(widgets, key)).map(([key]) => key));
        for (const [prefix, group] of Object.entries(step.variadic)) {
          if (placed.has(prefix)) continue;
          for (const name of group.members) {
            anchors.input.add(name);
            if (group.weights != null) weighted.add(name);
          }
        }
        function anchor(side, key) {
          const ports = side === "input" ? shapes : outputs;
          const addRow = side === "input" && placed.has(key);
          if (typeof key !== "string" || (!addRow && !Object.hasOwn(ports, key))) {
            fail("display", "unknown " + side + " " + key);
          }
          if (anchors[side].has(key)) fail("display", "duplicate " + side + " anchor " + key);
          anchors[side].add(key);
        }
        const previews = { input: new Map(), output: new Map() };
        const editors = new Map();
        const vectors = new Map();
        const colors = new Set();
        function collectAnchor(location) {
          if (!("input" in location || "output" in location))
            fail("ports", "expected an input or output");
          if ("input" in location) anchor("input", location.input);
          if ("output" in location) anchor("output", location.output);
          if ("at" in location && !(Number.isFinite(location.at) && location.at >= 0 && location.at <= 1))
            fail("ports", "expected a position from 0 to 1");
          if ("role" in location) {
            if (!("input" in location)) fail("ports", "only an input has a role");
            checkRole(location.role, "ports");
          }
        }
        function preview(kind, key, slot) {
          const candidates = previews[kind];
          if (candidates) candidates.set(key, candidates.has(key) ? null : slot);
        }
        function place(slot, ends) {
          if (slot.element) (slot.element.anchors ??= []).push(ends);
          else {
            const {list, index} = slot;
            list[index] = ui.ports(list[index], ends);
          }
        }
        const ids = new Set();
        const sections = new Set();
        for (const [key] of step.def.compounds) sections.add("components:" + key);
        for (const prefix of Object.keys(step.variadic)) sections.add("weights:" + prefix);
        let elements = 0;
        function collectElement(element, depth = 0) {
          if (depth > 32 || ++elements > 4096) fail("surface", "element limit exceeded");
          record(element, "surface element");
          if (element.id !== undefined) {
            if (typeof element.id !== "string" || !element.id.trim()) fail("surface", "expected an element id");
            if (ids.has(element.id)) fail("surface", "duplicate element id " + element.id);
            ids.add(element.id);
          }
          for (const location of element.anchors ?? []) collectAnchor(location);
          if (element.source) {
            const {kind, key} = element.source;
            const fields = kind === "input" ? shapes : kind === "output" ? outputs : kind === "config" ? config : null;
            if (!fields || !Object.hasOwn(fields,key)) fail("surface", "unknown " + kind + " " + key);
            refs.push({type:"readout", surface:true, source:element.source});
            preview(kind, key, {element});
          }
          if (element.press && element.drag) fail("surface", "choose a press or a drag handler");
          if (element.rightPress) {
            const { type, name } = element.rightPress;
            if (type !== "action" || !Object.hasOwn(step.def.actions, name))
              fail("surface", "unknown right press action " + name);
          }
          const action = element.press ?? element.drag;
          if (action) {
            const {type, binding, name} = action;
            if (type === "action") {
              if (!Object.hasOwn(step.def.actions, name)) fail("surface", "unknown action " + name);
            } else {
              if (!Object.hasOwn(config,binding)) fail("surface", "unknown setting " + binding);
              if (Object.hasOwn(step.locals, binding) && !editors.has(binding))
                editors.set(binding, {element});
              const value = config[binding];
              if (["hold","flip","flick"].includes(type) && typeof value !== "boolean")
                fail("surface","expected a boolean setting");
              if (type === "file" && typeof value !== "string")
                fail("surface","expected a string setting");
              if (type === "increment" && !Number.isSafeInteger(value))
                fail("surface","expected an integer setting");
              if (["dragX","dragY","scrub"].includes(type) && !Number.isFinite(value))
                fail("surface","expected a number setting");
              if (type === "scrub") ui.scrub(binding, action);
              if (!!element.drag !== ["dragX","dragY","scrub","direction","flick"].includes(type))
                fail("surface","action does not match gesture");
            }
          }
          for (const child of element.children ?? []) collectElement(child, depth + 1);
        }
        function collect(list, explicit = false) {
          if (!Array.isArray(list)) fail("display", "expected an array of widgets");
          for (const [index, widget] of list.entries()) {
            record(widget, "widget");
            if (widget.type === "ports") {
              collectAnchor(widget);
              if (widget.input === undefined && widget.widget.binding &&
                  Object.hasOwn(step.locals, widget.widget.binding))
                editors.set(widget.widget.binding, { list, index });
              collect([widget.widget], true);
              continue;
            }
            if (widget.type === "details") {
              const base = widget.id ?? widget.label ?? "details";
              let id = base;
              for (let i = 2; sections.has(id); i++) id = base + "#" + i;
              sections.add(id);
              widget.id = id;
            }
            if (widget.children) collect(widget.children);
            if (widget.type === "surface") collectElement(widget.root);
            if (widget.face?.type === "surface") collectElement(widget.face.root);
            if (widget.type === "colorEditor" && widget.channels !== false) colors.add(widget.binding);
            if (widget.type === "vectorEditor" && widget.resizable && !vectors.has(widget.binding))
              vectors.set(widget.binding, widget);
            if (!explicit && widget.binding && Object.hasOwn(step.locals, widget.binding) && !editors.has(widget.binding))
              editors.set(widget.binding, { list, index });
            if (widget.min > widget.max) fail("display", "min exceeds max");
            if ("binding" in widget && !Object.hasOwn(config, widget.binding)) {
              fail("display", "unknown setting " + widget.binding);
            }
            if (widget.type === "item" || widget.type === "length") {
              let list = config[widget.binding];
              if (!Array.isArray(list)) fail(widget.type, "expected an array");
              if (widget.type === "item") {
                const path = [widget.index].flat(), free = step.wired.has(widget.binding);
                for (const index of path.length ? path : [undefined]) {
                  if (!Number.isInteger(index) || index < 0 || !free && !(index < list?.length))
                    fail("item", "expected an index in the array");
                  list = list?.[index];
                }
              }
            }
            if (widget.type === "button") {
              if (widget.momentary && typeof config[widget.binding] !== "boolean")
                fail("button", "expected a boolean setting for a momentary button");
              if (!widget.momentary && !Number.isSafeInteger(config[widget.binding]))
                fail("button", "expected an integer setting");
            }
            if (widget.type === "textEditor") {
              if (typeof config[widget.binding] !== "string")
                fail("textEditor", "expected a string setting");
              if (!["text", "javascript", "json", "wgsl"].includes(widget.language ?? "text"))
                fail("textEditor", "expected text, javascript, json or wgsl");
              if (widget.validation !== undefined && (widget.language !== "wgsl" ||
                  typeof widget.validation?.suffix !== "string" || typeof widget.validation?.hint !== "string"))
                fail("textEditor", "expected WGSL validation with a suffix and hint");
            }
            if (widget.type === "weights") {
              if (!Array.isArray(widget.inputs) || !Array.isArray(config[widget.binding])) {
                fail("weights", "expected input names and a config array");
              }
              for (const key of widget.inputs) {
                anchor("input", key);
                weighted.add(key);
              }
            }
            if (widget.source) {
              const { kind, key } = widget.source;
              const fields = kind === "input" ? shapes : kind === "output" ? outputs : config;
              if (!Object.hasOwn(fields, key)) fail("display", "unknown " + kind + " " + key);
              if (kind !== "config" || ["plot", "readout"].includes(widget.type)) refs.push(widget);
              if (!explicit) preview(kind, key, {list, index});
            }
          }
        }
        collect(widgets);
        for (const [key, slot] of editors) {
          const {list, index} = slot;
          if (anchors.input.has(key)) continue;
          if (list?.[index].type === "ports") list[index].input = key;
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
        const groups = new Map(step.def.compounds);
        for (const key of colors) {
          if (!groups.has(key)) groups.set(key, { rgb: true, names: ["r", "g", "b"] });
        }
        for (const [key, group] of groups) {
          const { rgb } = group;
          const picker = rgb && colors.has(key);
          const channels = group.names.map(name => {
            const port = key + "." + name;
            const ends = {};
            if (group.inputs && !anchors.input.has(port)) ends.input = port;
            if (group.outputs && !anchors.output.has(port)) ends.output = port;
            return ends;
          });
          if (group.resize) {
            const editor = vectors.get(key);
            if (editor) editor.channels = channels;
            continue;
          }
          const children = channels.flatMap((ends, index) => {
            const mounted = ends.input || ends.output;
            if (!mounted && !picker) return [];
            const channel = {
              type: "channel", key, index, rgb, label: group.names[index].toUpperCase(),
              editable: picker || (group.inputs && Object.hasOwn(config, key) && Object.hasOwn(step.locals, key)),
            };
            return mounted ? ui.ports(channel, ends) : channel;
          });
          if (children.length) widgets.push(ui.details(children, {
            id: "components:" + key,
            label: rgb ? "RGB" : group.names.join() === "r,g,b,a" ? "RGBA" : "Components",
            components: true,
          }));
        }
        for (const [prefix, { weights, members }] of Object.entries(step.variadic)) {
          if (weights == null || !members.length) continue;
          const children = members.flatMap((name, i) => {
            const port = weights + "." + name;
            if (anchors.input.has(port)) return [];
            return ui.ports({
              type: "weight", binding: weights, name, label: "Input " + (i + 1),
              wired: step.wired.has(port),
            }, { input: port });
          });
          if (children.length) widgets.push(ui.details(children, {
            id: "weights:" + prefix, label: "Weights", components: true,
          }));
        }
        step.layout = { widgets, entry, mediaErrors, facts: told, moving: frame?.moving, traced: !!cache?.tracePoints, tracksDelay, window, animation, reads: [...reads], results: [...results], wholes, refs, weighted: [...weighted] };
      }
      const values = {
        input: Object.create(null),
        output: Object.create(null),
        plots: Object.create(null),
        readouts: Object.create(null),
        active: step.layout.weighted.filter((key) => input(key) !== null),
      };
      for (const [key, value] of step.layout.results) {
        if (value === null || typeof value === "number" || typeof value === "boolean")
          values.output[key] = value;
      }
      for (const {
        type, surface,
        source: { kind, key },
      } of step.layout.refs) {
        const value =
          kind === "config"
            ? config[key]
            : kind === "input"
              ? input(key)
              : (cache?.value?.[key] ?? null);
        if (type === "readout") {
          const id = kind + ":" + key;
          values.readouts[id] = wireValue(value);
          if (editorUi && surface && typeof value === "number") {
            values.numeric ??= Object.create(null);
            values.numeric[id] = toolkit.formatNumber("default", value).text;
          }
          continue;
        }
        if (type === "plot") {
          const id = kind + ":" + key;
          if (stamp && value === null) step.history.delete(id);
          if (typeof value === "number" && !Object.hasOwn(values.plots, id)) {
            const history = step.history.get(id) ?? { values: [] };
            if (stamp && stamp !== history.stamp) {
              history.stamp = stamp;
              history.values.push(value);
              if (history.values.length > 128) history.values.shift();
              step.history.set(id, history);
            }
            values.plots[id] = history.values;
          }
        }
        if (kind === "config") continue;
        values[kind][key] = lists.isPacked(value) ? Array.from({ length: Math.min(128, value.length) }, (_, i) => value.at(i))
          : Array.isArray(value) ? lists.open(value).slice(0, 128) : value;
      }
      const driven = Object.create(null), masked = Object.create(null);
      for (const { weights, members, items } of Object.values(step.variadic)) {
        if (weights == null) {
          if (items == null) for (const name of members) {
            const id = "input:" + name, value = input(name);
            values.readouts[id] = wireValue(value);
            if (editorUi && typeof value === "number") {
              values.numeric ??= Object.create(null);
              values.numeric[id] = toolkit.formatNumber("default", value).text;
            }
          }
          continue;
        }
        const current = Object.create(null);
        let connected = false;
        for (const name of members) {
          const rgb = input(name);
          if (Array.isArray(rgb) && (rgb.length === 3 || rgb.length === 4) && rgb.every(Number.isFinite))
            values.input[name] = rgb.slice(0, 3);
          const key = weights + "." + name;
          connected ||= step.wired.has(key);
          current[name] = input(key);
          if (current[name] === null) values.active = values.active.filter((item) => item !== name);
        }
        if (connected) driven[weights] = current;
        if (editorUi) {
          values.shares ??= Object.create(null);
          values.shares[weights] = toolkit.weightLabels(members, driven[weights] ?? config[weights], values.active);
        }
      }
      for (const key of Object.keys(step.locals)) {
        if (step.wired.has(key) && Object.hasOwn(config, key)) {
          const current = input(key);
          driven[key] = images.has(current) || buffers.has(current) ? wireValue(current) : lists.open(current);
        }
      }
      for (const [key, group] of step.def.compounds) {
        if (group.inputs) {
          const mask = group.names.map((name) => step.wired.has(key + "." + name));
          if (mask.some(Boolean)) masked[key] = mask;
          values.input[key] = lists.open(input(key));
        }
        if (group.outputs) values.output[key] = lists.open(cache?.value[key] ?? null);
      }
      step.listed ??= [shapes, outputs].map(ports => Object.keys(ports).filter(key => isList(ports[key])));
      const counts = [input, result].map((read, side) =>
        Object.fromEntries(step.listed[side].map(key => [key, read(key)?.length]).filter(([, count]) => count !== undefined)));
      const data = { driven, masked, ...values, counts };
      const env = {config, accent:step.def.accent, ...data};
      const widgets = editorUi ? step.layout.widgets.map(w => toolkit.lower(w,env)) : step.layout.widgets;
      return { widgets, ...data, item: cache?.item, media_error: [...mediaErrors].join("\n\n") || undefined, busy: busy || undefined };
    } catch (error) {
      lists.settle();
      return { widgets: [], item: cache?.item, error: step.id + ".display: " + trace(error),
        media_error: [...mediaErrors].join("\n\n") || undefined, busy: busy || undefined };
    } finally {
      motionFrame = mediaErrors = undefined;
      step.clockTick = clocks.leave() ? tick : clockTick;
      leave(null);
    }
  }

  return (payload, module) => {
    const [operation, arg, config, values, dimensions, declaredInputs, connected, feedback] = payload;
    switch (operation) {
      case "installUi": {
        const next = compileUi(arg);
        if (!next.ui || !next.gp || typeof next.lower !== "function" || typeof next.expand !== "function")
          fail("ui", "invalid toolkit");
        toolkit = next;
        editorUi = config ?? editorUi;
        for (const step of live.plan.values()) {
          step.layout = undefined;
          step.displayTimeout = undefined;
        }
        return;
      }
      case "previewNumber": {
        const {binding, profile, gesture} = arg;
        if (gesture.kind !== "scrub" && gesture.kind !== "parse") fail("action", "expected an absolute number edit");
        const value = toolkit.editNumber({...arg, path:"", config:{[binding]:gesture.initial}})[binding];
        return JSON.stringify({value, ...toolkit.formatField(profile, value, arg)});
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
        return;
      case "buffer": {
        let buffer;
        each([exposed.get(arg)?.get(config)], handle => { buffer = bufferFor(handle, values); });
        return buffer;
      }
      case "picture": return picture(arg, config);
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
        return JSON.stringify(resolveInputs(arg, config, values, dimensions));
      case "outputs": {
        const { outputs, labels } = definitions.get(arg);
        const [ports, components] = resolveOutputs(
          outputs, config, inputShapes(values, declaredInputs), dimensions, connected, feedback);
        return JSON.stringify([ports, components, printLabels(labels({ config, connected }).outputs, ports, components)]);
      }
      case "execute":
        return withFreshBuffers(() => JSON.stringify(expose(arg, standalone(arg, config, values))));
      case "previewPlan":
        live.plan = buildPlan(arg, config, live.hz === values ? live : undefined);
        live.hz = values;
        forgetRows(live.plan);
        return;
      case "draw": return drawPictures(arg, config, values);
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
        background.sync(live.plan, live.state.samples);
        return;
      }
      case "preview": {
        const plan = buildPlan([arg], [{ id: arg, kind: arg, sources: {}, actual: config.inputs, interface: config }]);
        const display = describe(plan.get(arg), false, undefined, 0);
        if (editorUi) {
          display.port_cap = toolkit.instruments.portCap?.();
          display.port_label = toolkit.instruments.portLabel;
        }
        return JSON.stringify(display);
      }
      case "displays":
        return JSON.stringify(describeAll(arg, false, live.state.observed ?? live.state.samples));
      case "render":
        return withFreshBuffers(() => refresh(arg.visible, null, {
          editor: true, inspect: arg.inspect, present: !config,
        }));
      case "refresh":
        return withFreshBuffers(() => refresh(arg, config));
      case "shutdown":
        io.sync();
        return background.shutdown();
      case "settle":
        return background.settle(arg).then(String);
      case "serve":
        return background.serve(arg, config);
      case "reset":
        io.sync();
        io.sync(live.plan);
        for (const step of live.plan.values()) {
          step.history.clear();
          step.timeout = step.displayTimeout = step.past = undefined;
        }
        live = new Simulation(live.plan, live.hz);
        background.sync(live.plan);
        published.clear();
        exposed.clear();
        return;
      case "advance": {
        exposed.clear();
        const batch = background.advance(live, arg, config);
        const result = JSON.stringify(batch.progress);
        live.state = batch.state;
        return result;
      }
      case "play": {
        exposed.clear();
        const end = clocks.wall() + config;
        let steps = 0, io_changed = false;
        for (;;) {
          const batch = background.advance(live, arg, { limit: 1, awake: values });
          live.state = batch.state;
          const { progress } = batch;
          steps += progress.steps;
          io_changed ||= !!progress.io_changed;
          if (progress.reached || progress.listening || clocks.wall() >= end)
            return JSON.stringify({ ...progress, steps, io_changed });
        }
      }
      case "compile":
        exposed.clear();
        return compile(arg, config, values);
      default:
        fail(operation, "unknown operation");
    }
  };
});
