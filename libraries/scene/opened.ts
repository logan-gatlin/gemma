import { signal, warn } from "@gemma/core";
import { again, fileName, watched } from "@gemma/core/internal.ts";

interface Opened { readonly files: readonly (readonly [path: string, stamp: string])[] }

export function reader<T extends Opened>(read: (path: string, signal: AbortSignal, file: string) => Promise<T>) {
  const cache = new WeakMap<object, Map<string, T>>();
  return {
    known(node: object, file: string | null) {
      return file ? cache.get(node)?.get(file) : undefined;
    },
    async open<R>(node: object, given: readonly { readonly file: string | null }[], output: (value?: T) => R) {
      const old = again() ? undefined : cache.get(node), next = new Map<string, T>(), stop = signal();
      const rows: R[] = [];
      for (const { file } of given) {
        if (!file?.trim() || next.has(file)) {
          rows.push(output(file ? next.get(file) : undefined));
          continue;
        }
        try {
          const known = old?.get(file);
          const data = known && known.files.every(([path, stamp]) => watched(path)[1] === stamp) ? known : await read(fileName(file), stop, file);
          stop.throwIfAborted();
          next.set(file, data);
          rows.push(output(data));
        } catch (error) {
          stop.throwIfAborted();
          if (error instanceof Error && error.name === "AbortError") throw error;
          warn(String(error));
          rows.push(output());
        }
      }
      cache.set(node, next);
      return rows;
    },
  };
}
