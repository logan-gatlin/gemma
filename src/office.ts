import { constants, promises, type Stats } from "node:fs";
import { dirname, join, resolve } from "node:path";

type Child = Bun.Subprocess<"pipe", "pipe", "pipe">;
type Part = string | Uint8Array<ArrayBuffer>;
interface Trouble { readonly code?: string; readonly message: string }
interface Batch { readonly parts: Uint8Array[]; readonly more: boolean; last: number }
interface Queued { readonly message: Part; readonly more: boolean }
interface Goal { queue: Batch[]; busy?: boolean; broken?: Trouble }
interface Line { web?: WebSocket; queue: Queued[]; unheard: number; wait: number; trouble: string }
interface Talk { readonly child: Child; poured: Promise<void>; left: number }

const GRACE = 1000, BEAT = 1000, FIRST = 60, SILENT = 30, GULP = 1 << 20, LAST_WORDS = 4096, QUIET = 30_000, LARGEST = 1e8, SOON = 1000, LATER = 30_000, LINKS = 40, MOST = 64e6, ROOM = 2e9, SLACK = 2e8, DAY = 864e5;
const talks = new Map<number, Talk>(), lines = new Map<string, Line>(), goals = new Map<string, Goal>(), fetches = new Map<string, AbortController>();
let port: MessagePort, bell: Int32Array<SharedArrayBuffer>, slack = 0;

function say(...news: readonly unknown[]) {
  port.postMessage(news);
  Atomics.add(bell, 0, 1);
  Atomics.notify(bell, 0);
}

async function lastWords(stream: ReadableStream<Uint8Array>) {
  const text = new TextDecoder();
  let words = "";
  for await (const bytes of stream) words = (words + text.decode(bytes, { stream: true })).slice(-LAST_WORDS);
  return words.trim().split("\n").at(-1);
}

function pour(talk: Talk, ...parts: readonly Part[]) {
  const { child: { stdin } } = talk;
  talk.poured = talk.poured.then(async () => {
    for (const part of parts) for (let at = 0; at < part.length; at += GULP) {
      stdin.write(part.slice(at, at + GULP));
      await stdin.flush();
      if (at + GULP < part.length) talk.left = SILENT;
    }
  }).catch(() => {});
}

async function end(talk: Talk) {
  try {
    await talk.poured;
    await talk.child.stdin.end();
  } catch {}
}

const codeOf = (error: unknown) => String((error as Partial<NodeJS.ErrnoException> | null)?.code);
const unless = (...codes: readonly string[]) => (error: unknown) => {
  if (!codes.includes(codeOf(error))) throw error;
  return null;
};
const about = (path: string) => promises.stat(path).catch(unless("ENOENT"));
const stampOf = (about: Stats | null) => about ? [about.mtimeMs, about.ctimeMs, about.size, about.ino].join() : "";

async function drafted(goal: string, mode: number, fill: (draft: string) => Promise<unknown>) {
  const draft = join(dirname(goal), ".gemma-" + crypto.randomUUID());
  try {
    await promises.writeFile(draft, "", { mode, flag: "wx" });
    await fill(draft);
    await promises.rename(draft, goal);
  } catch (error) {
    await promises.rm(draft, { force: true });
    throw error;
  }
}

async function goalOf(path: string) {
  for (let i = 0; i < LINKS; i++) {
    const link = await promises.readlink(path).catch(unless("ENOENT", "EINVAL", "UNKNOWN"));
    if (link === null) {
      const old = await about(path);
      if (old && !old.isFile()) throw Object.assign(Error(old.isDirectory() ? "This is a folder" : "This is no ordinary file"), { code: "ODD" });
      return { path, old };
    }
    path = resolve(await promises.realpath(dirname(path)), link);
  }
  throw Object.assign(Error("This link leads to itself"), { code: "ODD" });
}

async function replace(name: string, bytes: Uint8Array) {
  const { path, old } = await goalOf(name);
  if (old) await promises.access(path, constants.W_OK);
  await drafted(path, old ? 0o600 : 0o666, async draft => {
    await promises.writeFile(draft, bytes);
    if (old) await promises.chmod(draft, old.mode);
  });
}

async function append(name: string, bytes: Uint8Array) {
  const { path } = await goalOf(name);
  await promises.appendFile(path, bytes);
}

async function trim(folder: string) {
  const names = await promises.readdir(folder), files = await Promise.all(names.map(async name => ({ path: join(folder, name), file: await about(join(folder, name)) })));
  const used = ({ file }: (typeof files)[number]) => Math.max(file?.mtimeMs ?? 0, file?.atimeMs ?? 0);
  let room = ROOM;
  for (const [i, { path, file }] of files.sort((a, b) => used(b) - used(a)).entries()) if ((room -= file?.size ?? 0) < 0 && i) await promises.rm(path, { force: true });
}

