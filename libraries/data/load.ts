import { signal, gp, input, instruments, node, number, output, string, ui, typeOf, address, read, keep } from "@gemma/core";
import { response, report, warn } from "@gemma/core/internal.ts";
import { heightOf, linesOf, print, sheet, width } from "./page.ts";
import { decode, holdsKey, isAddress, shortAddress } from "./texts.ts";

const rows = 5, glass = heightOf(rows), height = glass + 32;

interface Status { readonly at?: number | null; readonly since?: number | null; readonly now?: number; readonly trouble?: string | null }
interface Saved { readonly at: number; readonly text: string }

function clock(at: number, now: number) {
  const [day, today] = [new Date(at), new Date(now)], two = (n: number) => String(n).padStart(2, "0");
  const time = `${two(day.getHours())}:${two(day.getMinutes())}`;
  return day.toDateString() === today.toDateString() ? time : `${day.toLocaleString("en", { month: "short" })} ${day.getDate()}, ${time}`;
}

export default node({
  name: "Load",
  inputs: ({ file }) => ({
    file: input(address("text/*"), "", "The path of a file or a web address."),
    ...(typeOf("file") || isAddress(String(file).trim())) && { every: input(number({ min: 1, unit: "s" }), 600, "How long until a web address is asked again, in seconds.") },
  }),
  outputs: { text: output(string(), "The whole text found there.") },
  async execute({ file, every }) {
    signal();
    if (!file) return null;
    const web = isAddress(file), key = "Text from " + file, now = Date.now();
    if (web) response(every ?? 600);
    let saved: Saved | null = null, trouble: string | null = null;
    try {
      const bytes = read(file);
      if (!bytes) return null;
      const { charset, issue } = response();
      trouble = issue ?? null;
      if (!trouble) {
        saved = { text: decode(bytes, charset), at: now };
        if (web) keep(key, saved);
      }
    } catch (error) {
      trouble = String(error);
    }
    if (!saved && web) saved = keep<Saved>(key);
    report({ at: saved?.at ?? null, since: trouble ? now : null, now, trouble });
    if (!saved) throw trouble;
    if (trouble) warn(`The text of ${shortAddress(file)} is from ${clock(saved.at, now)}. ${trouble}`);
    return { text: saved.text };
  },
  display(context, { at = null, since = null, now = 0, trouble = context.error }: Status) {
    const { ports, busy, outputs } = context, { mint, amber, red, low } = instruments;
    const file = (instruments.sample(context, "file") ?? "").trim(), text = outputs.text, web = isAddress(file), typed = !ports.file.connected;
    const failed = !!file && !busy && !!trouble;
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
      ui.textLine("file", { hint: "File or https://…", press: web ? ui.again() : ui.file("file") }),
      ...typed && holdsKey(file) ? [ui.fixed(width, 26, warning)] : [],
      ui.number("every"),
    ];
  },

  description: "The text of a file or a web address, always up to date",
  tags: ["web", "file", "read", "open", "http", "rss", "json", "https", "url", "address", "api", "download", "weather", "import", "fetch", "csv", "xml", "feed", "data", "web client", "internet"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4.6 12.2a3.3 3.3 0 0 1 .2-6.6 4.4 4.4 0 0 1 8.5.9 2.9 2.9 0 0 1 .4 5.7"/><path d="M9 8.4v7m-2.6-2.6L9 15.4l2.6-2.6"/>
  </svg>`,
  accent: "#9bd3a6",
});
