import { address, any, array, choice, input, node, number, optional, output, read, setting, string, struct, union, write } from "@gemma/core";
import { equalValues, networks, plural, soon } from "@gemma/core/internal.ts";
import { canvas, field, plate, row } from "@gemma/ui";
import { ports } from "./network.ts";

interface Reply { readonly id: number; readonly value: unknown }
const width = 308, height = 106, slots = 12, line = 30;
const simple = new URL("./message.html", import.meta.url).href;
const loopback = "127.0.0.1";
const reply = (item: unknown): item is Reply => !!item && typeof item === "object" && "id" in item && Number.isSafeInteger(item.id) && Number(item.id) > 0 && "value" in item;

export default node({
  name: "Web Server",
  description: "Share a page or folder on the local network and exchange messages with visitors",
  tags: ["server", "browser", "local", "http", "websocket", "wifi", "lan", "host", "html", "remote", "phone", "audience", "poll", "vote", "interactive"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="2" width="14" height="5" rx="1.5"/><rect x="2" y="10" width="14" height="5" rx="1.5"/><path d="M5 4.5h.2M5 12.5h.2M10 4.5h3m-3 8h3"/>
  </svg>`,
  settings: {
    port: setting(number({ ...ports, step: 1 }), 8080),
    address: setting(string(), ""),
    serve: setting(choice("Page", "Folder"), "Page"),
    page: setting(address(".html"), ""),
    folder: setting(address("/"), "", "Serve the folder’s index.html and its other visible files."),
    bank: setting(number({ min: 0, step: 1 }), 0),
  },
  inputs: {
    broadcast: input(optional(union(any(), array(any()))), null, "Send a value to everyone, including future visitors."),
    replies: input(optional(array(any())), null, "Send a list of { id, value } replies to individual visitors."),
  },
  outputs: {
    visitors: output(array(struct({ id: number(), value: any() })), "Each connected visitor’s id and the last value they sent."),
    link: output(string(), "The local address to open in a browser or connect to QR Code."),
  },
  execute({ serve, page, folder, port, address, broadcast, replies }, last) {
    const server = `server:${address ? address + ":" : ""}${port}` as const, ways = networks(port);
    const shut = (address ? ways?.find(way => way.address === address) : ways?.[0])?.shut;
    let error = shut ? `The firewall holds back port ${port}` : null;
    const path = serve === "Page" ? page || simple : folder;
    const door = path ? read(`${server}?${path}`) : null, link = door?.link ?? null;
    const visitors = door?.visitors.map(({ id, value }) => ({ id, value })) ?? [];
    const lit: Record<number, number> = {}, before = last.lit as typeof lit | undefined;
    for (const { id, sent } of door?.visitors ?? []) {
      const until = sent.length ? performance.now() + 180 : before?.[id];
      if (until && until > performance.now()) lit[id] = until;
    }
    if (Object.keys(lit).length) soon();
    if (door && broadcast != null) write(server, broadcast);
    const sent = replies?.every(reply) ? replies.map(({ id, value }) => ({ id, value })) : [];
    if (replies?.length && !sent.length) error = "Each reply needs a positive visitor id and a value";
    if (door && sent.length) {
      const before = Map.groupBy(last.sent as Reply[] ?? [], item => item.id);
      for (const [id, list] of Map.groupBy(sent, item => item.id)) {
        if (!equalValues(before.get(id), list)) for (const { value } of list) write(`${server}/${id}`, value);
      }
    }
    return { visitors, link, ways, lit, sent, error };
  },
  display({ address, bank, serve }, last) {
    const { link, visitors = [] } = last;
    const ways = (last.ways ?? []) as NonNullable<ReturnType<typeof networks>>;
    const options = new Map([["All networks", ""], ["This computer", loopback]]);
    for (const way of ways) options.set(ways.some(other => other !== way && other.name === way.name) ? way.address : way.name, way.address);
    if (address && ![...options.values()].includes(address)) options.set(address, address);
    const selected = [...options.keys()].find(name => options.get(name) === address);
    const lit = last.lit as Record<number, number> | undefined, count = visitors?.length ?? 0;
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
            p.rect(x - 16, 4, 32, 26, { fill: "key", radius: 4, onPress: { bank: page + d } });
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
      field("port"),
      canvas(width, 34, p => p.show(selected, 0, 0, width, 34, {
        type: choice(...options.keys()), onPress: { address: ({ value }) => options.get(String(value)) },
      })),
      row(field("serve", { label: "" }).width(114), serve === "Page"
        ? field("page", { label: "", hint: "Send a message" }).width(187)
        : field("folder", { label: "", hint: "Choose a folder" }).width(187)),
    );
  },
});
