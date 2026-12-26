import { chmodSync, linkSync, mkdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const text = bytes => Buffer.from(bytes).toString().split("\0")[0];

export function deb(bytes) {
  for (let at = 8; at < bytes.length;) {
    const head = text(bytes.subarray(at, at + 60)), size = Number(head.slice(48, 58)), from = at + 60;
    if (head.startsWith("data.tar.")) return { packing: head.slice(9, 16).trim(), packed: bytes.subarray(from, from + size) };
    at = from + size + size % 2;
  }
  throw new Error("A package without files");
}

export function untar(bytes, place) {
  const long = {};
  for (let at = 0; bytes[at];) {
    const head = bytes.subarray(at, at + 512), field = (from, length) => text(head.subarray(from, from + length));
    const size = parseInt(field(124, 12), 8) || 0, kind = field(156, 1), body = bytes.subarray(at + 512, at + 512 + size);
    at += 512 + Math.ceil(size / 512) * 512;
    if (kind === "L" || kind === "K") {
      long[kind] = text(body);
      continue;
    }
    const path = `${place}/${long.L ?? field(0, 100)}`, target = long.K ?? field(157, 100);
    delete long.L;
    delete long.K;
    if (kind === "5") {
      mkdirSync(path, { recursive: true });
      continue;
    }
    mkdirSync(dirname(path), { recursive: true });
    rmSync(path, { force: true });
    if (kind === "2") symlinkSync(target, path);
    else if (kind === "1") linkSync(`${place}/${target}`, path);
    else if (kind === "0" || !kind) {
      writeFileSync(path, body);
      chmodSync(path, parseInt(field(100, 8), 8) & 0o755 | 0o600);
    } else throw new Error(`${path}: a file of the unknown kind ${kind}`);
  }
}
