import type { Office } from "../../../../src/types.ts";
import type { Outside } from "./api.js";

type Answer = Response | Promise<Response>;
type Route = (request: Request) => Answer;
interface Server { port: number; routes?: Record<string, Response | Route | { GET: Route }>; fetch?: Route }
type Receive = (message: { open?: string; text?: boolean; finish?: boolean; film?: number }, bytes?: Uint8Array) => void;
type Program = (tell: (line: object) => void) => Receive;
type Message = [number, string[]];
import { Bun } from "../../../../page/shims.js";
import { brief } from "./trace.js";

const decoder = new TextDecoder();

function boxes(bytes: Uint8Array, from = 0, to = bytes.length) {
  const found: Record<string, [number, number][]> = {}, view = new DataView(bytes.buffer, bytes.byteOffset);
  for (let at = from; at + 8 <= to;) {
    const size = view.getUint32(at), name = decoder.decode(bytes.subarray(at + 4, at + 8));
    (found[name] ??= []).push([at + 8, at + size]);
    if (size < 8) break;
    at += size;
  }
  return found;
}
function filmed(bytes: Uint8Array) {
  const view = new DataView(bytes.buffer, bytes.byteOffset), [moov] = boxes(bytes).moov, { mvhd: [[head]], trak } = boxes(bytes, ...moov), late = view.getUint8(head) ? 20 : 12;
  const seconds = (late === 20 ? Number(view.getBigUint64(head + 24)) : view.getUint32(head + 16)) / view.getUint32(head + late);
  const [width, height, upright] = trak.map(track => boxes(bytes, ...track).tkhd[0][1]).map(end => [end - 8, end - 4, end - 44].map(at => view.getInt32(at) / 65536)).find(([wide]) => wide)!;
  return { seconds, width, height, aspect: 1, turn: upright ? 0 : 1 };
}

export function outside(asset: (url: string) => ArrayBuffer | null) {
  const pages = new Map<string, () => Promise<string>>(), files = new Map<string, string>(), driven = new Map<string, string>(), controls: string[] = [];
  const programs: Record<string, Program> = {
    save(tell) {
      let path: string, words = "";
      return ({ open, text, finish }, bytes) => {
        if (open) path = open;
        if (text) words += decoder.decode(bytes);
        if (finish === undefined) return;
        if (!words) return tell({ error: "This page has no pictures and sounds to save." });
        const [, name, ending] = /^(.*?)(\.[^./]*)?$/.exec(path)!;
        for (let i = 2; files.has(path); i++) path = `${name} ${i}${ending ?? ""}`;
        files.set(path, words);
        tell({ saved: path });
      };
    },
    film: tell => ({ film, open }) => {
      if (!open) return;
      const bytes = asset(open);
      tell({ film, ...bytes ? { size: 0, slots: 0, facts: filmed(new Uint8Array(bytes)) } : { error: "There is no such file" } });
    },
  };
  return {
    pages, inputs: new Map<string, unknown>(), controls,
    office(): Office {
      const talks = new Map<number, Receive>(), news: (readonly unknown[])[] = [];
      return {
        has: name => Object.hasOwn(programs, name),
        post(order: string, id: number, first: string | string[], bytes?: Uint8Array) {
          if (order === "open") talks.set(id, programs[first[0]](line => news.push([id, [JSON.stringify(line)]] satisfies Message)));
          else if (order === "tell") talks.get(id)!(JSON.parse(String(first)), bytes);
          else talks.delete(id);
        },
        news: <News extends readonly unknown[]>() => news.splice(0) as News[],
        pause() {},
      };
    },
    Bun: Object.assign(Object.create(Bun), {
      isMainThread: false,
      serve({ port, routes = {}, fetch }: Server) {
        const url = `http://localhost:${port}`;
        if (pages.has(url)) throw new Error(`Failed to start server. Is port ${port} in use?`);
        pages.set(url, async () => {
          const route = routes["/"] ?? routes["/*"] ?? fetch, answer = await (typeof route === "function" ? route(new Request(url)) : route && "GET" in route ? route.GET(new Request(url)) : route);
          return answer?.clone().text() ?? "";
        });
        return { port, url: new URL(url), stop() { pages.delete(url); } };
      },
    }),
    hear({ watched, published }: { watched?: { controls: string[] }; published?: [string, unknown][] }) {
      if (watched) this.controls = watched.controls.filter(name => name === "mouse:" || name.startsWith("page:"));
      for (const [name, value] of published ?? []) {
        if (value === null) driven.delete("page:" + name);
        else driven.set("page:" + name, brief(value));
      }
    },
    told(): Outside {
      return { pages: [...pages.keys()], controls: this.controls, driven: [...driven], files: [...files] };
    },
  };
}
