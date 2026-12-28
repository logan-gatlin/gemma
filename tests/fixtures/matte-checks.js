import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { recall, remember } from "../../libraries/graphics/matte-files.ts";
import { transfer } from "../../libraries/core/transfer.ts";
import { folder, make } from "../../libraries/graphics/onnx-files.ts";
import { sweep } from "../../libraries/graphics/onnx-runtime.ts";

const file = Uint8Array.from({ length: 300_000 }, (_, i) => i * 31 % 251);
const sha256 = new Bun.CryptoHasher("sha256").update(file).digest("hex");

async function served(respond, more = {}) {
  const asked = [], place = mkdtempSync(join(make(folder("download")), "a")), opened = Promise.withResolvers();
  const target = join(place, "model");
  const server = createServer((request, response) => {
    const range = request.headers.range ?? null;
    asked.push(range);
    respond(asked.length, response, Number(range?.slice(6, -1)), target + ".part");
  }).listen(0, "127.0.0.1", opened.resolve);
  await opened.promise;
  const job = { resume: true, url: `http://127.0.0.1:${server.address().port}/model`, size: file.length, sha256, file: target, pause: 1, ...more };
  try {
    await transfer(job);
    return { asked, left: readdirSync(place), same: Buffer.from(file).equals(readFileSync(target)) };
  } catch (error) {
    return { asked: asked.length, left: readdirSync(place), error };
  } finally {
    server.close();
    server.closeAllConnections();
  }
}

const whole = (_, response) => response.end(file);
const refuse = (response, status) => response.writeHead(status).end();
const rest = (response, from) => response.writeHead(206).end(file.subarray(from));
const silent = response => response.write(file.subarray(0, 100_000));
const cut = async (response, part) => {
  silent(response);
  while ((statSync(part, { throwIfNoEntry: false })?.size ?? 0) < 100_000) await Bun.sleep(1);
  response.destroy();
};
const damaged = response => response.end(file.map(byte => byte ^ 1));

export const downloads = async () => ({
  plain: await served(whole),
  cut: await served((n, response, from, part) => n === 1 ? cut(response, part) : rest(response, from)),
  silent: await served((n, response, from) => n === 1 ? silent(response) : rest(response, from), { patience: 1000 }),
  restarted: await served((n, response, _, part) => n === 1 ? cut(response, part) : whole(n, response)),
  repaired: await served((n, response) => n === 1 ? damaged(response) : whole(n, response)),
  damaged: await served((_, response) => damaged(response)),
  long: await served((_, response) => response.end(new Uint8Array(file.length + 9))),
  gone: await served((_, response) => refuse(response, 404)),
  busy: await served((n, response) => n < 3 ? refuse(response, 503) : whole(n, response)),
  offline: await served(whole, { url: "http://127.0.0.1:1/model" }),
});

export function results() {
  const place = folder("some-results"), level = new Uint8Array(1000).fill(7);
  for (let i = 0; i < 230; i++) remember(`r${i}`, level, place);
  const kept = readdirSync(place).length;
  writeFileSync(join(place, "r229"), "damaged");
  make(folder("models"));
  for (const name of ["1.graph", "model.onnx", "model.onnx.part", "model.safetensors"]) writeFileSync(folder("models", name), "");
  sweep();
  const swept = readdirSync(folder("models")).sort();
  rmSync(folder("models"), { recursive: true });
  return { kept, same: Buffer.from(level).equals(recall("r228", 1000, place)), short: recall("r228", 999, place), damaged: recall("r229", 1000, place), none: recall("no", 1, place), swept };
}
