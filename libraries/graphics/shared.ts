import { fstatSync, writeSync } from "node:fs";

interface Mapped { readonly ino: number; readonly room: number; readonly start: number; readonly filled: Map<number, number>; round: number }
export interface Place { readonly file: number; readonly at: number; readonly size: number }
const SEALS = 1034, KEEPS_ITS_SIZE = 2, WRITE = 2, SHARED = 1;
const maps = new Map<number, Mapped>();
let system: ReturnType<typeof load> | undefined;

function load() {
  try {
    const { dlopen, ptr } = process.getBuiltinModule("bun:ffi") as typeof import("bun:ffi");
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

function close(file: number, { start, room }: Mapped) {
  maps.delete(file);
  if (start) system?.munmap(start, room);
}

function open(file: number) {
  const { ino, size: room } = fstatSync(file), known = maps.get(file);
  if (known?.ino === ino) return known;
  if (known) close(file, known);
  system ??= process.platform === "linux" ? load() : null;
  const seals = system?.fcntl(file, SEALS, 0) ?? -1;
  const start = seals > 0 && seals & KEEPS_ITS_SIZE ? Number(system?.mmap(null, room, WRITE, SHARED, file, 0)) : 0;
  const map: Mapped = { ino, room, start: Number.isSafeInteger(start) ? start : 0, filled: new Map(), round: 0 };
  maps.set(file, map);
  return map;
}

export function put({ file, at, size }: Place, bytes: Uint8Array, round: number) {
  const map = open(file), { start, room, filled } = map;
  map.round = round;
  if (system && start && (filled.get(at) ?? 0) >= size && at + size <= room) {
    system.memcpy(start + at, system.ptr(bytes), size);
    return;
  }
  for (let done = 0; done < size;) done += writeSync(file, bytes, done, size - done, at + done);
  if (start) filled.set(at, size);
}

export function release(before: number) {
  for (const [file, map] of maps) if (map.round < before) close(file, map);
}
