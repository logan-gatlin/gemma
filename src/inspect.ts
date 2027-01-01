import * as types from "node:util/types";
import { isSound } from "./streams.ts";
import { unescapeName } from "../libraries/core/internal.ts";
import type { Format, Mesh, Picture } from "../libraries/core/index.ts";
import type { Media, Packed, Pixels, Radio, Seen, Shared, Step, Steps, Values } from "./types.ts";

type Port = readonly [id: string, key: string, name: string, input: boolean];
export interface Question {
  readonly id: string; readonly ports: readonly Port[]; readonly focus: boolean; readonly omitted: number; readonly most?: number;
}
interface Source {
  wall(): number; readonly graph: Shared["graph"]; readonly lists: Shared["lists"]; readonly values: Values; readonly media: Media; readonly steps: Steps; readonly radio: Radio;
  seen(step: Step | undefined, sample: Seen | undefined): Seen | undefined;
  faultOf(id: string): string | null | undefined;
}
type Chunk = { json: string; blocks: [Uint8Array] };
type Answer = string | Chunk;
type Work<T> = Generator<void | boolean | Chunk, T>;
const cut = (text: string, limit: number) => text.length > limit ? text.slice(0, limit).toWellFormed() + "…" : text;
const more = (count: number) => count > 0 ? " … (" + count + " more)" : "";

class Stats {
  low: number | bigint = Infinity;
  high: number | bigint = -Infinity;
  bad = [0, 0, 0, 0];
  first = -1;
  partial = false;
  add(value: unknown, i: number) {
    if (typeof value === "bigint" || typeof value === "number" && Number.isFinite(value)) {
      if (value < this.low) this.low = value;
      if (value > this.high) this.high = value;
    } else if (value == null || typeof value === "number") {
      this.bad[value === undefined ? 3 : value === null ? 2 : Number.isNaN(value) ? 0 : 1]++;
      if (this.first < 0) this.first = i;
    }
  }
  flat = true;
  empty = true;
  pixels(data: Pixels, channels: number, start: number, end: number) {
    if (data instanceof Uint8Array && channels === 4) {
      for (let i = start; i < end; i += 4) {
        const r = data[i], g = data[i + 1], b = data[i + 2], a = data[i + 3];
        if (this.flat && (r !== data[0] || g !== data[1] || b !== data[2] || a !== data[3])) this.flat = false;
        if (a) this.empty = false;
        this.low = Math.min(this.low as number, r, g, b, a);
        this.high = Math.max(this.high as number, r, g, b, a);
        if (!this.flat && !this.empty && this.low === 0 && this.high === 255) return true;
      }
      return false;
    }
    for (let i = start; i < end; i += channels) {
      for (let k = 0; k < channels; k++) {
        const value = data[i + k];
        this.add(value, i + k);
        if (this.flat && value !== data[k]) this.flat = false;
      }
      if (this.empty && data[i + 3] !== 0) this.empty = false;
    }
    return false;
  }
  text() {
    const names = ["NaN", "infinite", "null", "undefined"];
    const counts = this.bad.flatMap((n, i) => n ? [n + " " + names[i]] : []);
    if (this.partial) counts.push("nested data partly omitted");
    if (this.first >= 0) counts.push("first at index " + this.first);
    if (this.low !== Infinity) counts.unshift("min " + this.low, "max " + this.high);
    return counts.length ? ", " + counts.join(", ") : "";
  }
}

