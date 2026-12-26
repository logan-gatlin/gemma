import { dirname } from "node:path";

type Child = Bun.Subprocess<"pipe", "pipe", "pipe">;
type Part = string | Uint8Array<ArrayBuffer>;
interface Talk { readonly child: Child; poured: Promise<void>; left: number }

const GRACE = 1000, BEAT = 1000, FIRST = 60, SILENT = 30, GULP = 1 << 20, LAST_WORDS = 4096;
const talks = new Map<number, Talk>();
let port: MessagePort, bell: Int32Array<SharedArrayBuffer>;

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

const orders = {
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
