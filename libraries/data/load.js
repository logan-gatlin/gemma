import { endings, fileFault, gp, input, instruments, number, output, string, ui } from "@gemma/core";
import { heightOf, linesOf, print, sheet, width } from "./page.js";
import { holdsKey, isAddress, shortAddress } from "./texts.js";

const rows = 5, glass = heightOf(rows), height = glass + 32;
const kinds = { filters: [["Texts", endings.Texts]] };

const waiting = new Map();
let port, serial = 0;

function open() {
  port = globalThis[Symbol.for("gemma.connect")](new URL("./loader.js", import.meta.url));
  port.onmessage = ({ data }) => {
    waiting.get(data.id)?.(data);
    waiting.delete(data.id);
  };
  port.addEventListener("close", () => {
    port = undefined;
    for (const answer of waiting.values()) answer({ text: null, trouble: "The loading stopped", next: 1 });
    waiting.clear();
  });
}

function ask(request) {
  if (!port) open();
  return new Promise(answer => {
    waiting.set(++serial, answer);
    port.postMessage({ id: serial, ...request });
  });
}

function clock(at, now) {
  const [day, today] = [new Date(at), new Date(now)], two = n => String(n).padStart(2, "0");
  const time = `${two(day.getHours())}:${two(day.getMinutes())}`;
  return day.toDateString() === today.toDateString() ? time : `${day.toLocaleString("en", { month: "short" })} ${day.getDate()}, ${time}`;
}

export default {
  name: "Load",
  inputs: {
    from: input(string(), "", "The path of a file or a web address."),
    every: input(number(), 600, "How long until a web address is asked again, in seconds."),
  },
  outputs: { text: output(string(), "The whole text found there.") },
  restart: ["from"],
  when: { every: ({ config, connected }) => connected.includes("from") || isAddress(config.from.trim()) },
  async execute({ inputs: { from, every }, again, exporting, watchFile, againIn, report, warn }) {
    if (!from?.trim()) return null;
    const path = from.trim(), web = isAddress(path), source = web ? new URL(path).href : watchFile(path);
    const { text, next, trouble, ...rest } = await ask({ source, every: every === null ? null : Math.max(1, every), again, exporting });
    if (next !== null) againIn(next);
    const state = { ...rest, trouble: trouble && (web ? trouble.message ?? trouble : fileFault(trouble, path)) };
    report(state);
    if (text === null) throw state.trouble;
    if (state.trouble) warn(`The text of ${web ? shortAddress(path) : path} is from ${clock(state.at, state.now)}. ${state.trouble}`);
    return { text };
  },
  display(context) {
    const { ports, busy, report, output, error } = context, { mint, amber, red, low } = instruments;
    const from = (instruments.sample(context, "from") ?? "").trim(), text = output("text"), web = isAddress(from), typed = !ports.from.connected;
    const { at = null, since = null, now = at, trouble = error } = report ?? {}, failed = !!from && !busy && !!trouble;
    const old = failed && text !== null, lines = text === null ? [] : linesOf(text, { rows: old ? rows - 1 : rows, inks: line => Array(line.length).fill(mint) });
    const paper = instruments.face(width, height, p => {
      const middle = glass + 3 + (height - glass - 3) / 2, time = !from ? "" : old ? "from " + clock(at, now) : failed ? since && "since " + clock(since, now) : text !== null && at ? clock(at, now) : "";
      sheet(p, rows, text === "" || !from && text === null);
      if (failed && text === null) instruments.complain(p, trouble, width, glass);
      p.well(0, glass + 3, width, height - glass - 3);
      if (from) p.lamp(16, middle, busy || failed || text !== null, 5, busy ? amber : failed ? red : mint);
      if (old) p.text(30, middle + 4.5, trouble, red, 13, "start", width - 40);
      else if (from && !web && !failed) p.text(30, middle + 4.5, "on change", low, 13, "start");
      if (time) p.text(width - 10, old ? glass - 10 : middle + 4.5, time, failed ? red : mint, 13, "end");
    });
    const warning = instruments.face(width, 26, p => {
      p.well(0, 0, width, 26);
      p.text(width / 2, 17.5, "This key gets saved with the project", amber, 12.5, "middle");
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0)).child(print(lines, height));
    return [
      instruments.mount(ui.fixed(width, height, face), {}, { text: glass / 2 }),
      ui.textLine("from", { hint: "File or https://…", press: web ? ui.again() : ui.file("from", kinds) }),
      ...typed && holdsKey(from) ? [ui.fixed(width, 26, warning)] : [],
      ui.number("every", { format: "duration", min: 1 }),
    ];
  },

  description: "The text of a file or a web address, always up to date",
  tags: ["file", "read", "open", "web", "http", "https", "url", "address", "api", "fetch", "download", "import", "csv", "json", "xml", "rss", "feed", "weather", "data", "web client"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.6 12.2a3.3 3.3 0 0 1 .2-6.6 4.4 4.4 0 0 1 8.5.9 2.9 2.9 0 0 1 .4 5.7"/><path d="M9 8.4v7m-2.6-2.6L9 15.4l2.6-2.6"/>
  </svg>`,
  accent: "#9bd3a6",
};
