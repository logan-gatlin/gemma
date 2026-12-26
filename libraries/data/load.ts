import { endings, fileFault, gp, input, instruments, node, number, output, string, ui } from "@gemma/core";
import type { Answer, Loader, Request } from "./loader.ts";
import { heightOf, linesOf, print, sheet, width } from "./page.ts";
import { holdsKey, isAddress, shortAddress } from "./texts.ts";

const rows = 5, glass = heightOf(rows), height = glass + 32;
const kinds = { filters: [["Texts", endings.Texts]] } as const;

const waiting = new Map<number, (answer: Answer) => void>();
let port: Loader | undefined, serial = 0;

function open() {
  const made: Loader = Reflect.get(globalThis, Symbol.for("gemma.connect"))(new URL("./loader.ts", import.meta.url));
  made.onmessage = ({ data: { id, ...answer } }) => {
    waiting.get(id)?.(answer);
    waiting.delete(id);
  };
  made.addEventListener("close", () => {
    port = undefined;
    for (const answer of waiting.values()) answer({ text: null, at: null, trouble: "The loading stopped", since: null, now: Date.now(), next: 1 });
    waiting.clear();
  });
  return made;
}

function ask(request: Request) {
  const loader = port ??= open();
  return new Promise<Answer>(answer => {
    waiting.set(++serial, answer);
    loader.postMessage({ id: serial, ...request });
  });
}

function clock(at: number, now: number) {
  const [day, today] = [new Date(at), new Date(now)], two = (n: number) => String(n).padStart(2, "0");
  const time = `${two(day.getHours())}:${two(day.getMinutes())}`;
  return day.toDateString() === today.toDateString() ? time : `${day.toLocaleString("en", { month: "short" })} ${day.getDate()}, ${time}`;
}

export default node({
  name: "Load",
  inputs: {
    file: input(string(), "", "The path of a file or a web address."),
    every: input(number(), 600, "How long until a web address is asked again, in seconds."),
  },
  types: {} as { report: Omit<Answer, "text" | "next" | "trouble"> & { readonly trouble: string | null } },
  outputs: { text: output(string(), "The whole text found there.") },
  restart: ["file"],
  when: { every: ({ config, connected }) => connected.includes("file") || isAddress(config.file.trim()) },
  async execute({ inputs: { file, every }, again, exporting, watchFile, againIn, report, warn }) {
    if (!file?.trim()) return null;
    const path = file.trim(), web = isAddress(path), source = web ? new URL(path).href : watchFile(path);
    const { text, next, trouble, ...rest } = await ask({ source, every: every === null ? null : Math.max(1, every), again, exporting });
    if (next !== null) againIn(next);
    const state = { ...rest, trouble: trouble && (!web ? fileFault(trouble, path) : typeof trouble === "string" ? trouble : trouble.message) };
    report(state);
    if (text === null) throw state.trouble;
    if (state.trouble && state.at !== null) warn(`The text of ${web ? shortAddress(path) : path} is from ${clock(state.at, state.now)}. ${state.trouble}`);
    return { text };
  },
  display(context) {
    const { ports, busy, report, outputs, error } = context, { mint, amber, red, low } = instruments;
    const file = (instruments.sample(context, "file") ?? "").trim(), text = outputs.text, web = isAddress(file), typed = !ports.file.connected;
    const { at = null, since = null, now = 0, trouble = error } = report ?? {}, failed = !!file && !busy && !!trouble;
    const old = failed && text !== null, lines = text === null ? [] : linesOf(text, { rows: old ? rows - 1 : rows, inks: line => Array<string>(line.length).fill(mint) });
    const paper = instruments.face(width, height, p => {
      const middle = glass + 3 + (height - glass - 3) / 2, time = !file ? "" : old ? at && "from " + clock(at, now) : failed ? since && "since " + clock(since, now) : text !== null && at ? clock(at, now) : "";
      sheet(p, rows, text === "" || !file && text === null);
      if (failed && text === null) instruments.complain(p, trouble, width, glass);
      p.well(0, glass + 3, width, height - glass - 3);
      if (file) p.lamp(busy || failed || text !== null, 16, middle, 5, busy ? amber : failed ? red : mint);
      if (old) p.text(trouble, 30, middle + 4.5, red, 13, "start", width - 40);
      else if (file && !web && !failed) p.text("on change", 30, middle + 4.5, low, 13, "start");
      if (time) p.text(time, width - 10, old ? glass - 10 : middle + 4.5, failed ? red : mint, 13, "end");
    });
    const warning = instruments.face(width, 26, p => {
      p.well(0, 0, width, 26);
      p.text("This key gets saved with the project", width / 2, 17.5, amber, 12.5, "middle");
    });
    const face = gp.div().sizeFull().relative().child(paper.absolute().inset(0)).child(print(lines, height));
    return [
      instruments.mount(ui.fixed(width, height, face), {}, { text: glass / 2 }),
      ui.textLine("file", { hint: "File or https://…", press: web ? ui.again() : ui.file("file", kinds) }),
      ...typed && holdsKey(file) ? [ui.fixed(width, 26, warning)] : [],
      ui.number("every", { format: "duration", min: 1 }),
    ];
  },

  description: "The text of a file or a web address, always up to date",
  tags: ["web", "file", "read", "open", "http", "rss", "json", "https", "url", "address", "api", "download", "weather", "import", "fetch", "csv", "xml", "feed", "data", "web client", "internet"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.6 12.2a3.3 3.3 0 0 1 .2-6.6 4.4 4.4 0 0 1 8.5.9 2.9 2.9 0 0 1 .4 5.7"/><path d="M9 8.4v7m-2.6-2.6L9 15.4l2.6-2.6"/>
  </svg>`,
  accent: "#9bd3a6",
});
