import type { Answer, Calls, Reply } from "./engine/api.js";

interface Waiting { done(value: Answer): void; fail(error: Error): void }
const place = new URL("engine/worker.js", import.meta.url);
let worker: Worker | undefined, ready: Promise<void>, loads = false, endless = "", asked = 0, limit: number;
let refused: Error | undefined;
const waiting = new Map<number, Waiting>(), lost = new Set<() => void>();

function refuse(why: string) {
  refused = Object.assign(new Error(why), { refused: true });
  clearTimeout(limit);
  for (const { fail } of waiting.values()) fail(refused);
  waiting.clear();
}

function start() {
  try { worker = new Worker(place, { type: "module" }); } catch (error) {
    refuse(error instanceof Error ? error.message : String(error));
    throw refused;
  }
  const mine = worker;
  let stands = loads = false;
  ready = new Promise((done, fail) => waiting.set(0, { done: (told: { endless: string }) => { endless = told.endless; stands = true; done(); }, fail }));
  ready.catch(() => {});
  worker.onerror = event => { if (!stands && worker === mine) refuse(event.message); };
  worker.onmessage = ({ data }: MessageEvent<Reply>) => {
    if (worker !== mine) return;
    if (typeof data === "boolean") {
      loads = data;
      return watch();
    }
    const [number, good, value] = data, wait = waiting.get(number);
    waiting.delete(number);
    watch();
    if (good) wait?.done(value); else if (number) wait?.fail(new Error(value)); else {
      wait!.fail(new Error(value));
      refuse(value);
    }
  };
}

function watch() {
  clearTimeout(limit);
  if (loads || !waiting.size || waiting.has(0)) return;
  limit = window.setTimeout(() => {
    worker!.terminate();
    const left = [...waiting.values()];
    waiting.clear();
    worker = undefined;
    for (const { fail } of left) fail(Object.assign(new Error(endless), { late: true }));
    for (const tell of lost) tell();
  }, 5000);
}

export function call<K extends keyof Calls>(name: K, ...given: Parameters<Calls[K]>): Promise<Awaited<ReturnType<Calls[K]>>>;
export async function call(name: keyof Calls, ...given: unknown[]): Promise<unknown> {
  if (refused) throw refused;
  if (!worker) start();
  const here = worker!;
  try { await ready; } catch { throw refused; }
  if (here !== worker) throw Object.assign(new Error(endless), { late: true });
  return new Promise<Answer>((done, fail) => {
    waiting.set(++asked, { done, fail });
    here.postMessage([asked, name, ...given]);
    if (waiting.size === 1) watch();
  });
}

export const whenLost = (tell: () => void) => lost.add(tell);
