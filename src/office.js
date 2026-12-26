import { dirname } from "node:path";

const GRACE = 1000, BEAT = 1000, FIRST = 60, SILENT = 10, GULP = 1 << 20, LAST_WORDS = 4096;
const talks = new Map();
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

function pour(talk, ...parts) {
  const { child: { stdin } } = talk;
  talk.poured = talk.poured.then(async () => {
    for (const part of parts) for (let at = 0; at < part.length; at += GULP) {
      stdin.write(part.slice(at, at + GULP));
      await stdin.flush();
      if (at + GULP < part.length) talk.left = SILENT;
    }
  }).catch(() => {});
}

async function end(talk) {
  try {
    await talk.poured;
    await talk.child.stdin.end();
  } catch {}
}

const orders = {
  async open(id, command, options) {
    let child;
    try {
      child = Bun.spawn(command, { ...options, cwd: dirname(command[0]), stdio: ["pipe", "pipe", "pipe"], windowsHide: true });
    } catch (error) {
      return say(id, null, error.message);
    }
    const talk = { child, poured: Promise.resolve(), left: FIRST, words: null }, last = lastWords(child.stderr), text = new TextDecoder();
    talks.set(id, talk);
    const beat = setInterval(() => {
      if (talk.left--) return pour(talk, "\n");
      talk.words = "it no longer answered";
      child.kill("SIGKILL");
    }, BEAT);
    let rest = "";
    for await (const bytes of child.stdout) {
      talk.left = SILENT;
      const lines = (rest + text.decode(bytes, { stream: true })).split("\n");
      rest = lines.pop();
      const news = lines.filter(Boolean);
      if (news.length) say(id, news);
    }
    await child.exited;
    clearInterval(beat);
    talks.delete(id);
    const words = await last;
    say(id, null, talk.words ?? words);
  },
  tell(id, ...parts) {
    const talk = talks.get(id);
    if (talk) pour(talk, ...parts);
  },
  async close(id) {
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

addEventListener("message", ({ data }) => {
  ({ port, bell } = data);
  port.onmessage = ({ data: [order, ...words] }) => orders[order](...words);
}, { once: true });
