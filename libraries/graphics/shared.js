import { fstatSync, writeSync } from "node:fs";

const SEALS = 1034, KEEPS_ITS_SIZE = 2, WRITE = 2, SHARED = 1;
const maps = new Map();
let system;

function load() {
  try {
    const { dlopen, ptr } = process.getBuiltinModule("bun:ffi");
    const { symbols } = dlopen("libc.so.6", {
      fcntl: { args: ["i32", "i32", "i32"], returns: "i32" },
      mmap: { args: ["ptr", "usize", "i32", "i32", "i32", "i64"], returns: "ptr" },
      munmap: { args: ["ptr", "usize"], returns: "i32" },
      memcpy: { args: ["ptr", "ptr", "usize"], returns: "ptr" },
    });
    return { ...symbols, ptr };
  } catch {
    return null;
  }
}

function close(file) {
  const { start, room } = maps.get(file);
  maps.delete(file);
  if (start) system.munmap(start, room);
}

function open(file) {
  const { ino, size: room } = fstatSync(file), known = maps.get(file);
  if (known?.ino === ino) return known;
  if (known) close(file);
  system ??= process.platform === "linux" ? load() : null;
  const seals = system?.fcntl(file, SEALS, 0) ?? -1;
  const start = seals > 0 && seals & KEEPS_ITS_SIZE ? system.mmap(null, room, WRITE, SHARED, file, 0) : 0;
  const map = { ino, room, start: Number.isSafeInteger(start) ? start : 0, filled: new Map(), round: 0 };
  maps.set(file, map);
  return map;
}

export function put({ file, at, size }, bytes, round) {
  const map = open(file), { start, room, filled } = map;
  map.round = round;
  if (start && filled.get(at) >= size && at + size <= room) {
    system.memcpy(start + at, system.ptr(bytes), size);
    return;
  }
  for (let done = 0; done < size;) done += writeSync(file, bytes, done, size - done, at + done);
  if (start) filled.set(at, size);
}

export function release(before) {
  for (const [file, { round }] of maps) if (round < before) close(file);
}
