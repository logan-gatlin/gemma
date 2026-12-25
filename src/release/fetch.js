const { fstatSync, ftruncateSync, openSync, writeSync } = require("node:fs");
const [, url, path, most] = process.argv;
const patience = 30000, quit = new AbortController();
let timer;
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
  if (!answer.headers.get("Content-Range")?.startsWith(`bytes ${have}-`)) ftruncateSync(file, have = 0);
  if (!answer.ok) throw answer.status;
  for await (const part of answer.body) {
    stir();
    have += part.length;
    if (have > most) throw "size";
    for (let at = 0; at < part.length;) at += writeSync(file, part, at);
  }
  process.exit();
} catch (error) {
  console.error(error?.code ?? String(error));
  process.exit(1);
}
