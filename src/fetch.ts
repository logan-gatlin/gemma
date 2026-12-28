import { promises } from "node:fs";
import { download } from "../libraries/core/transfer.ts";

async function load() {
  const [, , url, path, most] = process.argv;
  const file = await promises.open(path, "a");
  const stream = download();
  try {
    const { size } = await file.stat();
    const { answer, resumed, write } = await stream.from(url, size, { "User-Agent": "Gemma" });
    if (!answer.ok) throw answer.status;
    if (answer.status === 206 && (!resumed || !answer.headers.has("content-range"))) throw 416;
    if (size && !resumed) await file.truncate();
    if (await write(file, Number(most)) > Number(most)) throw "size";
  } finally {
    stream.close();
    await file.close();
  }
}

load().catch(error => {
  console.error(error?.code ?? String(error));
  process.exit(1);
});
