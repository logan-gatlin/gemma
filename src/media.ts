import type { Format, Kind, Mesh, Numbers, Picture, Table } from "../libraries/core/index.ts";
import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Place } from "../libraries/graphics/shared.ts";
import type { Columnar, Columns, Fail, Far, Frame, Kinds, Late, Listed, Opened, Parcel, Pictures, Pixel, Pixels, Remote, Reply, Shared, Strip, Values } from "./types.ts";

type Shaped = Pick<Partial<Mesh>, "faces" | "box" | "closed">;
type Find = (place: bigint) => unknown;
interface Lend { readonly known?: readonly object[]; readonly sends?: boolean; readonly cuts?: boolean }

export default (api: Shared & Values & Kinds) => {
  "use strict";
  const {
    core: { light, mesh }, lists, watch, serialize, deserialize, probe, clocks, sharing, sheet, Retold, troubleOf, make, graph, isSound, enter, leave, buffers,
    extent, mediaShape, trace, record, exactKeys, settled, flat, widthOf, roomOf, bulk,
  } = api, { freezeTree } = lists, fail: Fail = api.fail;

  class Undrawn<T extends Pixels | Columns> implements Late<T> {
    readonly remote: Remote | null;
    readonly size: number;
    samples: T | null;
    #make: (() => T) | null;
    #maker?: Frame | null;
    #layered?: boolean;
    #expired?: string;
    readonly #outlives?: () => unknown;
    #kept?: unknown;
    constructor(make: (() => T) | null, size: number, samples: T | null = null, remote: Remote | null = null, outlives?: () => unknown) {
      this.#make = make;
      this.#outlives = outlives;
      this.remote = remote;
      this.size = size;
      this.samples = samples;
      if (make && watch.node?.raw) this.#maker = watch.node;
    }
    get layered() {
      return this.#layered ??= !this.#outlives && !!this.#maker?.raw?.some(value => !pictures.isPlain(value));
    }
    get origin() { return this.#kept ?? this.#maker?.raw; }
    #run<R>(work: () => R) {
      const frame = this.#maker, maker = frame ? graph.live.plan.get(frame.id) : undefined, expired = this.#expired ?? (this.#outlives ? null : maker?.timeout?.error);
      if (expired) throw new Retold(expired);
      const reader = watch.node, own = frame && (reader?.id !== frame.id || reader.display) ? frame : null, shut = !!reader?.shut;
      if (reader) reader.shut = false;
      const clock = own && (own.step.media.last === own ? watch.moment : own.clock);
      if (own) enter(own.step, own.raw, { data: this, clock });
      const start = probe.on ? probe.now() : 0;
      try {
        const result = own && clock ? clocks.within(clock, work, () => { own.step.media.timed = true; }) : work();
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
        this.samples = this.#run(this.#make ?? fail("media", "nothing makes it"));
        this.#make = this.#maker = null;
        pictures.grow(this.size);
      }
      return this.samples;
    }
    keep() {
      const { remote } = this;
      if (remote) {
        this.#run(() => remote.keep());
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
    glance(...view: Parameters<Remote["glance"]>) {
      return this.#run(() => this.remote?.glance(...view));
    }
    send() {
      const { remote } = this;
      return remote ? this.#run(() => remote.send()) : undefined;
    }
    turned(format: Stored) {
      const { remote } = this;
      return !this.samples && remote ? this.#run(() => remote.read(format)) : undefined;
    }
    expire(error: string) { this.#expired = error; }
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

  const isLate = <T extends Pixels | Columns>(data: Late<T> | T | undefined): data is Late<T> => data instanceof Undrawn;
  const isFar = (column: unknown): column is Far => !!(column as Far | null | undefined)?.desk;
  const contents = <T extends Pixels | Columns>(data: Late<T> | T | undefined): T => isLate(data) ? data.read() : data ?? fail("resource", "expected a live resource handle");

  function filmed(handle: Picture) {
    const data = buffers.get(handle), { width, height } = handle.texture;
    const film = isLate(data) && data.remote?.films && data.turned("nv12");
    return film ? { size: [width & ~1, height & ~1], data: film } : { size: [width, height], data: pictures.read(handle, "rgba8") };
  }

  function copy(handle: Picture, format: Stored, place: Place) {
    const data = buffers.get(handle), { width, height } = handle.texture, plain = format === "nv12" ? "rgba8" : format as Format;
    if (isLate(data) && !data.samples && data.remote) {
      const film = plain !== format && data.remote.films, [w, h] = [width, height].map(side => film ? side & ~1 : side);
      return data.glance(w, h, false, { format: film ? format : plain, place: (size: number) => ({ ...place, size }) });
    }
    sharing.write(place, pictures.read(handle, plain));
    return { done: () => true, take: () => ({ width, height, format: plain }) };
  }

  let nextResource = 0;
  function resource<T extends { readonly texture: Picture["texture"] } | { readonly mesh: Mesh["mesh"] }, X = {}>(spec: T, data: Late<Pixels> | Pixels | Late<Columns> | Columns, extra?: X) {
    const handle = freezeTree({ ...spec, ...extra, resourceId: ++nextResource }) as T & X & { readonly resourceId: number };
    buffers.set(handle, data);
    return handle;
  }

  function owned<T extends Pixels>(values: ArrayLike<number>, Type = values.constructor as Pixel<T>) {
    const own = new Type(new SharedArrayBuffer(values.length * Type.BYTES_PER_ELEMENT));
    own.set(values);
    return own;
  }

  function packed<T extends Pixels>(value: unknown, Type: Pixel<T>, path: string) {
    if (!(value instanceof Type) && !Array.isArray(value) && !(Object.is(Type, Float16Array) && value instanceof Float32Array))
      fail(path, "expected packed data");
    if (Array.isArray(value)) {
      for (const n of value) {
        if (
          !Number.isFinite(n) ||
          (Object.is(Type, Uint8Array) && (!Number.isInteger(n) || n < 0 || n > 255))
        )
          fail(path, "invalid sample");
      }
    }
    return finite(owned(value, Type), path);
  }

  function finite<T extends Pixels>(own: T, path: string) {
    if (own instanceof Uint8Array) return own;
    const words = new Uint32Array(own.buffer), [low, high] = own instanceof Float16Array ? [0x7c00, 0x7c000000] : [0x7f800000, 0x7f800000];
    for (let i = 0; i < words.length; i++) {
      const word = words[i];
      if ((word & low) === low || (word & high) === high) fail(path, "non-finite sample");
    }
    return own;
  }

  const cardTextures = new WeakMap<object, { readonly owner: string; readonly preview: (handle: Picture) => Picture; view?: Picture }>();
  function cardTexture(id: string, handle: Picture) {
    const item = cardTextures.get(handle);
    if (!item || item.owner !== id) return handle;
    return item.view ??= item.preview(handle);
  }

  function wellFormed<T extends Pixels>(data: unknown, Type: Pixel<T>, size: number, path: string) {
    if (!(data instanceof Type) || data.length !== size)
      fail(path, "expected the function to return a " + Type.name + " of " + size + " samples");
    return finite(owned<T>(data), path);
  }

  function createTexture({ width, height, format = "rgba8", ...rest }: { readonly width: unknown; readonly height: unknown; readonly format?: Format }, samples: Remote | Pixels | Numbers | (() => unknown), preview?: (handle: Picture) => Picture): Picture {
    exactKeys(rest, [], "texture");
    const { channels, Type } = pictures.formatOf(format), spec = { texture: { format, width: extent(width, "width", 1), height: extent(height, "height", 1) } };
    const size = spec.texture.width * spec.texture.height * channels, draws = typeof samples === "function";
    if (draws || samples && "desk" in samples) {
      const remote = draws ? null : samples;
      if (remote) pictures.enlist(remote.desk);
      const draw = () => draws ? wellFormed(samples(), Type, size, "texture") : owned(pictures.samplesOf(format, samples.read(format)));
      const handle = resource(spec, new Undrawn(draw, size * Type.BYTES_PER_ELEMENT, null, remote));
      if (preview && watch.node) cardTextures.set(handle, { owner: watch.node.id, preview });
      return handle;
    }
    if (samples?.length !== size) fail("texture", "incorrect sample count");
    const data = packed(samples, Type, "texture");
    pictures.grow(data.byteLength);
    return resource(spec, data);
  }

  const settledColumns = new WeakSet<object>(), numbersOf = <T>(column: T | Far) => isFar(column) ? column.read() : column;
  function columnFrom(column: unknown, path: string) {
    if (isFar(column)) {
      pictures.enlist(column.desk);
      return column;
    }
    if (settledColumns.has(column as object)) return column as Float32Array;
    const values = packed(column, Float32Array, path);
    settledColumns.add(values);
    return values;
  }

  function shapeMesh(attributes: Table<Kind>, vertices?: number, { faces = [], box, closed, ...rest }: Shaped = {}) {
    exactKeys(rest, [], "mesh");
    const spec = { mesh: mediaShape(mesh(attributes), "mesh").mesh ?? {} };
    const build = (columns: Table<unknown>): Columns => {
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
    const finish = (data: Late<Columns> | Columns): Mesh => resource(spec, data, { vertices: vertices ?? 0, faces, ...(box && { box }), ...(closed !== undefined && { closed }) });
    return { spec, build, finish };
  }

  function createMesh(attributes: Table<Kind>, columns: Table<unknown>, vertices?: number, options?: Shaped) {
    const { build, finish } = shapeMesh(attributes, vertices, options);
    return finish(build(columns));
  }

  function lateMesh(attributes: Table<Kind>, columns: () => Table<unknown>, vertices: number, { outlives, ...options }: Shaped & { outlives?(): readonly object[] } = {}) {
    const { spec, build, finish } = shapeMesh(attributes, extent(vertices, "vertices", 0, Number.MAX_SAFE_INTEGER), options);
    const size = Object.values(spec.mesh).reduce((sum, attr) => sum + roomOf(attr), 0) * Float32Array.BYTES_PER_ELEMENT;
    return finish(new Undrawn(() => build(columns()), vertices * size, null, null, outlives));
  }

  function createPoints(attributes: Table<Kind>, columns: Table<unknown>, length?: number, { box }: Pick<Shaped, "box"> = {}) {
    exactKeys(record(columns, "points"), Object.keys(record(attributes, "points")), "points");
    const entries = Object.entries(columns).map(([key, given]): readonly [name: string, width: number, data: Strip] => {
      const path = "points." + key, own = isFar(given) ? given : lists.dataOf(given), type = attributes[key];
      const width = own && own !== given ? (given as { readonly width: number }).width : flat.includes(type) || type?.items === "number" && typeof type.length === "number" && type.length > 0 ? widthOf(type) : fail(path, "expected a number, a fixed vector, a string or a boolean");
      const list = given as ArrayLike<unknown> | undefined, count = extent(((own ?? list)?.length ?? NaN) / (width > 0 ? width : 1), path);
      length ??= count;
      if (length !== count) fail(path, "inconsistent length");
      if (own?.desk) pictures.enlist(own.desk);
      const data = own ?? (width < 0 ? Array.from(list ?? []).every(word => typeof word === type) && Array.from(list ?? []) : lists.copied(given as ArrayLike<number>, width));
      return data ? [key, width, data] : fail(path, "invalid value");
    });
    return lists.build(entries, extent(length ?? 0, "length"), box);
  }

  function columnOf(handle: Picture | Mesh | Columnar, attribute = ""): Pixels | Strip {
    if (lists.isTable(handle)) return lists.dataOf(handle.columns[attribute]) ?? fail("points", "expected a column name");
    if (!buffers.has(handle)) return fail("resource", "expected a live resource handle");
    if ("texture" in handle) return pictures.read(handle, (attribute || "rgba8") as Format);
    if (!Object.hasOwn(handle.mesh, attribute)) fail("mesh", "expected an attribute name");
    const column = contents(buffers.get(handle))[attribute];
    settledColumns.add(column);
    return column;
  }

  function allOf<T>(columns: readonly (T | Far)[]) {
    for (const column of columns) if (isFar(column)) column.order?.();
    return columns.map(column => numbersOf(column));
  }
  const columnsOf = (data: Columns): Table<Float32Array> => {
    const read = allOf(Object.values(data));
    return Object.fromEntries(Object.keys(data).map((name, i) => [name, read[i]]));
  };

  const bufferFor = (handle: Picture | Mesh | Columnar, attribute?: string) => numbersOf(columnOf(handle, attribute));

  function readBuffer(handle: Picture | Mesh | Columnar, attribute?: string | readonly string[]) {
    if (lists.isTable(handle)) {
      const name = String(attribute);
      if (!Object.hasOwn(handle.points, name)) fail("points", "expected a column name");
      return lists.read(handle, name);
    }
    if (buffers.has(handle) && "texture" in handle && watch.node?.shut)
      fail("readBuffer", "a display gets a small version of a picture from glance(picture)");
    if (typeof attribute === "object") return allOf(attribute.map(name => columnOf(handle, name))).map(data => data.slice());
    return bufferFor(handle, attribute).slice();
  }

  const shared = (data: Pixels) => data.buffer instanceof SharedArrayBuffer ? data : owned<Pixels>(data);

  function lend(item: Picture | Mesh, sends: boolean): Parcel {
    if ("mesh" in item) {
      const held = buffers.get(item);
      return { handle: item, data: columnsOf(contents(held)), size: isLate(held) ? held.size : undefined };
    }
    const held = buffers.get(item), late = isLate(held) ? held : null, parcel = sends && late && !late.samples && late.send();
    if (late && parcel) return { handle: item, parcel, size: late.size };
    const data = shared(contents(held));
    if (late) late.samples = data;
    else buffers.set(item, data);
    return { handle: item, data, size: late?.size };
  }

  const PIECE = 16_384, written = new WeakMap<object, { readonly pieces: readonly Uint8Array[]; readonly starts: readonly number[] }>(), spelled = new WeakMap<object, Uint8Array>();
  const spell = (column: unknown) => new Uint8Array(serialize(column));

  function cut(list: readonly unknown[], copy: (item: unknown) => unknown): Parcel {
    const pieces: Uint8Array[] = [], sizes: number[] = [];
    let run: unknown[] = [], load = 0, whole = true;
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

  function* join({ pieces, sizes, whole, weight }: Extract<Parcel, { readonly pieces: unknown }>, handles: readonly unknown[], prior: unknown): Generator<undefined, readonly unknown[]> {
    const known = written.get(prior as object), old = prior as readonly unknown[], list: unknown[] = [], kept: Uint8Array[] = [];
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
      for (const item of deserialize(piece)) list.push(settle(item, i => handles[Number(i)]));
      yield;
    }
    if (same) return old;
    settled.add(Object.freeze(lists.mark(list)));
    pictures.know(list, weight);
    if (whole) written.set(list, { pieces: kept, starts: sizes.map((_, i) => sizes.slice(0, i).reduce((sum, size) => sum + size, 0)) });
    return list;
  }

  function posted(value: unknown): Listed | false {
    if (!lists.isTable(value)) return lists.isPacked(value) && !value.rows && lists.send(value);
    const { columns, length } = value, tokens = Object.values(columns);
    return { table: Object.keys(columns).map((name, i) => [name, tokens[i].width]), columns: tokens.map(token => lists.dataOf(token) ?? []), length };
  }
  const unposted = (list: Listed, columns: readonly Strip[]) =>
    list.table ? lists.build(list.table.map(([name, width], i) => [name, width, columns[i]]), list.length) : lists.load({ ...list, columns });

  function* loaded(list: Listed, old: unknown): Generator<undefined, object> {
    const before: readonly Strip[] = lists.isPacked(old) ? old.columns : [], columns: Strip[] = [];
    for (const [i, column] of list.columns.entries()) {
      const last = column instanceof Uint8Array && spelled.get(before[i]);
      if (last && Buffer.compare(last, column) === 0) columns.push(before[i]);
      else if (column instanceof Uint8Array) {
        columns.push(deserialize(column));
        spelled.set(columns[i], column);
        yield;
      } else columns.push(column);
    }
    return unposted(list, columns);
  }

  function settleAll<T extends object>(whole: T, find: Find) {
    const item = whole as Record<string | number, unknown>, keys = Array.isArray(whole) ? null : Object.keys(whole), { length } = keys ?? whole as unknown[];
    for (let i = 0; i < length; i++) {
      const key = keys ? keys[i] : i, part = item[key];
      if (typeof part !== "bigint" && (part === null || typeof part !== "object")) continue;
      const next = settle(part, find);
      if (next !== part) item[key] = next;
    }
    return whole;
  }

  function settle(item: unknown, find: Find): unknown {
    if (typeof item === "bigint") return find(item);
    if (item === null || typeof item !== "object") return item;
    return Object.freeze(Array.isArray(item) ? lists.mark(settleAll(item, find)) : settleAll(item, find));
  }

  function refuseSound(item: unknown) {
    if (isSound(item)) fail("sound", "a node that runs in the background cannot take a sound");
  }

  function refuseSounds(item: unknown) {
    if (item === null || typeof item !== "object") return;
    refuseSound(item);
    for (const part of Array.isArray(item) ? item : Object.values(item)) refuseSounds(part);
  }

  function pack(root: unknown, { known = [], sends = false, cuts = false }: Lend = {}) {
    const places = new Map<unknown, bigint>(known.map((item, place) => [item, BigInt(place)])), media: Parcel[] = [];
    if (!cuts && pictures.isPlain(root)) {
      refuseSounds(root);
      return { value: root, media, handles: known };
    }
    const copy = (given: unknown): unknown => {
      if (given === null || typeof given !== "object") return given;
      const item = lists.solid(given) as object;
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
        media.push(list ? { list: { ...list, columns: list.columns.map(column => isFar(column) ? lists.numbersOf(column, 0) : cuts && Array.isArray(column) ? spell(column) : column) } } : lend(item as Picture | Mesh, sends));
      }
      return places.get(item);
    };
    return { value: copy(root), media, handles: places.keys().toArray() as object[] };
  }

  function* opening({ value, media = [] }: Pick<Reply, "value" | "media">, known: readonly object[] = [], before: readonly unknown[] = []): Generator<undefined, Opened> {
    const handles = [...known], joined: unknown[] = [];
    for (const part of media) {
      if (part.pieces || part.list) {
        const old = before[joined.length], made = part.pieces ? yield* join(part, handles, old) : yield* loaded(part.list, old);
        joined.push(made);
        handles.push(made);
        continue;
      }
      const { handle, data, size, parcel } = part, late = size === undefined ? null : "texture" in handle
        ? new Undrawn(parcel ? () => pictures.receive(handle.texture.format, parcel) : null, size, data as Pixels | undefined) : new Undrawn(null, size, data as Columns | undefined);
      handles.push(resource(handle, late ?? data as Pixels | Columns));
    }
    return { value: settle(value, i => handles[Number(i)]), handles, joined };
  }

  function unpack(...parcel: Parameters<typeof opening>) {
    const work = opening(...parcel);
    for (;;) {
      const { done, value } = work.next();
      if (done) return value;
    }
  }

  function mold(handle: Picture | Mesh | Far) {
    if (isFar(handle)) try { handle.read(); } catch {}
    if ("mesh" in handle) try { columnsOf(contents(buffers.get(handle))); } catch {}
  }

  function sizeOf(value: unknown, held = false): number {
    if (typeof value === "string") return 24 + value.length * 2;
    if (value === null || typeof value !== "object") return 8;
    if (lists.isPacked(value)) return lists.sizeOf(value, sizeOf);
    if (buffers.has(value)) {
      return held && "texture" in value ? 32 : pictures.bytesOf(value);
    }
    if (lists.isTable(value)) return sizeOf(lists.tableOf(value), held);
    let bytes = 32;
    if (Array.isArray(value)) {
      for (const item of value) bytes += sizeOf(item, held);
    } else {
      for (const [key, item] of Object.entries(value)) bytes += 16 + key.length * 2 + sizeOf(item, held);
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
    get last(): unknown { return watch.node?.draft?.drawn; },
    set last(value) { if (watch.node?.draft) watch.node.draft.drawn = value; },
  };

  const pictures: Pictures = make.pictures({ lists, light, buffers, sheet, watch, wall: clocks.wall, isLate, Retold, troubleOf, trace, fail, goOn, drawn });

  return {
    Undrawn, isLate, copy, filmed, resource, cardTexture, createTexture, createMesh, lateMesh, createPoints, columnOf, columnsOf, bufferFor, readBuffer, PIECE,
    written, spelled, spell, posted, unposted, settleAll, settle, pack, opening, unpack, sizeOf, pictures, mold,
  };
};