export default ({ wall, graph, lists, values, media, steps, radio, seen, faultOf }: Source) => {
  const { pictures } = media;
  const { wireValue, buffers, about } = values;

  const typed = Object.getPrototypeOf(Uint8Array.prototype);
  const getter = (proto: object, key: PropertyKey) => Object.getOwnPropertyDescriptor(proto, key)!.get!;
  const lengthOf = getter(typed, "length"), typeOf = getter(typed, Symbol.toStringTag);
  const mapSize = getter(Map.prototype, "size"), setSize = getter(Set.prototype, "size");
  const items = (length: number) => length.toLocaleString("en") + (length === 1 ? " item" : " items");
  const own = (value: object, name: PropertyKey) => Object.getOwnPropertyDescriptor(value, name)?.value;

  function brief(x: unknown, depth = 0): string {
    if (x === undefined || typeof x === "number") return String(x);
    if (typeof x === "function") return "function";
    if (!x || typeof x !== "object") return wireValue(x);
    if (types.isProxy(x)) return "proxy";
    if (buffers.has(x)) return wireValue(x);
    if (types.isDate(x)) return Number.isNaN(Date.prototype.getTime.call(x)) ? "Invalid date" : Date.prototype.toISOString.call(x);
    if (types.isMap(x)) return "Map · " + items(mapSize.call(x));
    if (types.isSet(x)) return "Set · " + items(setSize.call(x));
    if (types.isTypedArray(x)) return typeOf.call(x) + " · " + items(lengthOf.call(x));
    if (lists.isTable(x) || lists.isPacked(x)) return x.length + " items";
    if (depth >= 2) return Array.isArray(x) ? x.length + " items" : "{…}";
    if (Array.isArray(x)) return "[" + Array.from({ length: Math.min(6, x.length) }, (_, i) => brief(Object.getOwnPropertyDescriptor(x, i)?.value, depth + 1)).join(", ") + more(x.length - 6) + "]";
    const keys = Object.keys(x);
    return "{" + keys.slice(0, 6).map(key => {
      const item = Object.getOwnPropertyDescriptor(x, key);
      return cut(key, 48) + ": " + (item?.get ? "getter" : brief(item?.value, depth + 1));
    }).join(", ") + more(keys.length - 6) + "}";
  }

  function fields(step: Step) {
    const node = step.def.local?.node;
    if (!node || types.isProxy(node)) return "";
    const keys = Object.keys(node).filter(key => !Object.hasOwn(step.entry.interface.slots ?? {}, key));
    const fields = keys.slice(0, 12).map(key => {
      const item = Object.getOwnPropertyDescriptor(node, key)!;
      const text = item.get && !steps.fieldReaders.has(item.get) ? "getter" : brief(item.get ? item.get() : item.value);
      return cut(key, 48) + " = " + cut(text, 160);
    });
    return fields.length ? "State: " + fields.join(", ") + more(keys.length - fields.length) : "";
  }

  function* scan(stats: Stats, value: ArrayLike<unknown>, row?: number): Work<void> {
    const length = lengthOf.call(value);
    for (let i = 0; i < length;) {
      const end = Math.min(i + 1024, length);
      for (; i < end; i++) stats.add(value[i], row ?? i);
      yield;
    }
  }

  function* record(stats: Stats, value: object, index: number, depth = 0): Work<void> {
    if (types.isProxy(value) || depth > 3) {
      stats.partial = true;
      return;
    }
    if (buffers.has(value)) return;
    if (types.isTypedArray(value)) return yield* scan(stats, value, index);
    const keys = Array.isArray(value) ? null : Object.keys(value);
    const length = keys ? keys.length : (value as unknown[]).length;
    for (let i = 0; i < length; i++) {
      const field = Object.getOwnPropertyDescriptor(value, keys ? keys[i] : i);
      if (field && !("value" in field)) stats.partial = true;
      else if (field?.value && typeof field.value === "object") yield* record(stats, field.value, index, depth + 1);
      else stats.add(field?.value, index);
      if ((i & 127) === 127) yield;
    }
  }

  function* list(value: ArrayLike<unknown> | Packed, name: string, count: number): Work<string> {
    const packed = lists.isPacked(value), typed = types.isTypedArray(value);
    if (packed && value.far) return name + ", columns on the graphics card not read";
    const stats = new Stats(), length: number = typed ? lengthOf.call(value) : value.length;
    const first: string[] = [];
    if (typed) {
      for (let i = 0; i < Math.min(count, length); i++) first.push(brief(value[i]));
      yield* scan(stats, value);
    } else if (packed && !value.holed && !value.layout.loose && !value.layout.rows && value.layout.widths.every(width => width >= -2)) {
      for (let i = 0; i < Math.min(count, length); i++) {
        first.push(cut(brief(value.layout.read(value.columns, i)), 120));
        yield;
      }
      for (const column of value.columns) {
        if (!Array.isArray(column)) yield* scan(stats, column);
      }
    } else for (let i = 0; i < length; i++) {
      const field = packed ? undefined : Object.getOwnPropertyDescriptor(value, i);
      if (field && !("value" in field)) {
        stats.partial = true;
        if (i < count) first.push("getter");
        if ((i & 255) === 255) yield;
        continue;
      }
      const item = packed ? value.absent?.[i] ? undefined : value.layout.read(value.columns, i) : field?.value;
      if (i < count) first.push(cut(brief(item), 120));
      if (item && typeof item === "object") {
        yield* record(stats, item, i);
        yield;
      } else {
        stats.add(item, i);
        if ((i & 255) === 255) yield;
      }
    }
    const preview = first.length ? ", [" + first.join(", ") + more(length - count) + "]" : "";
    return name + stats.text() + preview;
  }

  function* view(handle: Picture, most?: number) {
    const ready = pictures.known(handle);
    if (!ready) return;
    const shape = pictures.shapeOf(ready), buffer = buffers.get(ready);
    const [width, height] = most ? pictures.fit(shape, [most, most]) : [shape.width, shape.height];
    const data = media.isLate(buffer) ? buffer.samples : buffer;
    if (data) {
      if (!most) return { ...shape, data };
      return yield* pictures.shrinking(shape, data, width, height);
    }
    if (!media.isLate(buffer) || !buffer.remote) return;
    const format = most ? "rgba8" : shape.format;
    let take;
    while ((take = buffer.remote.peek(width, height, format, !!most)) === undefined) yield true;
    if (!take) return;
    let bytes;
    while ((bytes = take()) === undefined) yield true;
    if (bytes) return { width, height, format, data: pictures.samplesOf(format, bytes) };
  }

  function* image(handle: Picture): Work<string> {
    const title = "Picture " + wireValue(handle), shot = yield* view(handle);
    if (!shot) return title + ", not drawn yet, original pixels unavailable";
    const pixels = shot.data as Pixels, channels = pictures.formatOf(shot.format as Format).channels;
    const stats = new Stats();
    let start = 0;
    if (pixels instanceof Uint8Array && channels === 4 && pixels.byteOffset % 4 === 0) {
      const words = new Uint32Array(pixels.buffer, pixels.byteOffset, pixels.length / 4);
      const first = words[0];
      stats.pixels(pixels, channels, 0, 4);
      let at = 1;
      while (at < words.length) {
        const end = Math.min(at + 4096, words.length);
        while (at < end && words[at] === first) at++;
        if (at < end) break;
        yield;
      }
      start = at * 4;
    }
    for (let i = start; i < pixels.length; i += 4096) {
      if (stats.pixels(pixels, channels, i, Math.min(pixels.length, i + 4096))) break;
      yield;
    }
    const parts = Array.from(pixels.subarray(0, channels * (stats.flat ? 1 : 3)));
    const color = parts.slice(0, Math.min(channels, 3)).every(n => n === 0) ? "black " : "";
    const sample = stats.flat ? "flat " + color : "starts ";
    return title + " " + shot.format + (channels === 4 && stats.empty ? ", empty (transparent)" : "") + ", " + sample + "[" + parts.join(", ") + "]" + stats.text();
  }

  function* describe(value: unknown, focus: boolean): Work<string> {
    const count = focus ? 6 : 3;
    if (types.isProxy(value)) return "proxy";
    if (pictures.isPicture(value)) return yield* image(value);
    if (buffers.has(value)) {
      const info = about.get(value as Mesh), held = buffers.get(value as Mesh);
      const columns = media.isLate(held) ? held.samples : held;
      const names = Object.keys(info.mesh), sample: string[] = [];
      for (const name of names.slice(0, count)) {
        const column = columns?.[name];
        sample.push(column && !lists.isFar(column) ? yield* list(column, name, count) : name + " (not read)");
      }
      return "Mesh, " + info.vertices + " vertices, " + wireValue(value) + ", " + sample.join(" · ") + more(names.length - count);
    }
    if (types.isTypedArray(value)) return yield* list(value, brief(value), count);
    if (lists.isTable(value)) return yield* describe(lists.tableOf(value), focus);
    if (Array.isArray(value) || lists.isPacked(value)) return yield* list(value, "List, " + value.length + " items", count);
    if (value && typeof value === "object") {
      const sound = { samples: own(value, "samples"), rate: own(value, "rate") };
      if (types.isFloat32Array(sound.samples) && !Object.hasOwn(sound.samples, "length") && isSound(sound)) {
        return yield* list(sound.samples, "Sound, " + sound.rate + " Hz, " + sound.samples.length / 2 + " stereo frames", count);
      }
    }
    return brief(value);
  }

  function* read({ id, ports, focus, omitted, most }: Question): Work<Answer> {
    const { state, plan } = graph.live, samples = state.observed ?? state.previews ?? state.samples;
    if (ports.some(([node]) => !plan.has(node))) return "The node is no longer in the graph.";
    const sampleOf = (id: string) => seen(plan.get(id), samples.get(id));
    const sample = sampleOf(id), step = plan.get(id), tick = state.clock.tick;
    const entries = ports.map(([node, key, name, input]) => {
      const current = id === node ? sample : sampleOf(node);
      const value = (input ? current?.inputs : current?.value)?.[key];
      return { name: (input ? "Input " : "Output ") + name, value };
    });
    if (most) {
      if (entries.length !== 1) return "Choose one output socket from the group.";
      const value = entries[0].value;
      const handle = pictures.isPicture(value) ? value : media.models.get(value as Mesh);
      if (!handle) return value === undefined ? "That output is empty." : "This output has no picture. For geometry or a scene, connect it to Render.Object and inspect Render.Image.";
      const shot = yield* view(handle, most);
      if (!shot) return "Picture not drawn yet. Inspect again after the graph draws it.";
      const { width, height } = pictures.shapeOf(handle);
      const rgba = shot.data as Uint8Array;
      const json = JSON.stringify([width, height, shot.width, shot.height]), size = 256 * 1024;
      let start = 0;
      for (; start + size < rgba.length; start += size) yield { json, blocks: [rgba.subarray(start, start + size)] };
      return { json, blocks: [rgba.subarray(start)] };
    }
    const lines: string[] = [];
    if (step) {
      const { lastError, console } = step.media;
      const elapsed = step.host ? sample?.slot?.elapsed : step.media.elapsed;
      const missing = [...step.runner.hands.required].filter(key => sample?.inputs && sample.inputs[key] === undefined);
      const empty = missing.map(key => ports.find(([node, port, , input]) => input && node === id && port === key)?.[2] ?? key);
      const status = sample?.busy ? "working" : !sample ? "no sample" :
        step.host && sample.slot && sample.slot.tick !== tick ? "slot not called, last called on tick " + sample.slot.tick :
        empty.length ? "skipped, empty input: " + empty.join(", ") : step.host && !sample.slot ? "slot not called" :
        sample.tick !== undefined && sample.tick < tick ? "reused tick " + sample.tick : "";
      const cost = elapsed === undefined ? "" : "last " + (step.host ? "slot sample " : "") + Number(elapsed.toPrecision(3)) + " ms";
      lines.push(["Tick " + tick, status, cost].filter(Boolean).join(", "));
      const error = sample?.error ?? step.def.error ?? faultOf(id);
      if (error || lastError) lines.push((error ? "Error: " : "Last error: ") + cut(error || lastError!, 800) + (sample?.place ? " at " + sample.place.join(":") : ""));
      if (!focus) {
        const state = fields(step);
        if (state) lines.push(state);
        if (console) lines.push("Console" + (console.omitted ? " (" + console.omitted + " earlier omitted)" : "") + ": " + console.lines.join("\n"));
        for (const key of Object.keys(step.entry.interface.channels ?? {})) {
          const address = step.args[key];
          if (typeof address === "string" && address.startsWith("channel:")) {
            const name = unescapeName(address).slice(8);
            entries.push({ name: "Channel " + name, value: radio.sample(name) });
          }
        }
      }
    }
    const descriptions = new Map<unknown, string>();
    for (const { name, value } of entries) {
      try {
        yield;
        const text = descriptions.get(value) ?? cut(yield* describe(value, focus), focus ? 1800 : 360);
        descriptions.set(value, text);
        lines.push(name + " = " + text);
      } catch (error) {
        lines.push(name + ": " + cut(values.trace(error), 240));
      }
    }
    if (omitted) lines.push(omitted + " sockets omitted. Ask for one with Card.Socket.");
    return cut(lines.join("\n"), 6000);
  }

  const pending = new Map<number, { work: Work<Answer>; until: number }>();
  function poll(key: number, question: Question | null) {
    const start = wall();
    const job = question ? { work: read(question), until: start + 6000 } : pending.get(key);
    pending.delete(key);
    if (!job || start >= job.until) throw "The graph changed or the inspection expired.";
    let chunk: Chunk | undefined;
    do {
      const result = job.work.next();
      if (result.done) return typeof result.value === "string" ? JSON.stringify(result.value) : result.value;
      if (result.value) {
        if (result.value !== true) chunk = result.value;
        break;
      }
    } while (wall() - start < 0.65);
    if (question) setTimeout(() => pending.delete(key), 6000).unref();
    pending.set(key, job);
    return chunk ?? "null";
  }
  return { poll, clear: () => pending.clear() };
};
