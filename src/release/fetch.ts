import { fstatSync, ftruncateSync, openSync, writeSync } from "node:fs";

const [, url, path, most] = process.argv;
const patience = 30000, quit = new AbortController();
let timer: ReturnType<typeof setTimeout> | undefined;
const stir = () => {
  clearTimeout(timer);
  timer = setTimeout(() => quit.abort(), patience);
};
try {
  const file = openSync(path, "a");
  let have = fstatSync(file).size;
  stir();
  const headers = { "User-Agent": "Gemma", "Accept-Encoding": "identity", ...have && { Range: `bytes=${have}-` } };
  const answer = await fetch(url, { headers, signal: quit.signal });
  if (!answer.ok) throw answer.status;
  if (!answer.headers.get("Content-Range")?.startsWith(`bytes ${have}-`)) ftruncateSync(file, have = 0);
  for await (const part of answer.body ?? []) {
    stir();
    have += part.length;
    if (have > Number(most)) throw "size";
    for (let at = 0; at < part.length;) at += writeSync(file, part, at);
  }
  process.exit();
} catch (error) {
  console.error((error as { readonly code?: string } | null)?.code ?? String(error));
  process.exit(1);
}
