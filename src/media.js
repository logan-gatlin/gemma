export default (api) => {
  "use strict";
  const {
    core: { light, mesh }, lists, watch, serialize, deserialize, probe, clocks, sharing, sheet, Retold, make, graph, isSound, enter, leave, buffers,
    extent, mediaShape, fail, trace, record, exactKeys, settled, flat, widthOf, roomOf, bulk,
  } = api;
  const { freezeTree } = lists;

  class Undrawn {
    #make;
    #maker;
    #layered;
    #expired;
    #outlives;
    #kept;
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
    get origin() { return this.#kept ?? this.#maker?.raw; }
    #run(work) {
      const frame = this.#maker, maker = graph.live.plan.get(frame?.id), expired = this.#expired ?? (this.#outlives ? null : maker?.timeout?.error);
      if (expired) throw new Retold(expired);
      const reader = watch.node, own = frame && (reader?.id !== frame.id || reader.display), shut = reader?.shut;
      if (reader) reader.shut = false;
      const clock = own && (frame.step.media.last === frame ? watch.moment : frame.clock);
      if (own) enter(frame.step, frame.raw, { data: this, clock });
      const start = probe.on ? probe.now() : 0;
      try {
        const result = own ? clocks.within(clock, work, () => { frame.step.media.timed = true; }) : work();
        if (own) watch.finished++;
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
        this.#kept = this.#outlives();
        pictures.hold(this.#kept, true);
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

  const filmable = ({ width, height }) => Math.min(width, height) > 1 && 1.5 * height <= 8192;

  function filmed(handle) {
    const data = buffers.get(handle), { width, height } = handle.texture;
    const film = filmable(handle.texture) && data instanceof Undrawn && data.turned("nv12");
    return film ? { size: [width & ~1, height & ~1], data: film } : { size: [width, height], data: pictures.read(handle, "rgba8") };
  }

  function copy(handle, format, place) {
    const data = buffers.get(handle), { width, height } = handle.texture, plain = format === "nv12" ? "rgba8" : format;
    if (data instanceof Undrawn && !data.samples && data.remote) {
      const film = plain !== format && filmable(handle.texture), [w, h] = [width, height].map(side => film ? side & ~1 : side);
      return data.glance(w, h, false, { format: film ? format : plain, place: size => ({ ...place, size }) });
    }
    sharing.write(place, pictures.read(handle, plain));
    return { done: () => true, take: () => ({ width, height, format: plain }) };
  }

  let nextResource = 0;
  function resource(spec, data, extra = {}) {
    const handle = freezeTree({ ...spec, ...extra, resourceId: ++nextResource });
    buffers.set(handle, data);
    return handle;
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

  function allOf(columns) {
    for (const column of columns) column.order?.();
    return columns.map(numbersOf);
  }
  const columnsOf = data => {
    const read = allOf(Object.values(data));
    return Object.fromEntries(Object.keys(data).map((name, i) => [name, read[i]]));
  };

  const bufferFor = (handle, attribute) => numbersOf(columnOf(handle, attribute));

  function readBuffer(handle, attribute) {
    if (lists.isTable(handle)) {
      if (!Object.hasOwn(handle.points, attribute)) fail("points", "expected a column name");
      return lists.read(handle, attribute);
    }
    if (handle?.texture && watch.node?.shut)
      fail("readBuffer", "a display gets a small version of a picture from glance(picture)");
    if (Array.isArray(attribute)) return allOf(attribute.map(name => columnOf(handle, name))).map(data => data.slice());
    return bufferFor(handle, attribute).slice();
  }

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

  function refuseSound(item) {
    if (isSound(item)) fail("sound", "a node that runs in the background cannot take a sound");
  }

  function refuseSounds(item) {
    if (item === null || typeof item !== "object") return;
    refuseSound(item);
    for (const part of Array.isArray(item) ? item : Object.values(item)) refuseSounds(part);
  }

  function pack(root, { known = [], sends = false, cuts = false } = {}) {
    const places = new Map(known.map((item, place) => [item, BigInt(place)])), media = [];
    if (!cuts && pictures.isPlain(root)) {
      refuseSounds(root);
      return { value: root, media, handles: known };
    }
    const copy = item => {
      if (item === null || typeof item !== "object") return item;
      item = lists.solid(item);
      refuseSound(item);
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
    return { value: copy(root), media, handles: places.keys().toArray() };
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

  function mold(handle) {
    if (handle.desk) try { handle.read(); } catch {}
    const data = buffers.get(handle);
    if (handle.mesh) try { columnsOf(data instanceof Undrawn ? data.read() : data); } catch {}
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

  function goOn(quietly = false) {
    const { draft, clock } = watch.node ?? {}, late = !quietly || !draft?.ticking;
    if (!draft || !clock) return false;
    if (late || !draft.passing) draft.passing = { late, until: clock.tick };
    return true;
  }

  const drawn = {
    get last() { return watch.node?.draft?.drawn; },
    set last(value) { if (watch.node?.draft) watch.node.draft.drawn = value; },
  };

  const pictures = make.pictures({ lists, light, buffers, sheet, watch, wall: clocks.wall, Undrawn, Retold, trace, fail, goOn, drawn });

  return {
    Undrawn, copy, filmed, resource, cardTexture, createTexture, createMesh, lateMesh, createPoints, columnOf, columnsOf, bufferFor, readBuffer, PIECE,
    written, spelled, spell, posted, unposted, settleAll, settle, pack, opening, unpack, sizeOf, pictures, mold,
  };
};
