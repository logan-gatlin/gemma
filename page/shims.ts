import type { Place } from "../libraries/graphics/shared.ts";

export type Realm = Record<string | symbol, unknown>;
export type Entry = readonly [name: string, folder: boolean];
type Found = ArrayBufferLike | Uint8Array | readonly Entry[];
export type Asset = (path: string, whole?: boolean) => Found | null | undefined;
type Hear = (event: { readonly data: unknown }) => unknown;
type Waiting = readonly [cell: number, wake: (how: string) => void];
interface Handle { readonly bytes?: Uint8Array; read?(into: Uint8Array): number; write?(from: Uint8Array): void }
type Walked = readonly ["u"] | readonly ["n" | "f", string] | readonly ["d", number | null] | readonly ["a" | "s", readonly unknown[]] | readonly ["m", readonly (readonly [unknown, unknown])[]] | readonly ["o", readonly (readonly [key: string, item: unknown])[]] | readonly ["t", type: number, at: number, length: number];
interface Codes { readonly most: number; readonly table: Uint16Array }
interface Sources { readonly asset: Asset; webgpu(): unknown; readonly mode?: "page" | "rehearsal"; readonly memory?: { totalmem(): number; freemem(): number } }
type Encoding = string | { readonly encoding?: string | null } | null;

globalThis.SharedArrayBuffer ??= class extends ArrayBuffer {} as object as SharedArrayBufferConstructor;
globalThis.setImmediate ??= ((run: (...given: unknown[]) => void, ...given: unknown[]) => setTimeout(run, 0, ...given)) as object as typeof setImmediate;

const surface: PropertyDescriptorMap = {};
for (let owner: object | null = globalThis; owner && owner !== Object.prototype; owner = Object.getPrototypeOf(owner)) for (const [name, { get, value }] of Object.entries(Object.getOwnPropertyDescriptors(owner))) {
  if (name === "globalThis" || Object.hasOwn(surface, name)) continue;
  if (get) surface[name] = { configurable: true, enumerable: true, get: get.bind(globalThis), set(value) { Object.defineProperty(this, name, { value, writable: true, configurable: true, enumerable: true }); } };
  else if (typeof value === "function" && /^[a-z]/.test(name)) surface[name] = { configurable: true, writable: true, enumerable: true, value: value.bind(globalThis) };
}
const ground = Object.create(globalThis, surface);
export const realmOf = (): Realm => Object.create(ground);
crypto.randomUUID ??= () => "10000000-1000-4000-8000-100000000000".replace(/[018]/g, digit =>
  (Number(digit) ^ crypto.getRandomValues(new Uint8Array(1))[0] & 15 >> Number(digit) / 4).toString(16)) as ReturnType<Crypto["randomUUID"]>;

export const wall = performance.now.bind(performance);
export type Missed = readonly [cells: Int32Array, cell: number, old: number, since: number];
let missed: Missed | null = null;
const asleep = new Map<Int32Array, readonly Waiting[]>(), heard = new Set<() => void>();
export const Atoms = {
  ...Object.fromEntries((["load", "store", "add", "sub", "exchange", "compareExchange"] as const).map(name => [name, Atomics[name].bind(Atomics)])) as Pick<Atomics, "load" | "store" | "add" | "sub" | "exchange" | "compareExchange">,
  wait(cells: Int32Array, cell: number, old: number) {
    if (cells[cell] !== old) return "not-equal";
    missed = [cells, cell, old, wall()];
    return "timed-out";
  },
  waitAsync: (cells: Int32Array, cell: number, old: number) => cells[cell] === old ? { async: true, value: new Promise<string>(wake => asleep.set(cells, [...asleep.get(cells) ?? [], [cell, wake]])) } : { async: false, value: "not-equal" },
  notify(cells: Int32Array, cell: number) {
    const waits = asleep.get(cells) ?? [], left = waits.filter(([at]) => at !== cell);
    if (left.length) asleep.set(cells, left); else asleep.delete(cells);
    for (const [at, wake] of waits) if (at === cell) wake("ok");
    for (const tell of heard) tell();
    heard.clear();
    return waits.length - left.length;
  },
};
export const stirred = (ms: number) => new Promise<boolean>(done => {
  const limit = setTimeout(() => tell(false), ms), tell = (real = true) => { clearTimeout(limit); heard.delete(tell); done(real); };
  heard.add(tell);
});
export function missing() {
  const own = missed;
  missed = null;
  return own;
}
export async function came([cells, cell, old, since]: Missed, ms: number) {
  const end = wall() + ms, there = () => cells[cell] !== old || wall() - since > 1000;
  while (!there() && wall() < end) await stirred(Math.min(100, end - wall()));
  return there();
}

