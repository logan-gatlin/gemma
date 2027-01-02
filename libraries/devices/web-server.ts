import { read, warn, write, type Address, type Range, type Step } from "@gemma/core";
import { internal, choice, equalValues, networks, plural, soon } from "@gemma/core/internal.ts";
import { canvas, field, plate, row } from "@gemma/ui";
import { ports } from "./network.ts";

interface Reply { readonly id: number; readonly value: unknown }
const width = 308, height = 106, slots = 12, line = 30;
const simple = new URL("./message.html", import.meta.url).href;
const loopback = "127.0.0.1";

type Row<T> = {
  /** Send a value to everyone, including future visitors. */
  broadcast?: T;
  /** Send a list of { id, value } replies to individual visitors. */
  replies?: readonly Reply[];
};

type Result = {
  /** Each connected visitor’s id and the last value they sent. */
  visitors: readonly Reply[];
  /** The local address to open in a browser or connect to QR Code. */
  link: string | undefined;
};

export default class WebServer<T = unknown> {
  static [internal] = { access: "network" };
  static meta = {
    name: "Web Server",
    description: "Share a page or folder on the local network and exchange messages with visitors",
    tags: ["server", "browser", "local", "http", "websocket", "wifi", "lan", "host", "html", "remote", "phone", "audience", "poll", "vote", "interactive"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <rect x="2" y="2" width="14" height="5" rx="1.5"/><rect x="2" y="10" width="14" height="5" rx="1.5"/><path d="M5 4.5h.2M5 12.5h.2M10 4.5h3m-3 8h3"/>
    </svg>`,
  };
  serve: "Page" | "Folder" = "Page";
  page: Address<".html"> = "";
  folder: Address<"/"> = "";
  port: Range<1, 65535> & Step<1> = 8080;
  broadcast?: T;
  replies?: readonly Reply[];
  address = "";
  bank: Range<0> & Step<1> = 0;
  serving = "";
  ways: ReturnType<typeof networks> = [];
  private lit: Record<number, number> = {};
  private sent = new Map<number, Reply[]>();

  execute({ broadcast, replies = [] }: Row<T>): Result {
    const { address, port } = this;
    const path = this.serve === "Page" ? this.page || simple : this.folder;
    const server = `server:${address ? address + ":" : ""}${port}` as const;
    const serving = path ? `${server}?${path}` as const : "";
    if (this.serving !== serving) {
      this.sent.clear();
      this.lit = {};
      this.serving = serving;
    }
    const ways = this.ways = networks(port);
    const shut = (address ? ways?.find(way => way.address === address) : ways?.[0])?.shut;
    const door = serving ? read(serving) : undefined, link = door?.link ?? undefined;
    const visitors = door?.visitors.map(({ id, value }) => ({ id, value })) ?? [];
    const lit: Record<number, number> = {}, now = performance.now();
    for (const { id, sent } of door?.visitors ?? []) {
      const until = sent.length ? now + 180 : this.lit[id];
      if (until > now) lit[id] = until;
    }
    this.lit = lit;
    if (Object.keys(lit).length) soon();
    if (door && broadcast !== undefined) write(server, broadcast);
    const valid = replies.every(({ id }) => Number.isSafeInteger(id) && id > 0);
    const sent = Map.groupBy(valid ? replies : [], item => item.id);
    if (!valid) warn("Each reply needs a positive visitor id and a value");
    else if (shut) warn(`The firewall holds back port ${port}`);
    if (door) for (const [id, list] of sent) {
      if (!equalValues(this.sent.get(id), list)) for (const { value } of list) write(`${server}/${id}`, value);
    }
    this.sent = sent;
    return { visitors, link };
  }

  display(_: Partial<Row<T>>, result?: Result) {
    const { bank, serve, address: network } = this, { link, visitors } = result ?? {};
    const ways = this.ways ?? [];
    const options = new Map([["All networks", ""], ["This computer", loopback]]);
    for (const way of ways) options.set(ways.some(other => other !== way && other.name === way.name) ? way.address : way.name, way.address);
    if (network && ![...options.values()].includes(network)) options.set(network, network);
    const selected = [...options.keys()].find(name => options.get(name) === network);
    const lit = this.lit, count = visitors?.length ?? 0;
    const pages = Math.ceil(count / slots), page = Math.min(bank, Math.max(0, pages - 1));
    return plate(
      canvas(width, height, p => {
        p.rect(0, 0, width, height, "glass");
        p.circle(16, 17, 4, { fill: link ? "cable" : "hole", glow: link ? 2 : 0 });
        p.show(link ? plural(count, "visitor") : "Offline", 28, 3, 160, 28, { align: "start", color: link ? "bright" : "quiet", size: 14 });
        if (pages > 1) {
          p.show(`${page + 1} / ${pages}`, width - 103, 3, 64, 28, { size: 12, color: "quiet" });
          for (const d of [-1, 1]) if (page + d >= 0 && page + d < pages) {
            const x = width - 71 + 48 * d;
            p.rect(x - 16, 4, 32, 26, { fill: "key", radius: 4, onPress: () => { this.bank = page + d; } });
            p.path(`M${x - 2 * d} 12l${5 * d} 5l${-5 * d} 5`, { stroke: "bright", width: 1.6 });
          }
        }
        for (let i = 0; i < slots; i++) {
          const id = visitors?.[page * slots + i]?.id, x = 8 + 49 * (i % 6), y = 35 + 33 * Math.floor(i / 6);
          p.rect(x, y, 46, 29, { fill: "hole", radius: 4 });
          p.circle(x + 9, y + 14.5, 3, { fill: !id ? "glass" : lit?.[id] ? "hand" : "cable", glow: id && lit?.[id] ? 4 : 0 });
          if (id) p.show(id, x + 14, y, 30, 29, { size: 13, color: lit?.[id] ? "bright" : "quiet" });
        }
      }).ports({ input: "broadcast", at: 17 / height }).ports({ input: "replies", output: "visitors", at: 66 / height }),
      canvas(width, line, p => p.show(link, 0, 0, width, line, { fill: "glass", color: "cable", size: 16 })).ports({ output: "link" }),
      field("port", { ...ports, step: 1 }),
      canvas(width, 34, p => p.show(selected, 0, 0, width, 34, {
        type: choice(...options.keys()), onPress: ({ value }) => ({ address: options.get(String(value)) }),
      })),
      row(field("serve", { label: "" }).width(114), serve === "Page"
        ? field("page", { label: "", hint: "Send a message" }).width(187)
        : field("folder", { label: "", hint: "Choose a folder" }).width(187)),
    );
  }
}
