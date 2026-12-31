import type { Box, Surfaces } from "./face.ts";
import type { Color, Media } from "./types.ts";
import { light, transforms } from "./internal.ts";

export type * from "./types.ts";
export type * from "./marks.ts";
export type * from "./face.ts";

export interface Node<In, Out> {
  execute(row: In): Out | undefined;
  display(): Box;
  copy(): Node<In, Out>;
}

export function rgba(r: number, g: number, b: number, a = 1): Color {
  if (![r, g, b, a].every(Number.isFinite)) throw TypeError("rgba() takes red, green, blue and an optional alpha, each a number");
  return [r, g, b, a];
}

function toolkit<T extends object>(name: string): T {
  const current = () => Reflect.get(Reflect.get(globalThis, Symbol.for("gemma.ui")), name);
  return new Proxy(Object.create(null), {
    get: (_, key) => current()[key],
    has: (_, key) => key in current(),
    ownKeys: () => Reflect.ownKeys(current()),
    getOwnPropertyDescriptor(_, key) {
      const field = Object.getOwnPropertyDescriptor(current(), key);
      if (field) return { ...field, configurable: true };
    },
  });
}

export const gp = toolkit<Surfaces>("gp");

export { transforms };

const media = <K extends keyof Media>(name: K) => ((...given: unknown[]) => Reflect.get(globalThis, Symbol.for("gemma.media"))[name](...given)) as Media[K];

export const { linear: toLight, display: toScreen, brightness: brightnessOf } = light;

export const warn = media("warn");
export const read = media("read");
export const write = media("write");
export const keep = media("keep");
export const download = media("download");
export const signal = media("signal");
export const delta = media("delta");
export const glance = media("glance");
