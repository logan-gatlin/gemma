type Pairs = readonly (readonly [number, number])[];
export interface Index {
  readonly decoder: string; readonly rate: number; readonly frames: number; readonly seconds: number; readonly chunk: number; readonly guard: number; readonly warning?: string;
  readonly origin: number; readonly until: number; readonly linear: boolean; readonly chain: boolean;
  readonly points: Pairs; readonly clusters: Pairs; readonly gaps: Pairs;
}
export interface Track extends Index { readonly file: string; readonly size: number }

interface Module {
  readonly memory: WebAssembly.Memory;
  open(size: number, rate: number, frames: number, origin: number, until: number, linear: boolean, chain: boolean): void;
  index(kind: number, a: number, b: number): void;
  window(index: number): void;
}

export function decoder(module: WebAssembly.Module, { size, rate, frames, origin, until, linear, chain, points, clusters, gaps }: Track, read: (at: number, into: Uint8Array) => void) {
  let data: Float32Array<ArrayBuffer>;
  const bytes = (start: number, length: number) => new Uint8Array(wasm.memory.buffer, start, length);
  const wasm = new WebAssembly.Instance(module, { env: {
    read_at(at: number, start: number, length: number) { read(at, bytes(start, length)); },
    samples(start: number, length: number) { data = new Float32Array(bytes(start, length).slice().buffer); },
    error(start: number, length: number) { throw new Error(new TextDecoder().decode(bytes(start, length))); },
  } }).exports as unknown as Module;
  wasm.open(size, rate, frames, origin, until, linear, chain);
  [points, clusters, gaps].forEach((pairs, kind) => {
    for (const [a, b] of pairs) wasm.index(kind, a, b);
  });
  return (index: number) => {
    wasm.window(index);
    return data;
  };
}
