import { dirname } from "node:path";

const GRACE = 1000, LAST_WORDS = 4096;
const children = new Map();
let port, bell;

function say(...news) {
  port.postMessage(news);
  Atomics.add(bell, 0, 1);
  Atomics.notify(bell, 0);
}

async function lastWords(stream) {
  const text = new TextDecoder();
  let words = "";
  for await (const bytes of stream) words = (words + text.decode(bytes, { stream: true })).slice(-LAST_WORDS);
  return words.trim().split("\n").at(-1);
}

async function end({ stdin }) {
  try { await stdin.end(); } catch {}
}

const orders = {
  async open(id, command, options) {
    let child;
    try {
      child = Bun.spawn(command, { ...options, cwd: dirname(command[0]), stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    } catch (error) {
      return say(id, null, error.message);
    }
    children.set(id, child);
    const last = lastWords(child.stderr), text = new TextDecoder();
    let rest = "";
    for await (const bytes of child.stdout) {
      const lines = (rest + text.decode(bytes, { stream: true })).split("\n");
      rest = lines.pop();
      if (lines.length) say(id, lines);
    }
    await child.exited;
    children.delete(id);
    say(id, null, await last);
  },
  async tell(id, ...parts) {
    const pipe = children.get(id)?.stdin;
    try {
      for (const part of parts) pipe?.write(part);
      await pipe?.flush();
    } catch {}
  },
  async close(id) {
    const child = children.get(id);
    if (!child) return;
    end(child);
    await Bun.sleep(GRACE);
    child.kill("SIGKILL");
  },
  async leave() {
    await Promise.all([...children.values()].map(end));
    say(0);
  },
};

addEventListener("message", ({ data }) => {
  ({ port, bell } = data);
  port.onmessage = ({ data: [order, ...words] }) => orders[order](...words);
}, { once: true });
