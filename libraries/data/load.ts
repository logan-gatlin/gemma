import { signal, read, keep, type Address, type Seconds } from "@gemma/core";
import { busy, plugged, exampleTime, filePicker, report, reported, response, warn } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { spreadsheet } from "./workbook.ts";
import { page, width } from "./page.ts";
import { decode, holdsKey, isAddress, shortAddress } from "./texts.ts";

interface Status { readonly at: number; readonly now: number; readonly trouble: string | null }
interface Saved { readonly at: number; readonly text: string }

async function sheet(bytes: Uint8Array, stop: AbortSignal) {
  if (!Reflect.has(globalThis, Symbol.for("gemma.program"))) return spreadsheet(bytes);
  stop.throwIfAborted();
  const connect: (url: URL) => Worker = Reflect.get(globalThis, Symbol.for("gemma.connect"));
  const reader = connect(new URL("./read-workbook.ts", import.meta.url));
  const abort = () => reader.terminate();
  stop.addEventListener("abort", abort, { once: true });
  try {
    return await new Promise<string>((resolve, reject) => {
      reader.onmessage = ({ data }) => data.error ? reject(data.error) : resolve(data.text);
      reader.addEventListener("error", event => reject(event.message));
      reader.addEventListener("close", () => reject("Reading the workbook stopped."));
      reader.postMessage(bytes);
    });
  } finally {
    stop.removeEventListener("abort", abort);
    reader.terminate();
  }
}

function clock(at: number, now: number) {
  const [day, today] = [new Date(at), new Date(now)], two = (n: number) => String(n).padStart(2, "0");
  const time = `${two(day.getHours())}:${two(day.getMinutes())}`;
  return day.toDateString() === today.toDateString() ? time : `${day.toLocaleString("en", { month: "short" })} ${day.getDate()}, ${time}`;
}

type Row = {
  /** The path of a file or a web address. */
  file: Address<"text/*">;
  /** How long until a web address is asked again, in seconds. */
  every: Seconds<1>;
};

type Result = {
  /** The whole text found there. */
  text: string;
};

export default class Load {
  static meta = {
    name: "Load",
    description: "The text of a file or a web address, always up to date",
    tags: ["web", "file", "read", "open", "http", "rss", "json", "https", "url", "address", "api", "download", "weather", "import", "fetch", "csv", "xml", "feed", "data", "web client", "internet"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M4.6 12.2a3.3 3.3 0 0 1 .2-6.6 4.4 4.4 0 0 1 8.5.9 2.9 2.9 0 0 1 .4 5.7"/><path d="M9 8.4v7m-2.6-2.6L9 15.4l2.6-2.6"/>
    </svg>`,
    accent: "#9bd3a6",
  };
  file: Address<"text/*"> = "";
  every: Seconds<1> = 600;

  async execute({ file, every }: Row): Promise<Result | undefined> {
    const now = exampleTime() ?? Date.now();
    report({});
    const stop = signal();
    if (!file) return;
    const web = isAddress(file), key = "Text from " + file;
    if (web) response(every);
    let saved: Saved | null = null, trouble: string | null = null;
    try {
      const bytes = read(file);
      if (!bytes) return;
      const { charset, issue } = response();
      trouble = issue ?? null;
      if (!trouble) {
        const excel = bytes[0] === 80 && bytes[1] === 75 && bytes[2] === 3 && bytes[3] === 4;
        saved = { text: excel ? await sheet(bytes, stop) : decode(bytes, charset), at: now };
        if (excel) warn("Loaded the first sheet as tab-separated values, without styles or formulas.");
        if (web) keep(key, saved);
      }
    } catch (error) {
      trouble = String(error);
    }
    if (!saved && web) saved = keep<Saved>(key);
    report({ status: { at: saved?.at ?? 0, now, trouble } });
    if (!saved) throw trouble;
    if (trouble) warn(`The text of ${shortAddress(file)} is from ${clock(saved.at, now)}. ${trouble}`);
    return { text: saved.text };
  }

  display({ file }: Partial<Row>, output?: Result) {
    const text = output?.text;
    const status = reported().status as Status | undefined;
    const { at = 0, now = 0, trouble } = status ?? {}, since = trouble ? now : null;
    const path = file?.trim() ?? "", web = isAddress(path), wired = plugged("file"), waiting = busy();
    const failed = path && !waiting && trouble, old = failed && text != null;
    const paper = page(text ?? "", { rows: 5 }, (p, y) => {
      if (!path) return;
      const color = waiting ? "hand" : failed ? "fault" : "cable";
      p.show(waiting || !!failed || text != null, 6, y, 22, 31, { color });
      const watch = width - 20, moment = old || !failed ? at : since, saved = moment ? new Date(moment) : null;
      const time = old ? "from " + clock(at, now) : failed && since ? "since " + clock(since, now) : at ? clock(at, now) : "";
      if (old) p.show(trouble, 30, y + 1, width - 41, 16, { align: "start", color, size: 12 });
      const hour = saved && (saved.getHours() + saved.getMinutes() / 60) * Math.PI / 6, minute = saved && saved.getMinutes() * Math.PI / 30;
      if (hour !== null && minute !== null) {
        p.circle(watch, y + 15.5, 8.5, { fill: "#f4efe0", stroke: "quiet", width: 1.5 });
        p.path([hour, minute].map((turn, i) => `M${watch} ${y + 15.5}l${(4 + 2 * i) * Math.sin(turn)} ${-(4 + 2 * i) * Math.cos(turn)}`).join(""), { stroke: "#1b2224", width: 1.5 });
      }
      p.show(time, 30, old ? y + 15 : y, watch - 43, old ? 15 : 31, { align: "end", color, size: 13 });
    });
    const warning = !wired && holdsKey(path) && canvas(width, 28, p => {
      p.rect(0, 0, width, 28, "glass");
      p.show("This key gets saved with the project", 0, 0, width, 28, { color: "hand", size: 13 });
    });
    const face = plate(paper.ports({ output: "text", at: 0.38 }), field("file", filePicker({ hint: "File or https://…", refresh: web })),
      warning, (wired || web) && field("every"));
    return wired || web ? face : face.hide("every");
  }
}
