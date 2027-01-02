import { fileFault, scanWorker, scanFile, scanColumn } from "@gemma/core/internal.ts";
import type { Cloud } from "./scan.ts";
import { openScan } from "./cloud-file.ts";

export async function readCloud(file: string, path: string, signal: AbortSignal) {
  try {
    if (!Reflect.has(globalThis, Symbol.for("gemma.program"))) return await openScan(file, () => { throw scanFile(); });
    const worker = scanWorker(new URL("./cloud-worker.ts", import.meta.url));
    let abort: () => void;
    try {
      return await new Promise<Cloud>((resolve, reject) => {
        abort = () => reject(signal.reason);
        signal.addEventListener("abort", abort, { once: true });
        worker.onmessage = ({ data }) => {
          if (data.error) return reject(data.error);
          const cloud: Cloud = data.cloud;
          for (const column of Object.values(cloud)) if (column instanceof Float64Array) scanColumn(column, cloud.count);
          resolve(cloud);
        };
        worker.onerror = event => reject(event.message);
        worker.addEventListener("close", () => reject("Loading the scan stopped"));
        worker.postMessage({ file, binary: scanFile() });
      });
    } finally {
      signal.removeEventListener("abort", abort!);
      worker.terminate();
    }
  } catch (reason) {
    throw fileFault(reason, path);
  }
}