async function keep(path: string, bytes: Uint8Array | null) {
  if (!bytes) return promises.rm(path, { force: true });
  if ((await promises.readFile(path).catch(unless("ENOENT")))?.equals(bytes)) return;
  const folder = dirname(path);
  await promises.mkdir(folder, { recursive: true, mode: 0o700 });
  await drafted(path, 0o600, draft => promises.writeFile(draft, bytes));
  if ((slack -= bytes.length) >= 0) return;
  slack = SLACK;
  await trim(folder);
}

const weigh = (message: Part) => 64 + Buffer.byteLength(message);

function hangUp(line: Line, trouble: string) {
  line.trouble = trouble;
  line.web?.close();
}

function dial(address: string, line: Line) {
  if (lines.get(address) !== line) return;
  if (line.unheard) return void setTimeout(dial, SOON, address, line);
  const { host } = new URL(address), web = line.web = new WebSocket(address);
  line.trouble = `${host} can't be reached`;
  web.binaryType = "arraybuffer";
  web.onopen = () => {
    Object.assign(line, { wait: SOON, trouble: `${host} ended the line` });
    say("line", address, true);
    for (const { message } of line.queue.splice(0)) web.send(message);
  };
  web.onmessage = ({ data }: MessageEvent<string | ArrayBuffer>) => {
    if (lines.get(address) !== line || web.readyState !== WebSocket.OPEN) return;
    const message = typeof data === "string" ? data : new Uint8Array(data), size = weigh(message);
    if (line.unheard + size > MOST) return hangUp(line, `More came from ${address} than Gemma could keep`);
    line.unheard += size;
    say("line", address, message);
  };
  web.onclose = () => {
    if (lines.get(address) !== line) return;
    say("line", address, null, line.trouble);
    line.queue = [];
    setTimeout(dial, line.wait, address, line);
    line.wait = Math.min(2 * line.wait, LATER);
  };
}

