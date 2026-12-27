import type { Commands } from "./api.js";

const encoder = new TextEncoder(), decoder = new TextDecoder();

export function bridge({ exports: { memory, room, ask, answered, print } }: WebAssembly.Instance) {
  if (!(memory instanceof WebAssembly.Memory) || typeof room !== "function" || typeof ask !== "function" || typeof answered !== "function" || typeof print !== "function") throw new Error("Missing engine exports");
  const bytes = (at: number, size: number) => new Uint8Array(memory.buffer, at, size);
  const send = <K extends keyof Commands>(name: K, ...args: Parameters<Commands[K]>): ReturnType<Commands[K]> => {
    const line = encoder.encode(JSON.stringify([name, ...args])), at = room(line.length);
    bytes(at, line.length).set(line);
    const answer = ask(at, line.length), [good, value] = JSON.parse(decoder.decode(bytes(answer, answered())));
    if (!good) throw new Error(value);
    return value;
  };
  return { bytes, memory, send, picture: (stage: number, id: number) => bytes(print(stage, id), answered()).slice() };
}
