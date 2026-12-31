import { signal } from "@gemma/core";
import { again, fileName, watched } from "@gemma/core/internal.ts";

interface Opened { readonly files: readonly (readonly [path: string, stamp: string])[] }

export function reader<T extends Opened>(read: (path: string, signal: AbortSignal, file: string) => Promise<T>) {
  const cache = new WeakMap<object, { file: string; data: T }>();
  function known(node: object, file?: string) {
    const entry = cache.get(node);
    return entry && entry.file === file ? entry.data : undefined;
  }
  return {
    known,
    async open(node: object, file: string) {
      if (!file.trim()) return;
      const old = known(node, file);
      if (!again() && old?.files.every(([path, stamp]) => watched(path)[1] === stamp)) return old;
      cache.delete(node);
      const stop = signal(), data = await read(fileName(file), stop, file);
      stop.throwIfAborted();
      cache.set(node, { file, data });
      return data;
    },
  };
}
