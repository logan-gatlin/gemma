import { extname } from "node:path";
import { writeSync } from "node:fs";
import type { FileWriter } from "@gemma/core/internal.ts";

interface Work { readonly writer: string; readonly value: unknown; readonly path: string; readonly ring: number }

addEventListener("message", async ({ data: { writer, value, path, ring } }: MessageEvent<Work>) => {
  try {
    const write: FileWriter<unknown> = (await import(writer)).default;
    const { bytes, warning } = await write(extname(path).slice(1).toLowerCase(), value, path);
    const data = typeof bytes === "string" ? Buffer.from(bytes) : bytes;
    for (let at = 0; at < data.length;) {
      const count = writeSync(ring, data, at, data.length - at, at);
      if (!count) throw Error("The file took no data.");
      at += count;
    }
    globalThis.postMessage({ size: data.byteLength, warning });
  } catch (error) {
    globalThis.postMessage({ error: error instanceof Error ? error.message : String(error) });
  }
}, { once: true });