const orders = {
  join(address: string) {
    const line: Line = { queue: [], unheard: 0, wait: SOON, trouble: "" };
    lines.set(address, line);
    dial(address, line);
  },
  part(address: string) {
    const line = lines.get(address);
    lines.delete(address);
    line?.web?.close();
  },
  send(address: string, messages: readonly Part[], more: boolean) {
    const line = lines.get(address), { web } = line ?? {}, open = web?.readyState === WebSocket.OPEN;
    if (!line || !web || !open && web.readyState !== WebSocket.CONNECTING) return;
    if (open) for (const message of messages) web.send(message);
    else line.queue = [...line.queue.filter(old => more || old.more), ...messages.map(message => ({ message, more }))];
    if (web.bufferedAmount + line.queue.reduce((size, { message }) => size + weigh(message), 0) > MOST) hangUp(line, `${new URL(address).host} takes this too slowly`);
  },
  heard(address: string, size: number) {
    const line = lines.get(address);
    if (line) line.unheard = Math.max(0, line.unheard - size);
  },
  async write(path: string, number: number, bytes: Uint8Array | null, more: boolean, kept: boolean) {
    const goal: Goal = goals.get(path) ?? { queue: [] }, { queue } = goal, last = queue.at(-1);
    goals.set(path, goal);
    if (!more) goal.queue = [{ parts: bytes ? [bytes] : [], more, last: number }];
    else if (last && bytes) {
      last.parts.push(bytes);
      last.last = number;
    } else if (bytes) queue.push({ parts: [bytes], more, last: number });
    if (goal.busy) return;
    goal.busy = true;
    for (let batch; (batch = goal.queue.shift());) {
      const { parts, more, last } = batch, whole = Buffer.concat(parts);
      const carry = kept ? keep(path, parts.length ? whole : null) : !more ? replace(path, whole) : goal.broken ? Promise.reject(goal.broken) : append(path, whole);
      const trouble = await carry.then(() => null, ({ code, message }: Trouble) => ({ code, message }));
      if (!more) goal.broken = trouble ?? undefined;
      say("written", path, last, stampOf(await about(path).catch(() => null)), trouble, !!goal.broken);
    }
    goal.busy = false;
    if (!goal.broken) goals.delete(path);
  },
  forget(path: string) {
    const goal = goals.get(path);
    if (goal) goal.broken = undefined;
    if (!goal?.busy) goals.delete(path);
  },
  async fetch(address: string, path: string, answers: string, most: number) {
    const stop = new AbortController(), late = setTimeout(() => stop.abort(), QUIET), folder = dirname(path);
    const tell = (told: object) => { if (fetches.get(address) === stop) say("fetched", address, told); };
    fetches.set(address, stop);
    let begun = false;
    try {
      const { ok, status, body, headers } = await fetch(address, { signal: stop.signal, headers: { "accept-encoding": "identity" } }), length = headers.has("content-encoding") ? null : headers.get("content-length"), size = length === null ? null : Number(length);
      if (!ok || !body) return tell({ status });
      if ((size ?? Infinity) > most) {
        const said = answers && await promises.readFile(answers, "latin1").catch(() => "");
        if (said !== "yes") return tell({ size, refused: said === "no" });
      }
      begun = true;
      await promises.mkdir(folder, { recursive: true, mode: 0o700 });
      for (const name of await promises.readdir(folder)) if (Date.now() - ((await about(join(folder, name)))?.mtimeMs ?? Infinity) > DAY) await promises.rm(join(folder, name), { force: true });
      await drafted(path, 0o600, async draft => {
        const file = await promises.open(draft, "w");
        let got = 0;
        try {
          for await (const part of body) {
            late.refresh();
            if ((got += part.length) > (size ?? Infinity)) break;
            await file.writeFile(part);
          }
        } finally { await file.close(); }
        if (got !== (size ?? got)) throw Error("The answer has another length");
      });
      tell({ path });
    } catch (error) {
      tell(begun ? { trouble: { code: codeOf(error), message: String(error) } } : {});
    } finally {
      clearTimeout(late);
      stop.abort();
      if (fetches.get(address) === stop) fetches.delete(address);
    }
  },
  drop(address: string) {
    fetches.get(address)?.abort();
    fetches.delete(address);
  },
  async load(address: string, headers: Record<string, string>) {
    const stop = new AbortController(), parts: Uint8Array[] = [], late = setTimeout(() => stop.abort(), QUIET);
    let size = 0;
    try {
      const answer = await fetch(address, { headers, signal: stop.signal }), { ok, status, body } = answer;
      for await (const part of ok && body || []) {
        late.refresh();
        if ((size += part.length) > LARGEST) break;
        parts.push(part);
      }
      const tags = { "if-none-match": answer.headers.get("etag"), "if-modified-since": answer.headers.get("last-modified") };
      say("loaded", address, { status, large: size > LARGEST ? LARGEST / 1e6 : 0, bytes: ok ? Buffer.concat(parts) : null, tags: Object.fromEntries(Object.entries(tags).filter(([, tag]) => tag)) });
    } catch {
      say("loaded", address, {});
    }
    clearTimeout(late);
    stop.abort();
  },
  async open(id: number, command: string[], options: { readonly detached?: boolean }) {
    let child: Child;
    try {
      child = Bun.spawn(command, { ...options, cwd: dirname(command[0]), stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    } catch (error) {
      return say(id, null, (error as Error).message);
    }
    const talk: Talk = { child, poured: Promise.resolve(), left: FIRST }, last = lastWords(child.stderr), text = new TextDecoder();
    talks.set(id, talk);
    const over = (words?: string) => {
      if (!talks.delete(id)) return;
      clearInterval(beat);
      say(id, null, words);
    };
    const beat = setInterval(() => {
      if (talk.left--) return pour(talk, "\n");
      try {
        process.kill(options.detached ? -child.pid : child.pid, "SIGKILL");
      } catch {
        child.kill("SIGKILL");
      }
      over("it no longer answered");
    }, BEAT);
    let rest = "";
    for await (const bytes of child.stdout) {
      talk.left = SILENT;
      const lines = (rest + text.decode(bytes, { stream: true })).split("\n");
      rest = lines.pop() ?? "";
      const news = lines.filter(Boolean);
      if (news.length) say(id, news);
    }
    await child.exited;
    over(await last);
  },
  tell(id: number, ...parts: readonly Part[]) {
    const talk = talks.get(id);
    if (talk) pour(talk, ...parts);
  },
  async close(id: number) {
    const talk = talks.get(id);
    if (!talk) return;
    end(talk);
    await Bun.sleep(GRACE);
    talk.child.kill("SIGKILL");
  },
  async leave() {
    await Promise.all([...talks.values()].map(end));
    say(0);
  },
};

addEventListener("message", ({ data }: MessageEvent<{ readonly port: MessagePort; readonly bell: Int32Array<SharedArrayBuffer> }>) => {
  ({ port, bell } = data);
  port.onmessage = ({ data: [order, ...words] }: { readonly data: readonly [order: keyof typeof orders, ...words: unknown[]] }) => Reflect.apply(orders[order], orders, words);
}, { once: true });