class Yard {
  readonly busy = new Set<PromiseLike<unknown>>();
  coming = 0;
  async settled(patience = Infinity) {
    const { busy } = this;
    while (this.coming || busy.size) {
      if (!busy.size) await null;
      else if (patience === Infinity) await Promise.allSettled(busy);
      else {
        let late: ReturnType<typeof setTimeout> | undefined;
        await Promise.race([Promise.allSettled(busy), new Promise(done => { late = setTimeout(done, patience); })]);
        clearTimeout(late);
        if (busy.size) busy.clear();
      }
    }
  }
}

const thenable = (work: Partial<PromiseLike<unknown>> | null | undefined): work is PromiseLike<unknown> => typeof work?.then === "function";
class Port {
  #left: unknown[] = [];
  #heard: Hear | null = null;
  closers: (() => void)[] = [];
  peer: Port = this;
  closed = false;
  readonly #yard: Yard;
  constructor(yard: Yard) { this.#yard = yard; }
  get onmessage() { return this.#heard; }
  set onmessage(heard: Hear | null) {
    this.#heard = heard;
    for (const data of this.#left.splice(0)) this.take(data);
  }
  take(data: unknown): void {
    if (!this.#heard) {
      this.#left.push(data);
      return;
    }
    const { busy } = this.#yard;
    this.#yard.coming++;
    queueMicrotask(() => {
      this.#yard.coming--;
      const work = this.closed ? null : this.#heard?.({ data }) as Partial<PromiseLike<unknown>> | null | undefined;
      if (!thenable(work)) return;
      const done = () => busy.delete(work);
      busy.add(work);
      work.then(done, done);
    });
  }
  postMessage(data: unknown) { if (!this.closed) this.peer.take(data); }
  addEventListener(name: string, tell: Hear & (() => void)) { if (name === "close") this.closers.push(tell); else if (name === "message") this.onmessage = tell; }
  unref() {}
  ref() {}
  start() {}
  close() {
    if (this.closed) return;
    this.closed = this.peer.closed = true;
    for (const tell of [...this.closers, ...this.peer.closers]) tell();
  }
}
export function ports() {
  const yard = new Yard();
  return {
    settled: (patience?: number) => yard.settled(patience),
    channel(): [Port, Port] {
      const [one, two] = [new Port(yard), new Port(yard)];
      one.peer = two;
      two.peer = one;
      return [one, two];
    },
  };
}
export type Joined = ReturnType<typeof ports>;
export const { channel } = ports();
export const scopeOf = (port: Port) => Object.defineProperties(realmOf(), {
  onmessage: { get: () => port.onmessage, set(heard: Hear | null) { port.onmessage = heard; } },
  ...Object.fromEntries((["postMessage", "addEventListener", "close"] as const).map(name => [name, { value: port[name].bind(port) }])),
});
const filed = (size: number) => ({ bytes: new Uint8Array(size) }) as unknown as number;
export const placed = (size: number): Place => ({ file: filed(size), at: 0, size });
export const bytesIn = (file: number) => (file as unknown as { readonly bytes: Uint8Array }).bytes;

export const cant = { files: "A web page can't write files", network: "A web page can't open network sockets", programs: "A web page can't start other programs" };
export const absent = (said: string, code?: string): never => { throw Object.assign(new Error(said), { code }); };
const gone = () => absent("There is no such file", "ENOENT");
const hollow = <T extends object>(what: keyof typeof cant, own = {} as T): T => new Proxy(own, {
  get: (own, key) => key in own ? Reflect.get(own, key) : typeof key === "symbol" || key === "then" ? undefined : key === "default" ? hollow(what, own) : () => absent(cant[what]),
  has: () => true,
});

const tidy = (path: string) => {
  const whole = path.startsWith("/"), parts: string[] = [];
  for (const part of path.split("/")) if (part === ".." && parts.length && parts.at(-1) !== "..") parts.pop(); else if (part === ".." ? !whole : part && part !== ".") parts.push(part);
  return (whole ? "/" : "") + parts.join("/") || (whole ? "/" : ".");
};
export const path = {
  sep: "/", delimiter: ":",
  isAbsolute: (path: string) => path.startsWith("/"),
  join: (...parts: string[]) => tidy(parts.filter(Boolean).join("/")),
  normalize: tidy,
  resolve: (...parts: string[]) => tidy(parts.reduce((whole, part) => part.startsWith("/") ? part : whole + "/" + part, "/")),
  dirname: (path: string) => path.includes("/") ? path.slice(0, path.lastIndexOf("/")) || "/" : ".",
  basename: (path: string, end = "") => { const name = path.slice(path.lastIndexOf("/") + 1); return end && name.endsWith(end) ? name.slice(0, -end.length) : name; },
  extname: (path: string) => /[^/](\.[^./]*)$/.exec(path)?.[1] ?? "",
  relative: (from: string, to: string) => to.startsWith(from + "/") ? to.slice(from.length + 1) : to,
};

const encoder = new TextEncoder(), decoder = new TextDecoder(), latin = new TextDecoder("latin1");
const Bytes: { new (size: number): Uint8Array; new (data: ArrayBufferLike, at?: number, size?: number): Uint8Array } = Uint8Array;
export class Buffer extends Bytes {
  static from(value: string | ArrayBufferLike | ArrayLike<number>, second?: string | number, third?: number): Buffer {
    if (typeof value === "string") {
      if (second === "base64") return Buffer.from(Uint8Array.from(atob(value), letter => letter.charCodeAt(0)));
      if (second === "latin1") return Buffer.from(Uint8Array.from(value, letter => letter.charCodeAt(0)));
      return Buffer.from(encoder.encode(value));
    }
    if (value instanceof ArrayBuffer || value instanceof SharedArrayBuffer) return new Buffer(value, second as number | undefined, third);
    const made = new Buffer(value.length);
    made.set(value);
    return made;
  }
  static alloc(size: number) { return new Buffer(size); }
  static allocUnsafe(size: number) { return new Buffer(size); }
  static isBuffer(value: unknown): value is Buffer { return value instanceof Buffer; }
  static isView(value: unknown) { return ArrayBuffer.isView(value); }
  static concat(list: readonly Uint8Array[]) {
    const made = new Buffer(list.reduce((size, { length }) => size + length, 0));
    let at = 0;
    for (const part of list) {
      made.set(part, at);
      at += part.length;
    }
    return made;
  }
  static compare(a: Uint8Array, b: Uint8Array) {
    for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
    return Math.sign(a.length - b.length);
  }
  toString(kind = "utf8", from = 0, to = this.length) {
    const part = this.subarray(from, to);
    if (kind === "base64") return btoa(Array.from(part, byte => String.fromCharCode(byte)).join(""));
    if (kind === "hex") return Array.from(part, byte => byte.toString(16).padStart(2, "0")).join("");
    return (kind === "latin1" ? latin : decoder).decode(part);
  }
  equals(other: Uint8Array) { return !Buffer.compare(this, other); }
  write(text: string, at = 0) {
    const bytes = encoder.encode(text);
    this.set(bytes, at);
    return bytes.length;
  }
}
for (const [name, kind, long] of [["UInt8", "Uint8", 1], ["Int8", "Int8", 1], ["UInt16", "Uint16", 2], ["Int16", "Int16", 2], ["UInt32", "Uint32", 4], ["Int32", "Int32", 4], ["Float", "Float32", 4], ["Double", "Float64", 8], ["BigUInt64", "BigUint64", 8], ["BigInt64", "BigInt64", 8]] as const)
  for (const end of long > 1 ? ["LE", "BE"] : [""]) {
    const ask = (own: Uint8Array, what: string, ...given: unknown[]) => {
      const view = new DataView(own.buffer, own.byteOffset, own.byteLength);
      return Reflect.apply(Reflect.get(view, what + kind), view, given);
    };
    Object.assign(Buffer.prototype, {
      ["read" + name + end](this: Buffer, at = 0) { return ask(this, "get", at, end === "LE"); },
      ["write" + name + end](this: Buffer, value: unknown, at = 0) {
        ask(this, "set", at, value, end === "LE");
        return at + long;
      },
    });
  }

const spans = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const spread = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

function codesOf(lengths: readonly number[]): Codes {
  const most = Math.max(1, ...lengths), table = new Uint16Array(1 << most);
  let code = 0;
  for (let long = 1; long <= most; long++, code <<= 1) lengths.forEach((own, sign) => {
    if (own !== long) return;
    let turned = 0;
    for (let bit = 0; bit < long; bit++) turned |= (code >> bit & 1) << long - 1 - bit;
    for (let at = turned; at < table.length; at += 1 << long) table[at] = sign << 4 | long;
    code++;
  });
  return { most, table };
}

function inflate(bytes: Uint8Array) {
  let out = new Uint8Array(4 * bytes.length + 1024), size = 0, at = 2, held = 0, bits = 0;
  const damaged = () => absent("This is damaged", "Z_DATA_ERROR"), fixed = [codesOf([...Array(144).fill(8), ...Array(112).fill(9), ...Array(24).fill(7), ...Array(8).fill(8)]), codesOf(Array(30).fill(5))];
  const need = (count: number) => {
    for (; bits < count; bits += 8) held |= bytes[at++] << bits;
    if (at > bytes.length + 4) damaged();
  };
  const take = (count: number) => {
    need(count);
    const got = held & (1 << count) - 1;
    held >>>= count;
    bits -= count;
    return got;
  };
  const next = ({ most, table }: Codes) => {
    need(most);
    const found = table[held & table.length - 1], long = found & 15;
    if (!long) damaged();
    held >>>= long;
    bits -= long;
    return found >> 4;
  };
  const grow = (more: number) => {
    if (size + more <= out.length) return;
    const wider = new Uint8Array(2 * out.length + more);
    wider.set(out);
    out = wider;
  };
  const codes = () => {
    const [plain, far, few] = [take(5) + 257, take(5) + 1, take(4) + 4], lengths: number[] = Array(19).fill(0), all: number[] = [];
    for (let i = 0; i < few; i++) lengths[order[i]] = take(3);
    const own = codesOf(lengths);
    while (all.length < plain + far) {
      const sign = next(own);
      if (sign < 16) all.push(sign);
      else all.push(...Array(sign === 16 ? 3 + take(2) : sign === 17 ? 3 + take(3) : 11 + take(7)).fill(sign === 16 ? all.at(-1) ?? 0 : 0));
    }
    return [codesOf(all.slice(0, plain)), codesOf(all.slice(plain))];
  };
  for (let last = 0; !last;) {
    last = take(1);
    const kind = take(2);
    if (kind === 3) damaged();
    if (!kind) {
      at -= bits >> 3;
      held = bits = 0;
      const long = bytes[at] | bytes[at + 1] << 8;
      grow(long);
      out.set(bytes.subarray(at + 4, at += 4 + long), size);
      size += long;
      continue;
    }
    const [letters, ways] = kind === 1 ? fixed : codes();
    for (;;) {
      const sign = next(letters);
      if (sign < 256) {
        grow(1);
        out[size++] = sign;
        continue;
      }
      if (sign === 256) break;
      const long = spans[sign - 257] + take(spread[sign - 257]), way = next(ways), more = Math.max(0, (way >> 1) - 1);
      const back = (way < 4 ? way : 2 + (way & 1) << more) + 1 + take(more);
      if (back > size) damaged();
      grow(long);
      for (let i = 0; i < long; i++, size++) out[size] = out[size - back];
    }
  }
  return Buffer.from(out.buffer, 0, size);
}

export function hash(bytes: string | ArrayBufferLike | ArrayBufferView) {
  let whole = 0xcbf29ce484222325n;
  for (const byte of typeof bytes === "string" ? encoder.encode(bytes) : ArrayBuffer.isView(bytes) ? new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength) : new Uint8Array(bytes)) whole = BigInt.asUintN(64, (whole ^ BigInt(byte)) * 0x100000001b3n);
  return whole;
}

class CryptoHasher {
  #told = 0n;
  update(bytes: Parameters<typeof hash>[0]) {
    this.#told = BigInt.asUintN(64, this.#told * 31n + hash(bytes));
    return this;
  }
  digest(kind?: string) {
    const text = this.#told.toString(16).padStart(16, "0");
    return kind ? text : encoder.encode(text);
  }
}

const cache = "/.cache";
export const stored = (name: string) => `${cache.slice(1)}/gemma/kept/${new CryptoHasher().update(name).digest("hex")}`;

const same = (a: unknown, b: unknown): boolean => a === b || !!a && !!b && typeof a === "object" && typeof b === "object" && Object.keys(a).length === Object.keys(b).length && Object.keys(a).every(key => same(Reflect.get(a, key), Reflect.get(b, key)));
const sockets = Object.fromEntries(["connect", "listen", "serve", "udpSocket"].map(name => [name, () => absent(cant.network)]));
export const Bun = hollow("programs", { ...sockets, hash, CryptoHasher, deepEquals: same, nanoseconds: () => performance.now() * 1e6, sleep: (ms: number) => new Promise(done => setTimeout(done, ms)), isMainThread: true });

export function sources({ asset, webgpu, mode, memory = { totalmem: () => 2 ** 32, freemem: () => absent("A web page can't measure the memory") } }: Sources) {
  const file = (url: string | URL) => /^file:\/\//i.test(String(url)) ? decodeURIComponent(new URL(url).pathname) : String(url);
  const read = (from: string | URL, kind?: Encoding) => {
    const path = file(from), bytes = asset(path);
    if (!bytes) {
      if (mode === "page") absent(`The file “${path.replace(/^\/at\/\d+\//, "")}” was not included in this export.`, "ENOTEXPORTED");
      return gone();
    }
    if (Array.isArray(bytes)) absent("This is a folder", "EISDIR");
    const read = Buffer.from(bytes as ArrayBufferLike | Uint8Array);
    return (typeof kind === "string" ? kind : kind?.encoding) ? read.toString("utf8") : read;
  };
  const about = (found: Found) => ({ size: "byteLength" in found ? found.byteLength : 0, mtimeMs: 0, isFile: () => !Array.isArray(found), isDirectory: () => Array.isArray(found), isSymbolicLink: () => false });
  const list = (path: string | URL) => {
    const found = asset(file(path), true) ?? gone();
    return Array.isArray(found) ? found.map(([name, folder]: Entry) => ({ name, ...about(folder ? [] : new ArrayBuffer(0)) })) : absent("This is not a folder", "ENOTDIR");
  };
  const statSync = (path: string | URL, { throwIfNoEntry = true }: { readonly throwIfNoEntry?: boolean } = {}) => {
    const found = asset(file(path));
    return found ? about(found) : throwIfNoEntry ? gone() : undefined;
  };
  const fs = hollow("files", {
    constants: {}, existsSync: (path: string | URL) => !!asset(file(path)),
    fstatSync: (file?: Handle) => ({ ino: file, size: file?.bytes?.length ?? gone() }),
    readSync: (file: Handle | undefined, into: Uint8Array) => file?.read ? file.read(into) : gone(),
    closeSync() {},
    writeSync(file: Handle | undefined, from: Uint8Array, start = 0, count = from.length - start, at = 0) {
      if (file?.write) {
        file.write(from.subarray(start, start + count));
        return count;
      }
      if (!file?.bytes) return absent(cant.files);
      file.bytes.set(from.subarray(start, start + count), at);
      return count;
    },
    promises: hollow("files", { readFile: async (from: string | URL, kind?: Encoding) => read(from, kind), stat: async (path: string | URL) => about(asset(file(path)) ?? gone()), readdir: async (path: string | URL) => list(path) }),
    readFileSync: read, readdirSync: list,
    statSync, lstatSync: statSync,
  });
  const known: Readonly<Record<string, unknown>> = {
    fs, "fs/promises": fs.promises, path, os: { availableParallelism: () => 2, homedir: () => "/home", ...memory, tmpdir: () => "/tmp", setPriority() {} },
    url: { fileURLToPath: file, pathToFileURL: (path: string) => new URL("file://" + path), URL },
    perf_hooks: { performance, PerformanceMark: globalThis.PerformanceMark }, worker_threads: hollow("programs", { isMainThread: true }),
    crypto: { createHash: () => new CryptoHasher(), randomUUID: () => crypto.randomUUID() }, util: { inspect: (value: unknown) => String(value), promisify: (fn: unknown) => fn },
    zlib: { inflateSync: inflate }, ...Object.fromEntries(["dgram", "dns", "http", "http2", "https", "net", "tls"].map(name => [name, hollow("network")])), child_process: hollow("programs"), module: hollow("programs"), async_hooks: { AsyncLocalStorage },
  };
  return (name: string) => /^(node:)?webgpu$/.test(name) ? webgpu() : known[name.replace(/^node:/, "")] ?? hollow("programs");
}

export class AsyncLocalStorage<T = unknown> {
  #held: T | undefined;
  getStore() { return this.#held; }
  enterWith(value: T) { this.#held = value; }
  #pending?: Promise<void>;
  run<R>(value: T, fn: (...given: unknown[]) => R, ...given: unknown[]): R {
    const start = () => {
      const before = this.#held;
      this.#held = value;
      let waiting = false;
      try {
        const answer = fn(...given);
        if (!answer || typeof Reflect.get(Object(answer), "then") !== "function") return answer;
        waiting = true;
        return Promise.resolve(answer).finally(() => { this.#held = before; }) as R;
      } finally {
        if (!waiting) this.#held = before;
      }
    };
    const result = this.#pending ? this.#pending.then(start) : start();
    if (result instanceof Promise) {
      const clear = () => { if (this.#pending === next) this.#pending = undefined; };
      const next = this.#pending = result.then(clear, clear);
    }
    return result as R;
  }
}

export const makeProcess = (builtin: (name: string) => unknown) => Object.assign(hollow("programs", {
  platform: "linux", pid: 1, env: { XDG_CACHE_HOME: cache }, argv: [], execPath: "", cwd: () => "/", uptime: () => performance.now() / 1000,
  on() {}, once() {}, prependListener() {}, exit() {}, getBuiltinModule: builtin,
  hrtime: Object.assign(() => [0, 0], { bigint: () => BigInt(Math.round(performance.now() * 1e6)) }),
}));

const TYPES: readonly { new (data: ArrayBufferLike): ArrayBufferView; readonly BYTES_PER_ELEMENT: number }[] = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array, BigInt64Array, BigUint64Array, ...globalThis.Float16Array ? [Float16Array] : []];
export function serialize(value: unknown) {
  const bulk: (readonly [at: number, bytes: Uint8Array])[] = [];
  let size = 0;
  const walk = (value: unknown): unknown => {
    if (value === undefined) return ["u"];
    if (typeof value === "bigint") return ["n", String(value)];
    if (typeof value === "number" && (!Number.isFinite(value) || Object.is(value, -0))) return ["f", Object.is(value, -0) ? "-0" : String(value)];
    if (value === null || typeof value !== "object") return value;
    if (Array.isArray(value)) return ["a", value.map(walk)];
    if (value instanceof Date) return ["d", value.getTime()];
    if (value instanceof Map) return ["m", Array.from(value, ([key, item]) => [walk(key), walk(item)])];
    if (value instanceof Set) return ["s", Array.from(value, walk)];
    const type = TYPES.indexOf(value instanceof Uint8Array ? Uint8Array : value.constructor as typeof Uint8Array);
    if (type >= 0 && ArrayBuffer.isView(value)) {
      const at = size, bytes = new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
      bulk.push([at, bytes]);
      size = Math.ceil((size + bytes.length) / 8) * 8;
      return ["t", type, at, (value as Uint8Array).length];
    }
    return ["o", Object.entries(value).map(([key, item]) => [key, walk(item)])];
  };
  const head = encoder.encode(JSON.stringify(walk(value))), start = Math.ceil((8 + head.length) / 8) * 8, bytes = new Uint8Array(start + size);
  new DataView(bytes.buffer).setUint32(0, head.length, true);
  bytes.set(head, 8);
  for (const [at, part] of bulk) bytes.set(part, start + at);
  return bytes;
}

export function deserialize(bytes: Uint8Array) {
  const own = bytes.byteOffset % 8 ? bytes.slice() : bytes, size = new DataView(own.buffer, own.byteOffset).getUint32(0, true), start = own.byteOffset + Math.ceil((8 + size) / 8) * 8;
  const walk = (item: unknown): unknown => {
    if (!Array.isArray(item)) return item;
    const [kind, value, at, length] = item as readonly unknown[] as Walked;
    switch (kind) {
      case "u": return undefined;
      case "n": return BigInt(value);
      case "f": return Number(value);
      case "a": return value.map(walk);
      case "d": return new Date(value ?? NaN);
      case "m": return new Map(value.map(([key, item]) => [walk(key), walk(item)]));
      case "s": return new Set(value.map(walk));
      case "o": return Object.fromEntries(value.map(([key, item]) => [key, walk(item)]));
      default: return new TYPES[value](own.buffer.slice(start + at, start + at + length * TYPES[value].BYTES_PER_ELEMENT));
    }
  };
  return walk(JSON.parse(decoder.decode(own.subarray(8, 8 + size))));
}
