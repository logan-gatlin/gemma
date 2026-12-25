globalThis.SharedArrayBuffer ??= class extends ArrayBuffer {};
globalThis.setImmediate ??= (run, ...given) => setTimeout(run, 0, ...given);

const surface = {};
for (let owner = globalThis; owner && owner !== Object.prototype; owner = Object.getPrototypeOf(owner)) for (const [name, { get, value }] of Object.entries(Object.getOwnPropertyDescriptors(owner))) {
  if (name === "globalThis" || Object.hasOwn(surface, name)) continue;
  if (get) surface[name] = { configurable: true, enumerable: true, get: get.bind(globalThis), set(value) { Object.defineProperty(this, name, { value, writable: true, configurable: true, enumerable: true }); } };
  else if (typeof value === "function" && /^[a-z]/.test(name)) surface[name] = { configurable: true, writable: true, enumerable: true, value: value.bind(globalThis) };
}
const ground = Object.create(globalThis, surface);
export const realmOf = () => Object.create(ground);

const asleep = new Map(), heard = new Set();
export const Atoms = {
  ...Object.fromEntries(["load", "store", "add", "sub", "exchange", "compareExchange"].map(name => [name, Atomics[name].bind(Atomics)])),
  wait: (cells, cell, old) => cells[cell] === old ? "timed-out" : "not-equal",
  waitAsync: (cells, cell, old) => cells[cell] === old ? { async: true, value: new Promise(wake => asleep.set(cells, [...asleep.get(cells) ?? [], [cell, wake]])) } : { async: false, value: "not-equal" },
  notify(cells, cell) {
    const waits = asleep.get(cells) ?? [], left = waits.filter(([at]) => at !== cell);
    if (left.length) asleep.set(cells, left); else asleep.delete(cells);
    for (const [at, wake] of waits) if (at === cell) wake("ok");
    for (const tell of heard) tell();
    heard.clear();
    return waits.length - left.length;
  },
};
export const stirred = ms => new Promise(done => {
  const limit = setTimeout(() => tell(false), ms), tell = (real = true) => { clearTimeout(limit); heard.delete(tell); done(real); };
  heard.add(tell);
});

const busy = new Set();
let coming = 0;
export async function settled(patience = Infinity) {
  while (coming || busy.size) {
    if (!busy.size) await null;
    else if (patience === Infinity) await Promise.allSettled(busy);
    else {
      let late;
      await Promise.race([Promise.allSettled(busy), new Promise(done => { late = setTimeout(done, patience); })]);
      clearTimeout(late);
      if (busy.size) busy.clear();
    }
  }
}

