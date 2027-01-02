import { spreadsheet } from "./workbook.ts";

addEventListener("message", async ({ data }: MessageEvent<Uint8Array>) => {
  try {
    globalThis.postMessage({ text: await spreadsheet(data) });
  } catch (error) {
    globalThis.postMessage({ error: error instanceof Error ? error.message : String(error) });
  }
}, { once: true });
