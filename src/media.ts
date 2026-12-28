import { literal } from "../libraries/core/internal.ts";
import type { Format, Glance, Kind, Mesh, Picture, PictureSource, Size, Table } from "../libraries/core/index.ts";
import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Place } from "../libraries/graphics/shared.ts";
import type { Built, Columnar, Columns, Derived, Drawn, Fail, Far, Kinds, List, Late, Listed, Opened, Parcel, Pictures, Pixel, Pixels, Remote, Reply, Results, Shared, Show, Strip, Values } from "./types.ts";

type Shaped = Pick<Partial<Mesh>, "faces" | "box" | "closed">;
type Find = (place: bigint) => unknown;
interface Lend { readonly across?: number; readonly known?: readonly object[]; readonly sends?: boolean; readonly cuts?: boolean; readonly numberOf?: (look: Show) => string }

export default (api: Shared & Values & Kinds) => {
  "use strict";
  const {
    core: { array, boolean, mesh, number, optional, string, struct, union, vector }, lists, watch, serialize, deserialize, probe, clocks, sharing, sheet, Retold, troubleOf, make, graph, enter, leave, buffers, about,
    checkedValue, closures, snapshot, sameValue, extent, shape, trace, record, exactKeys, widthOf, roomOf, bulk,
  } = api, { freezeTree, isFar, own, owned: stored } = lists, fail: Fail = api.fail, plain: Values["plain"] = api.plain;

  const { prepare, forFace, Undrawn, Unmade, isLate, isUnmade, pairOf } = make.late({ clocks, enter, fail, graph, leave, probe, Retold, trace, troubleOf, watch, grow: bytes => pictures.grow(bytes), hold: value => pictures.hold(value), isPlain: value => pictures.isPlain(value) });
  const contents = <T extends Pixels | Columns>(data: Late<T> | T | undefined): T => isLate(data) ? data.read() : data ?? fail("resource", "expected a live resource handle");

  function filmed(given: Picture) {
    const handle = pictures.real(given), data = buffers.get(handle), { width, height } = pictures.shapeOf(handle);
    const film = isLate(data) && data.remote?.films && data.turned("nv12");
    return film ? { size: [width & ~1, height & ~1], data: film } : { size: [width, height], data: pictures.read(handle, "rgba8") };
  }

  function printFormat(given: Picture) {
    const { format } = pictures.shapeOf(pictures.real(given));
    return format === "rgba8" || format === "r8" ? "rgba8" : "rgba16f";
  }

  function copy(given: Picture, format: Stored, place: Place) {
    const handle = pictures.real(given), data = buffers.get(handle), { width, height } = pictures.shapeOf(handle), plain = format === "nv12" ? "rgba8" : format as Format;
    if (isLate(data) && !data.samples && data.remote) {
      const film = plain !== format && data.remote.films, [w, h] = [width, height].map(side => film ? side & ~1 : side);
      return data.glance(w, h, false, { format: film ? format : plain, place: (size: number) => ({ ...place, size }) });
    }
    sharing.write(place, pictures.read(handle, plain));
    return { done: () => true, take: () => ({ width, height, format: plain }) };
  }

  let nextResource = 0;
  function numbersIn(handle: Picture) {
    if (watch.node?.shut) fail("data", "a display gets a small version of a texture from glance(texture)");
    return own(pictures.read(handle));
  }
  type Handle<T> = T extends Pick<Drawn, "texture"> ? Picture : Mesh;
  function formed<T extends Drawn | Built>(given: T, extra?: Results): Handle<T> {
    const told: Drawn | Built = freezeTree(given);
    let handle: object;
    if ("texture" in told) {
      const { width, height } = told.texture;
      handle = lists.readable({ width, height }, { data: () => numbersIn(handle as Picture) }, false, extra);
    } else {
      const { mesh, vertices, resourceId, ...trim } = told;
      handle = lists.readable(trim, Object.fromEntries(Object.keys(mesh).map(name => [name, () => own(bufferFor(handle as Mesh, name))])), true, extra);
    }
    about.set(handle, told);
    return handle as Handle<T>;
  }
  function withFields(value: object, extra?: Results) {
    if (sameValue(extra, lists.extraOf(value))) return value;
    if (buffers.has(value)) {
      const handle = formed(about.get(value), extra);
      buffers.set(handle, buffers.get(value)!);
      return handle;
    }
    if (lists.isTable(value)) return lists.namedTable(value, extra);
    const table = lists.supplied(value);
    return table ? lists.tableOf(lists.namedTable(table, extra)) : lists.named(value as List, extra);
  }
  function resource<T extends Omit<Drawn, "resourceId"> | Omit<Built, "resourceId">>(spec: T, data: Late<Pixels> | Pixels | Late<Picture> | Late<Columns> | Columns) {
    const handle = formed({ ...spec, resourceId: ++nextResource } as unknown as Drawn | Built) as Handle<T>;
    buffers.set(handle, data);
    return handle;
  }

  function opened({ width, height }: Size, data: Late<Picture>) {
    const texture = Object.defineProperty({ width, height }, "format", { get: () => pictures.shapeOf(pictures.real(handle)).format }) as Drawn["texture"];
    const handle: Picture = resource({ texture }, data);
    return handle;
  }

  function owned<T extends Pixels>(values: ArrayLike<number>, Type: Pixel<T>) {
    const data = new Type(new SharedArrayBuffer(values.length * Type.BYTES_PER_ELEMENT));
    if (Array.isArray(values)) for (const [i, n] of values.entries()) data[i] = typeof n === "number" ? n : NaN;
    else data.set(values);
    return own(data);
  }

  const valid = new WeakSet<object>();
  function finite<T extends Pixels>(own: T, path: string) {
    if (own instanceof Uint8Array || valid.has(own)) return own;
    for (let i = 0; i < own.length; i++) if (!Number.isFinite(own[i])) fail(path, "expected numbers without NaN and Infinity");
    valid.add(own);
    return own;
  }

  function painted(size: Size, data: unknown, path: string): Picture {
    const count = size.width * size.height, format = pictures.formatFor(data, count);
    if (!format) fail(path, `expected ${4 * count} or ${count} numbers in a Uint8Array, ${4 * count} in a Float16Array, or ${count} or ${2 * count} in a Float32Array`);
    const pixels = finite(stored.has(data as object) ? data as Pixels : owned(data as Pixels, pictures.formatOf(format).Type), path);
    pictures.grow(pixels.byteLength);
    return resource({ texture: { format, ...size } }, pixels);
  }

  function fieldsOf(given: unknown, needs: readonly string[], path: string, words: string): Table<unknown> {
    plain(given, path);
    if (!needs.every(name => Object.hasOwn(given, name))) return fail(path, "expected " + words);
    return Object.fromEntries(Object.entries(given));
  }

  function extras(fields: Results, path: string) {
    return Object.keys(fields).length ? snapshot(fields, path, true) : undefined;
  }

  function pictureFrom(given: unknown, path: string, user = true): Picture {
    const from = lists.sourceOf(given) as Picture | undefined, copied = from && !Object.hasOwn(given as object, "data");
    const { width, height, data, ...rest } = fieldsOf(copied ? { ...given as object, data: () => from.data } : given, ["width", "height", "data"], path, "a texture, { width, height, data }");
    const extra = extras(rest, path);
    if (copied && width === from.width && height === from.height) return withFields(from, extra) as Picture;
    const size = { width: extent(width, path + ".width", 1), height: extent(height, path + ".height", 1) }, at = path + ".data";
    const picture = typeof data === "function" ? opened(size, new Unmade(() => painted(size, data(), at), null, user)) : painted(size, data, at);
    return withFields(picture, extra) as Picture;
  }

  const displayed = new WeakMap<object, Picture>();
  function forDisplay(given: PictureSource) {
    if (pictures.isPicture(given)) return given;
    const known = displayed.get(given);
    if (known) return known;
    const made = pictureFrom(given, "picture");
    if (Object.isFrozen(given)) displayed.set(given, made);
    return made;
  }

  const results = new WeakMap<object, Map<string, () => unknown>>();
  function asked(source: unknown, field: string, item: unknown): unknown {
    if (typeof item !== "function") return item;
    let fields = results.get(source as object);
    if (!fields) results.set(source as object, fields = new Map());
    const prior = fields.get(field);
    if (prior) return prior();
    try {
      const value: unknown = clocks.data(() => item());
      fields.set(field, () => value);
      return value;
    } catch (error) {
      fields.set(field, () => { throw error; });
      throw error;
    }
  }
  const widths: Table<readonly number[]> = { normal: [3], uv: [2], color: [3, 4], face: [1] };
  const trim = struct({
    box: optional(array(vector(2), 3)), closed: optional(boolean()),
    faces: optional(array(struct({
      id: number(), name: string(), size: vector(2), corners: array(vector(2)), neighbors: array(union(struct({ face: number(), edge: number() }), literal(null))),
    }))),
  });

  function meshFrom(given: unknown, path: string, more: Table<Kind> = {}): Mesh {
    const { box, closed, faces, position, ...columns } = fieldsOf(given, ["position"], path, "a mesh, { position }");
    const vertices = columnFrom(asked(given, "position", position), path + ".position"), corners = vertices.length / 3;
    if (!Number.isInteger(corners / 3)) fail(path + ".position", "expected nine numbers for each triangle, but there are " + vertices.length);
    const looks = box == null && closed == null && faces == null ? undefined : checkedValue(trim, { box: box ?? undefined, closed: closed ?? undefined, faces: faces ?? undefined }, path) as Shaped;
    const kinds: Record<string, Kind> = Object.create(null), held: Record<string, Float32Array | Far> = Object.create(null);
    const extra: Record<string, unknown> = Object.create(null);
    kinds.position = lists.typeOf(3);
    held.position = vertices;
    for (const name in columns) {
      const sizes = name !== "color" && Object.hasOwn(more, name) ? [roomOf(more[name])] : Object.hasOwn(widths, name) ? widths[name] : undefined;
      if (!sizes) {
        extra[name] = columns[name];
        continue;
      }
      const column = asked(given, name, columns[name]);
      if (column == null) continue;
      const at = `${path}.${name}`, values = columnFrom(column, at), { length } = values;
      const width = corners ? length / corners : sizes[sizes.length - 1];
      if (!sizes.includes(width) || length !== corners * width) fail(at, `expected ${sizes.map(size => size * corners).join(" or ")} numbers, ${sizes.join(" or ")} for each corner, but there are ${length}`);
      if (name === "color" && width === 3) {
        const rgb = numbersOf(values), rgba = new Float32Array(new SharedArrayBuffer(corners * 4 * Float32Array.BYTES_PER_ELEMENT));
        for (let i = 0, j = 0; i < length; i += 3, j += 4) {
          rgba[j] = rgb[i], rgba[j + 1] = rgb[i + 1], rgba[j + 2] = rgb[i + 2], rgba[j + 3] = 1;
        }
        held[name] = own(rgba);
        kinds[name] = lists.typeOf(4);
      } else {
        held[name] = values;
        kinds[name] = lists.typeOf(width > 1 ? width : 0);
      }
    }
    return withFields(resource({ mesh: kinds, vertices: corners, faces: [], ...looks }, held), extras(extra, path)) as Mesh;
  }

  function tableFrom(given: unknown, path: string, fields: Table<Kind> = {}): Columnar {
    const { length, ...columns } = fieldsOf(given, ["length"], path, "a list, or columns with their length"), count = extent(length, path + ".length", 0, Number.MAX_SAFE_INTEGER);
    const extra: Record<string, unknown> = Object.create(null), entries: [string, number, Strip][] = [];
    for (const name in fields) if (!fields[name].optional && (!Object.hasOwn(columns, name) || columns[name] == null)) fail(path, "missing " + name);
    for (const [name, column] of Object.entries(columns)) {
      const at = `${path}.${name}`, field = Object.hasOwn(fields, name) && fields[name];
      if (field && column == null) continue;
      const found = lists.columnFrom(asked(given, name, column), count, field ? widthOf(field) : 0);
      if (!found && !field) {
        extra[name] = column;
        continue;
      }
      const [width, data] = found ?? fail(at, `expected one flat list with a number, a vector, a text or a boolean for each of the ${count} items`);
      if (isFar(data)) pictures.enlist(data.desk);
      entries.push([name, width, data ?? fail(at, "expected numbers without Infinity, and NaN only where a whole item is missing")]);
    }
    return lists.build(entries, count, extras(extra, path));
  }

  function fromRecord({ type, mesh, items }: Kind, given: unknown, path: string, user = true) {
    return type === "texture" ? pictureFrom(given, path, user) : type === "mesh" ? meshFrom(given, path, mesh) : tableFrom(given, path, items?.fields);
  }

  function fromCard(texture: Drawn["texture"], remote: Remote): Picture {
    const { width, height, format } = texture, { channels, Type } = pictures.formatOf(format);
    pictures.enlist(remote.desk);
    const read = () => owned(pictures.samplesOf(format, remote.read(format)), Type);
    return resource({ texture }, new Undrawn(read, width * height * channels * Type.BYTES_PER_ELEMENT, null, remote));
  }

  const lateTexture = (size: Size, from: Derived) => opened(size, new Unmade(from.make, from));

  const numbersOf = <T>(column: T | Far) => isFar(column) ? column.read() : column;
  function columnFrom(column: unknown, path: string) {
    if (isFar(column)) {
      pictures.enlist(column.desk);
      return column;
    }
    if (column instanceof Float32Array && stored.has(column)) return finite(column, path);
    if (!Array.isArray(column) && !lists.isColumn(column)) fail(path, "expected one list of numbers");
    return finite(owned(column as ArrayLike<number>, Float32Array), path);
  }

  const models = new WeakMap<object, Picture>();
  function lateMesh(attributes: Table<Kind>, columns: () => Table<unknown>, vertices: number, { outlives, preview, faces = [], box, closed }: Shaped & { outlives?(): readonly object[]; preview?(mesh: Mesh): Picture | null } = {}) {
    extent(vertices, "vertices", 0, Number.MAX_SAFE_INTEGER);
    const kinds = shape(mesh(attributes), "mesh").mesh ?? {}, size = Object.values(kinds).reduce((sum, attr) => sum + roomOf(attr), 0) * Float32Array.BYTES_PER_ELEMENT;
    const build = () => {
      const data = record(columns(), "mesh");
      exactKeys(data, Object.keys(kinds), "mesh");
      return Object.fromEntries(Object.entries(data).map(([key, column]) => {
        const values = columnFrom(column, "mesh." + key);
        if (values.length !== vertices * roomOf(kinds[key])) fail(key, "inconsistent vertex count");
        return [key, values];
      }));
    };
    const made = resource({ mesh: kinds, vertices, faces, ...box && { box }, ...closed !== undefined && { closed } }, new Undrawn(build, vertices * size, null, null, outlives));
    if (preview) {
      const texture = { format: "rgba8" as const, width: 1, height: 1 };
      models.set(made, resource({ texture }, new Unmade(() => preview(made) ?? resource({ texture }, new Uint8Array(4)))));
    }
    return made;
  }

  function columnOf(handle: Picture | Mesh | Columnar, attribute = ""): Pixels | Strip {
    if (lists.isTable(handle)) return lists.dataOf(lists.short(handle).columns[attribute]) ?? fail("points", "expected a column name");
    if (!buffers.has(handle)) return fail("resource", "expected a live resource handle");
    if (pictures.isPicture(handle)) return pictures.read(handle, (attribute || "rgba8") as Format);
    if (!Object.hasOwn(about.get(handle).mesh, attribute)) fail("mesh", "expected an attribute name");
    return contents(buffers.get(handle))[attribute];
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

  function pixelsAs(given: Picture | Glance, format: Format) {
    if (buffers.has(given)) {
      if (watch.node?.shut) fail("data", "a display gets a small version of a texture from glance(texture)");
      return own(pictures.read(given, format));
    }
    const { width, height, data } = given;
    return pictures.turn(data, pictures.formatFor(data, width * height) ?? fail("texture", "expected packed data"), format);
  }

  const encoded = new WeakMap<object, Uint8Array>();

  function lend(given: Picture | Mesh, sends: boolean, across?: number): Parcel | null {
    if (!pictures.isPicture(given)) {
      const held = buffers.get(given);
      return { handle: about.get(given), data: columnsOf(contents(held)), size: isLate(held) ? held.size : undefined };
    }
    const part = prepare(() => sent(given, sends, across)), held = buffers.get(given);
    const readFault = isLate(held) ? held.readFault : undefined;
    if (part instanceof Retold) return { handle: about.get(given), failed: { by: part.by, message: part.message }, readFault };
    return part && readFault ? { ...part, readFault } : part;
  }

  function sent(given: Picture, sends: boolean, across?: number) {
    const item = pictures.real(given), handle = about.get(item), held = buffers.get(item), late = isLate(held) ? held : null, parcel = sends && late && !late.samples && late.send();
    if (across !== undefined) {
      const carried = held && encoded.get(held);
      if (carried) return { handle, blocks: carried };
      if (across && !late?.readFault) {
        try {
          const blocks = api.graphics("blocks.ts").compress(item, handle.texture.format, pictures.enlist, across);
          if (blocks === null) return null;
          if (blocks) return { handle, blocks };
        } catch (error) {
          if (troubleOf(error).passing === "late") return null;
        }
      }
      if (late && !late.samples && late.remote && !late.remote.ready()) return null;
    }
    if (late && parcel) return { handle, parcel, size: late.size };
    return { handle, data: contents(held), size: late?.size };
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
    own(lists.mark(list));
    pictures.know(list, weight);
    if (whole) written.set(list, { pieces: kept, starts: sizes.map((_, i) => sizes.slice(0, i).reduce((sum, size) => sum + size, 0)) });
    return list;
  }

  function posted(value: unknown): Listed | false {
    const table = lists.isTable(value) ? value : lists.supplied(value as object);
    if (!table) return lists.isPacked(value) && !value.rows && lists.send(value);
    const { columns, length } = lists.short(table), tokens = Object.values(columns);
    return { rows: table !== value, table: Object.keys(columns).map((name, i) => [name, tokens[i].width]), columns: tokens.map(token => lists.dataOf(token) ?? []), length };
  }

  function* loaded(list: Listed, old: unknown, extra?: Results): Generator<undefined, object> {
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
    return unposted(list, columns, extra);
  }

  function unposted(list: Listed, columns: readonly Strip[], extra?: Results) {
    if (!list.table) return lists.load({ ...list, columns });
    const table = lists.build(list.table.map(([name, width], i) => [name, width, columns[i]]), list.length, extra);
    return list.rows ? lists.tableOf(table) : table;
  }

  function settleAll<T extends object>(whole: T, find: Find) {
    const items = whole as Record<string, unknown>;
    if (Array.isArray(whole)) for (let i = 0; i < whole.length; i++) whole[i] = settle(whole[i], find, whole);
    else for (const key of Object.keys(items)) items[key] = settle(items[key], find, whole);
    return whole;
  }

  function settle(item: unknown, find: Find, parent?: object): unknown {
    if (typeof item === "bigint") {
      const found = find(item);
      if (parent && typeof found === "function") closures.add(parent);
      return found;
    }
    if (item === null || typeof item !== "object") return item;
    if (!lists.isTyped(item) && !Object.isFrozen(item)) settleAll(item, find);
    if (!closures.has(item)) return own(Array.isArray(item) ? lists.mark(item) : item);
    if (parent) closures.add(parent);
    return Object.freeze(item);
  }

  function pack(root: unknown, { known = [], across, sends = false, cuts = false, numberOf }: Lend = {}) {
    const places = new Map<unknown, bigint>(known.map((item, place) => [item, BigInt(place)])), media: Parcel[] = [];
    if (!cuts && pictures.isPlain(root)) return { value: root, media, handles: known };
    let pending = false;
    const copy = (given: unknown): unknown => {
      if (typeof given === "function" && numberOf) {
        if (!places.has(given)) {
          media.push({ look: numberOf(given as Show) });
          places.set(given, BigInt(places.size));
        }
        return places.get(given);
      }
      if (given === null || typeof given !== "object" || lists.isTyped(given)) return given;
      const item = lists.solid(given) as object;
      if (!places.has(item)) {
        const weight = cuts ? pictures.find(item) : NaN;
        if (weight < PIECE) return item;
        const fields = lists.extraOf(item), extra = fields && copy(fields);
        const list = posted(item);
        if (!list && Array.isArray(item)) {
          if (!extra && !(weight >= PIECE)) return item.map(copy);
          media.push({ ...cut(item, copy), extra });
          places.set(item, BigInt(places.size));
          return places.get(item);
        }
        if (!list && !bulk(item))
          return Object.fromEntries(Object.entries(item).map(([key, value]) => [key, copy(value)]));
        places.set(item, BigInt(places.size));
        if (list) media.push({ extra, list: { ...list, columns: list.columns.map(column => isFar(column) ? lists.numbersOf(column, 0) : cuts && Array.isArray(column) ? spell(column) : column) } });
        else {
          const part = lend(item as Picture | Mesh, sends, across);
          if (part) media.push({ ...part, extra });
          else pending = true;
        }
      }
      return places.get(item);
    };
    const value = copy(root);
    if (pending) {
      pictures.flush();
      throw pictures.card.trouble("late");
    }
    return { value, media, handles: places.keys().toArray() as object[] };
  }

  function* opening({ value, media = [] }: Pick<Reply, "value" | "media">, known: readonly object[] = [], before: readonly unknown[] = [], lookOf?: (look: string) => Show | undefined): Generator<undefined, Opened> {
    const handles = [...known], joined: unknown[] = [];
    for (const part of media) {
      const extra = part.extra ? settle(part.extra, i => handles[Number(i)]) as Results : undefined;
      if (part.pieces || part.list) {
        const old = before[joined.length], made = part.pieces ? yield* join(part, handles, old) : yield* loaded(part.list, old, extra);
        joined.push(made);
        handles.push(withFields(made, extra));
        continue;
      }
      if (part.look !== undefined) {
        handles.push(lookOf?.(part.look) as Show);
        continue;
      }
      if (part.blocks && "texture" in part.handle) {
        const pixels = api.graphics("blocks.ts").expand(part.handle.texture, part.blocks);
        const picture = ArrayBuffer.isView(pixels) ? resource(part.handle, pixels) : pixels;
        encoded.set(buffers.get(picture)!, part.blocks);
        handles.push(withFields(picture, extra));
        continue;
      }
      if (part.failed && "texture" in part.handle) {
        const { handle, failed } = part;
        const late = new Unmade(null);
        late.failed = new Retold(failed.message, failed.by, late);
        late.readFault = part.readFault;
        handles.push(withFields(opened(handle.texture, late), extra));
        continue;
      }
      const { handle, data, size = 0, parcel, readFault } = part, late = part.size === undefined && !readFault ? null : "texture" in handle
        ? new Undrawn(parcel ? () => pictures.receive(handle.texture.format, parcel) : null, size, data as Pixels | undefined) : new Undrawn(null, size, data as Columns | undefined);
      if (late) late.readFault = readFault;
      handles.push(withFields(resource(handle, late ?? data as Pixels | Columns), extra));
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
    else if (!pictures.isPicture(handle) && !models.has(handle)) try { forFace(() => columnsOf(contents(buffers.get(handle)))); } catch {}
  }

  function brief(value: unknown): unknown {
    if (typeof value === "bigint") return String(value);
    if (value === null || typeof value !== "object") return value;
    if (lists.isPacked(value)) return value.rows ? brief(value.open()) : value.open();
    const known = about.get(value);
    if (known || pictures.isPlain(value)) return known ?? value;
    if (lists.isTable(value)) return lists.short(value);
    return Array.isArray(value) ? value.map(brief) : Object.fromEntries(Object.entries(value).map(([name, item]) => [name, brief(item)]));
  }
  const briefly = (values: Results) => lists.view(values, brief);

  function sizeOf(value: unknown, held = false): number {
    if (typeof value === "string") return 24 + value.length * 2;
    if (value === null || typeof value !== "object") return 8;
    const fields = lists.extraOf(value), extra = fields ? sizeOf(fields, held) : 0;
    if (lists.isPacked(value)) return extra + lists.sizeOf(value, sizeOf);
    if (buffers.has(value)) return extra + (held && pictures.isPicture(value) ? 32 : pictures.bytesOf(value));
    if (lists.isTable(value)) return sizeOf(lists.tableOf(value), held);
    if (lists.isTyped(value)) return value.byteLength;
    let bytes = 32 + extra;
    if (Array.isArray(value)) for (const item of value) bytes += sizeOf(item, held);
    else for (const [key, item] of Object.entries(value)) bytes += 16 + key.length * 2 + sizeOf(item, held);
    return bytes;
  }

  function goOn(quietly = false) {
    const { draft, clock } = watch.node ?? {}, busy = !quietly || !draft?.ticking;
    if (!draft || !clock) return false;
    if (busy || !draft.effects?.passing) (draft.effects ??= {}).passing = { busy, until: clock.tick };
    return true;
  }

  const drawn = {
    get last(): unknown { return watch.node?.draft?.effects?.drawn; },
    set last(value) { if (watch.node?.draft) (watch.node.draft.effects ??= {}).drawn = value; },
  };

  const pictures: Pictures = make.pictures({ probe, forFace, lists, buffers, about, sheet, watch, wall: clocks.wall, isLate, isUnmade, Retold, troubleOf, trace, fail, goOn, drawn });

  return {
    forFace, Undrawn, isLate, isUnmade, pairOf, withFields, briefly, copy, printFormat, filmed, formed, resource, forDisplay, fromRecord, fromCard, lateTexture, lateMesh, columnOf, columnsOf, bufferFor, pixelsAs, PIECE,
    written, spelled, spell, posted, unposted, settleAll, settle, pack, opening, unpack, sizeOf, pictures, mold, models,
  };
};