class Port {
  #left = [];
  #heard;
  closers = [];
  get onmessage() { return this.#heard; }
  set onmessage(heard) {
    this.#heard = heard;
    for (const data of this.#left.splice(0)) this.take(data);
  }
  take(data) {
    if (!this.#heard) return this.#left.push(data);
    coming++;
    queueMicrotask(() => {
      coming--;
      const work = this.closed ? null : this.#heard({ data });
      if (typeof work?.then !== "function") return;
      const done = () => busy.delete(work);
      busy.add(work);
      work.then(done, done);
    });
  }
  postMessage(data) { if (!this.closed) this.peer.take(data); }
  addEventListener(name, tell) { if (name === "close") this.closers.push(tell); else if (name === "message") this.onmessage = tell; }
  unref() {}
  ref() {}
  start() {}
  close() {
    if (this.closed) return;
    this.closed = this.peer.closed = true;
    for (const tell of [...this.closers, ...this.peer.closers]) tell();
  }
}
export function channel() {
  const [one, two] = [new Port(), new Port()];
  one.peer = two;
  two.peer = one;
  return [one, two];
}
export const scopeOf = port => Object.defineProperties(realmOf(), {
  onmessage: { get: () => port.onmessage, set(heard) { port.onmessage = heard; } },
  ...Object.fromEntries(["postMessage", "addEventListener", "close"].map(name => [name, { value: port[name].bind(port) }])),
});
export const placed = size => ({ file: { bytes: new Uint8Array(size) }, at: 0, size });

export const absent = what => { throw Object.assign(new Error(`This page has no ${what}.`), { code: "ENOENT" }); };
const hollow = (what, own = {}) => new Proxy(own, {
  get: (own, key) => key in own ? own[key] : typeof key === "symbol" || key === "then" ? undefined : key === "default" ? hollow(what, own) : () => absent(what),
  has: () => true,
});

const tidy = path => {
  const whole = path.startsWith("/"), parts = [];
  for (const part of path.split("/")) if (part === ".." && parts.length && parts.at(-1) !== "..") parts.pop(); else if (part === ".." ? !whole : part && part !== ".") parts.push(part);
  return (whole ? "/" : "") + parts.join("/") || (whole ? "/" : ".");
};
export const path = {
  sep: "/", delimiter: ":",
  isAbsolute: path => path.startsWith("/"),
  join: (...parts) => tidy(parts.filter(Boolean).join("/")),
  normalize: tidy,
  resolve: (...parts) => tidy(parts.reduce((whole, part) => part.startsWith("/") ? part : whole + "/" + part, "/")),
  dirname: path => path.includes("/") ? path.slice(0, path.lastIndexOf("/")) || "/" : ".",
  basename: (path, end = "") => { const name = path.slice(path.lastIndexOf("/") + 1); return end && name.endsWith(end) ? name.slice(0, -end.length) : name; },
  extname: path => /[^/](\.[^./]*)$/.exec(path)?.[1] ?? "",
  relative: (from, to) => to.startsWith(from + "/") ? to.slice(from.length + 1) : to,
};

const encoder = new TextEncoder(), decoder = new TextDecoder(), latin = new TextDecoder("latin1");
export class Buffer extends Uint8Array {
  static from(value, second, third) {
    if (typeof value === "string") {
      if (second === "base64") return Buffer.from(Uint8Array.from(atob(value), letter => letter.charCodeAt(0)));
      if (second === "latin1") return Buffer.from(Uint8Array.from(value, letter => letter.charCodeAt(0)));
      return Buffer.from(encoder.encode(value));
    }
    if (value instanceof ArrayBuffer || value instanceof SharedArrayBuffer) return new Buffer(value, second, third);
    const made = new Buffer(value.length);
    made.set(value);
    return made;
  }
  static alloc(size) { return new Buffer(size); }
  static allocUnsafe(size) { return new Buffer(size); }
  static isBuffer(value) { return value instanceof Buffer; }
  static isView(value) { return ArrayBuffer.isView(value); }
  static concat(list) {
    const made = new Buffer(list.reduce((size, { length }) => size + length, 0));
    let at = 0;
    for (const part of list) {
      made.set(part, at);
      at += part.length;
    }
    return made;
  }
  static compare(a, b) {
    for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
    return Math.sign(a.length - b.length);
  }
  toString(kind = "utf8", from = 0, to = this.length) {
    const part = this.subarray(from, to);
    if (kind === "base64") return btoa(Array.from(part, byte => String.fromCharCode(byte)).join(""));
    if (kind === "hex") return Array.from(part, byte => byte.toString(16).padStart(2, "0")).join("");
    return (kind === "latin1" ? latin : decoder).decode(part);
  }
  equals(other) { return !Buffer.compare(this, other); }
  latin1Slice(from, to) { return this.toString("latin1", from, to); }
  write(text, at = 0) {
    const bytes = encoder.encode(text);
    this.set(bytes, at);
    return bytes.length;
  }
  readUInt32LE(at = 0) { return new DataView(this.buffer, this.byteOffset).getUint32(at, true); }
  writeUInt32LE(value, at = 0) { new DataView(this.buffer, this.byteOffset).setUint32(at, value, true); }
}

export function hash(bytes) {
  let whole = 0xcbf29ce484222325n;
  for (const byte of typeof bytes === "string" ? encoder.encode(bytes) : new Uint8Array(bytes.buffer ?? bytes, bytes.byteOffset, bytes.byteLength)) whole = BigInt.asUintN(64, (whole ^ BigInt(byte)) * 0x100000001b3n);
  return whole;
}

class CryptoHasher {
  #told = 0n;
  update(bytes) {
    this.#told = BigInt.asUintN(64, this.#told * 31n + hash(bytes));
    return this;
  }
  digest(kind) {
    const text = this.#told.toString(16).padStart(16, "0");
    return kind ? text : encoder.encode(text);
  }
}

const same = (a, b) => a === b || a && b && typeof a === "object" && typeof b === "object" && Object.keys(a).length === Object.keys(b).length && Object.keys(a).every(key => same(a[key], b[key]));
export const Bun = hollow("programs", { hash, CryptoHasher, deepEquals: same, nanoseconds: () => performance.now() * 1e6, sleep: ms => new Promise(done => setTimeout(done, ms)), isMainThread: true });

export function sources({ asset, webgpu, memory = { totalmem: () => 2 ** 32, freemem: () => absent("memory of its own") } }) {
  const file = url => decodeURIComponent(String(url).replace(/^file:\/\//, ""));
  const read = (from, kind) => {
    const bytes = asset(file(from)) ?? absent("files");
    return (kind?.encoding ?? kind) ? Buffer.from(bytes).toString("utf8") : Buffer.from(bytes);
  };
  const fs = hollow("files", {
    constants: {}, existsSync: path => !!asset(file(path)),
    fstatSync: file => ({ ino: file, size: file?.bytes?.length ?? absent("files") }),
    readSync: (file, into) => file?.read ? file.read(into) : absent("files"),
    closeSync() {},
    writeSync(file, from, start = 0, count = from.length - start, at = 0) {
      if (file?.write) {
        file.write(from.subarray(start, start + count));
        return count;
      }
      if (!file?.bytes) absent("files");
      file.bytes.set(from.subarray(start, start + count), at);
      return count;
    },
    promises: hollow("files", { readFile: async (from, kind) => read(from, kind) }),
    readFileSync: read,
    statSync(path, { throwIfNoEntry = true } = {}) {
      const bytes = asset(file(path));
      if (bytes) return { size: bytes.byteLength, mtimeMs: 0, isFile: () => true, isDirectory: () => false };
      return throwIfNoEntry ? absent("files") : undefined;
    },
  });
  const known = {
    fs, "fs/promises": fs.promises, path, os: { homedir: () => "/home", ...memory, tmpdir: () => "/tmp", setPriority() {} },
    url: { fileURLToPath: file, pathToFileURL: path => new URL("file://" + path), URL },
    perf_hooks: { performance, PerformanceMark: globalThis.PerformanceMark }, worker_threads: hollow("threads", { isMainThread: true }),
    crypto: { createHash: () => new CryptoHasher(), randomUUID: () => crypto.randomUUID() }, util: { inspect: value => String(value), promisify: fn => fn },
    zlib: hollow("files"), child_process: hollow("programs"), module: hollow("programs"), async_hooks: { AsyncLocalStorage },
  };
  return name => name === "webgpu" ? webgpu() : known[name.replace(/^node:/, "")] ?? hollow("programs");
}

export class AsyncLocalStorage {
  #held;
  getStore() { return this.#held; }
  run(value, fn, ...given) {
    const before = this.#held;
    this.#held = value;
    try { return fn(...given); } finally { this.#held = before; }
  }
}

export const makeProcess = builtin => Object.assign(hollow("programs", {
  platform: "linux", pid: 1, env: {}, argv: [], execPath: "", cwd: () => "/", uptime: () => performance.now() / 1000,
  on() {}, once() {}, prependListener() {}, exit() {}, getBuiltinModule: builtin,
  hrtime: Object.assign(() => [0, 0], { bigint: () => BigInt(Math.round(performance.now() * 1e6)) }),
}));

const TYPES = [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array, Float32Array, Float64Array, BigInt64Array, BigUint64Array, ...globalThis.Float16Array ? [Float16Array] : []];
export function serialize(value) {
  const bulk = [];
  let size = 0;
  const walk = value => {
    if (value === undefined) return ["u"];
    if (typeof value === "bigint") return ["n", String(value)];
    if (typeof value === "number" && (!Number.isFinite(value) || Object.is(value, -0))) return ["f", Object.is(value, -0) ? "-0" : String(value)];
    if (value === null || typeof value !== "object") return value;
    if (Array.isArray(value)) return ["a", value.map(walk)];
    const type = TYPES.findIndex(type => value.constructor === type);
    if (type >= 0) {
      const at = size, bytes = new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
      bulk.push([at, bytes]);
      size = Math.ceil((size + bytes.length) / 8) * 8;
      return ["t", type, at, value.length];
    }
    return ["o", Object.entries(value).map(([key, item]) => [key, walk(item)])];
  };
  const head = encoder.encode(JSON.stringify(walk(value))), start = Math.ceil((8 + head.length) / 8) * 8, bytes = new Uint8Array(start + size);
  new DataView(bytes.buffer).setUint32(0, head.length, true);
  bytes.set(head, 8);
  for (const [at, part] of bulk) bytes.set(part, start + at);
  return bytes;
}

export function deserialize(bytes) {
  const own = bytes.byteOffset % 8 ? bytes.slice() : bytes, size = new DataView(own.buffer, own.byteOffset).getUint32(0, true), start = own.byteOffset + Math.ceil((8 + size) / 8) * 8;
  const walk = item => {
    if (!Array.isArray(item)) return item;
    const [kind, value, at, length] = item;
    switch (kind) {
      case "u": return undefined;
      case "n": return BigInt(value);
      case "f": return Number(value);
      case "a": return value.map(walk);
      case "o": return Object.fromEntries(value.map(([key, item]) => [key, walk(item)]));
      default: return new TYPES[value](own.buffer.slice(start + at, start + at + length * TYPES[value].BYTES_PER_ELEMENT));
    }
  };
  return walk(JSON.parse(decoder.decode(own.subarray(8, 8 + size))));
}
