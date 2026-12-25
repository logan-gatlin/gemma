import { absent, Bun, cant } from "../../../../page/shims.js";

const encoder = new TextEncoder(), decoder = new TextDecoder();
const nowhere = () => Object.assign(new Error("wait"), { code: "EAGAIN" });

class Pipe {
  answers = [];
  letters = new Uint8Array();
  constructor(program) { this.hear = program(line => this.answers.push(...encoder.encode(JSON.stringify(line) + "\n"))); }
  write(bytes) {
    this.letters = Uint8Array.of(...this.letters, ...bytes);
    for (let end; (end = this.letters.indexOf(10)) >= 0;) {
      const order = JSON.parse(decoder.decode(this.letters.subarray(0, end))), size = order.text ?? order.sound?.size ?? 0;
      if (this.letters.length < end + 1 + size) return;
      this.hear(order, this.letters.slice(end + 1, end + 1 + size));
      this.letters = this.letters.slice(end + 1 + size);
    }
  }
  read(into) {
    if (!this.answers.length) throw nowhere();
    const part = this.answers.splice(0, into.length);
    into.set(part);
    return part.length;
  }
}

function boxes(bytes, from = 0, to = bytes.length) {
  const found = {}, view = new DataView(bytes.buffer, bytes.byteOffset);
  for (let at = from; at + 8 <= to;) {
    const size = view.getUint32(at), name = decoder.decode(bytes.subarray(at + 4, at + 8));
    (found[name] ??= []).push([at + 8, at + size]);
    if (size < 8) break;
    at += size;
  }
  return found;
}
function filmed(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset), [moov] = boxes(bytes).moov, { mvhd: [[head]], trak } = boxes(bytes, ...moov), late = view.getUint8(head) ? 20 : 12;
  const seconds = (late === 20 ? Number(view.getBigUint64(head + 24)) : view.getUint32(head + 16)) / view.getUint32(head + late);
  const [width, height, upright] = trak.map(track => boxes(bytes, ...track).tkhd[0][1]).map(end => [end - 8, end - 4, end - 44].map(at => view.getInt32(at) / 65536)).find(([wide]) => wide);
  return { seconds, width, height, aspect: 1, turn: upright ? 0 : 1 };
}

export function outside(asset) {
  const pages = new Map(), files = new Map(), driven = new Map();
  const programs = {
    save(tell) {
      let path, words = "";
      return ({ open, text, finish }, bytes) => {
        if (open) path = open;
        if (text) words += decoder.decode(bytes);
        if (finish === undefined) return;
        if (!words) return tell({ error: "This page has no pictures and sounds to save." });
        const [, name, ending] = /^(.*?)(\.[^./]*)?$/.exec(path);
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
    pages, files, driven, controls: new Set(), live: false, programs: { save: "save", film: "film" },
    Bun: Object.assign(Object.create(Bun), {
      isMainThread: false,
      spawn([name]) {
        const pipe = new Pipe(programs[name] ?? absent(cant.programs));
        return { stdio: [null, null, null, pipe], kill() {}, unref() {} };
      },
      serve({ port, routes = {}, fetch }) {
        const url = `http://localhost:${port}`;
        if (pages.has(url)) throw new Error(`Failed to start server. Is port ${port} in use?`);
        pages.set(url, async () => {
          const route = routes["/"] ?? routes["/*"] ?? fetch, answer = await (typeof route === "function" ? route(new Request(url)) : route?.GET?.(new Request(url)) ?? route);
          return answer?.clone().text() ?? "";
        });
        return { port, url: new URL(url), stop() { pages.delete(url); } };
      },
    }),
    told() {
      const { controls, live } = this;
      return { live, pages: [...pages.keys()], controls: [...controls], driven: [...driven], files: [...files] };
    },
  };
}
