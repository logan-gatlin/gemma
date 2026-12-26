export default () => {
  "use strict";
  const { closeSync, existsSync, ftruncateSync, openSync, readSync, symlinkSync, unlinkSync, writeSync } = process.getBuiltinModule("node:fs");
  const { tmpdir } = process.getBuiltinModule("node:os"), { join } = process.getBuiltinModule("node:path");
  const MEMORY = "/dev/shm", SLACK = 16 * 1024 * 1024;
  const SEALABLE = 3, SEAL = 1033, FOR_GOOD = 7;

  const made = new Set();
  process.on("exit", () => made.forEach(path => { try { unlinkSync(path); } catch {} }));

  const name = () => join(existsSync(MEMORY) ? MEMORY : tmpdir(), "gemma-" + crypto.randomUUID());

  function make() {
    const path = name(), file = openSync(path, "wx+", 0o600);
    made.add(path);
    return { path, file };
  }

  function sealed(size) {
    const { dlopen, ptr } = process.getBuiltinModule("bun:ffi"), i32 = "i32";
    const system = dlopen("libc.so.6", { memfd_create: { args: ["ptr", i32], returns: i32 }, fcntl: { args: [i32, i32, i32], returns: i32 } });
    const file = system.symbols.memfd_create(ptr(Buffer.from("gemma\0")), SEALABLE);
    if (file < 0) throw Error("no memory without a name");
    ftruncateSync(file, size);
    system.symbols.fcntl(file, SEAL, FOR_GOOD);
    system.close();
    const path = name();
    symlinkSync(`/proc/${process.pid}/fd/${file}`, path);
    made.add(path);
    return { path, file };
  }

  function page(size) {
    if (process.platform === "linux") try { return sealed(size); } catch {}
    const page = make();
    ftruncateSync(page.file, size);
    return page;
  }

  function drop({ path, file }) {
    closeSync(file);
    try { unlinkSync(path); } catch {}
    made.delete(path);
  }

  function open(path) {
    const file = openSync(path, "r");
    unlinkSync(path);
    return file;
  }

  function read({ file, at, size }) {
    const data = new Uint8Array(size);
    for (let done = 0; done < size;) {
      const count = readSync(file, data, done, size - done, at + done);
      if (!count) return null;
      done += count;
    }
    return data;
  }

  function write({ file, at, size }, { buffer, byteOffset }) {
    const data = new Uint8Array(buffer, byteOffset, size);
    for (let done = 0; done < size;) done += writeSync(file, data, done, size - done, at + done);
  }

  function makeSheet(announce) {
    const holes = [];
    let file, end = 0, most = 0;

    function take(size) {
      if (file === undefined) {
        const made = make();
        ({ file } = made);
        announce(made.path);
      }
      const i = holes.findIndex(({ from, to }) => to - from >= size), hole = holes[i], at = hole?.from ?? end;
      if (!hole) end += size;
      else if ((hole.from += size) === hole.to) holes.splice(i, 1);
      most = Math.max(most, end);
      return { file, at, size };
    }

    function give({ at, size }) {
      if (!size) return;
      let i = holes.findIndex(({ from }) => from > at);
      if (i < 0) i = holes.length;
      holes.splice(i, 0, { from: at, to: at + size });
      for (const k of [i + 1, i]) if (holes[k] && holes[k - 1]?.to === holes[k].from) holes[k - 1].to = holes.splice(k, 1)[0].to;
      if (holes.at(-1).to === end) end = holes.pop().from;
      if (most > end + SLACK) ftruncateSync(file, most = end);
    }

    function put(data) {
      const place = take(data.byteLength);
      write(place, data);
      return place;
    }

    return { take, give, put };
  }

  return { page, lend: make, drop, open, read, write, makeSheet };
};
