import { readCloud } from "./scan-codecs.ts";
import { damaged } from "./ply.ts";

addEventListener("message", async ({ data: { file, binary } }: MessageEvent<{ file: string; binary?: string }>) => {
  try {
    const cloud = await readCloud(file, binary);
    for (const column of Object.values(cloud)) if (column instanceof Float64Array && !column.every(Number.isFinite)) throw "This scan has an invalid point";
    globalThis.postMessage({ cloud });
  } catch (error) {
    const reason = error instanceof RangeError ? damaged : error instanceof Error
      ? { code: (error as NodeJS.ErrnoException).code, message: error.message } : error;
    globalThis.postMessage({ error: reason });
  }
}, { once: true });
