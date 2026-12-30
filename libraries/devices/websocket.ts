import { all, gp, read, write } from "@gemma/core";
import { mediaIn, plugged, plural, sendLamp, soon, string } from "@gemma/core/internal.ts";
import { canvas, plate, travel, words } from "@gemma/ui";
import { Changes } from "./arrivals.ts";
import { addressOf, unveiled, veiled } from "./web-address.ts";

const glow = 150, width = 244, row = 44, cord = 76, glass = 2 * row + cord, strip = 34, height = glass + 13 + strip;
const line = row + cord / 2, socket = width - 74, tip = 14, open = 84;

const plain = (_: string, value: unknown) => ArrayBuffer.isView(value) ? Array.from(value as Uint8Array) : value;
function written(message: unknown) {
  if (message == null || message === "") return null;
  if (typeof message === "string") return message;
  const medium = mediaIn(message);
  if (medium && medium !== "points") throw "Only texts, numbers and records can be sent";
  return JSON.stringify(message, plain);
}

const troubles = [[/^More came/, "Too much came"], [/too slowly$/, "Too much was sent"]] as const;
const utf8 = new TextDecoder("utf-8", { fatal: true });
function textOf(part: string | Uint8Array) {
  if (typeof part === "string") return part;
  try { return utf8.decode(part); } catch { return null; }
}

function heard(address: `wss://${string}`) {
  try {
    const came = read(address);
    const texts = (came ?? []).map(textOf), last = came?.at(-1);
    return { connected: came !== null, lost: null, came: texts.filter(text => text !== null), news: last === undefined ? undefined : texts.at(-1) === null ? plural(last.length, "byte") + ", not text" : null };
  } catch (error) {
    return { connected: false, lost: troubles.find(([sign]) => sign.test(String(error)))?.[1] ?? "Nobody answers", came: [], news: undefined };
  }
}

interface Socket {
  message: string | null;
  connected: boolean;
  lost: string | null;
  odd: string | null;
  to: string;
  said: string | null;
  until: number;
}

type Row<T> = {
  /** What to send when it changes and after each new connection, as JSON unless it is a text. */
  message?: T | null;
  /** Where the other program listens, such as wss://example.com/chat. */
  address: string | null;
};

type Result = {
  /** The newest text message of this connection. */
  message: string | null;
  /** On while the other program is there. */
  connected: boolean | null;
  /** Every text message since the last picture, in order. */
  arrived: readonly (string | null)[] | null;
};

export default class Websocket<T = unknown> {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 6h13m-3-3 3 3M16 12H3m3-3-3 3 3 3"/>
    </svg>`,
    accent: "#ffb45c",
    name: "WebSocket",
    description: "Talk with a chat, a home automation or another program over the network",
    tags: ["ws", "wss", "network", "message", "chat", "json", "obs", "home assistant", "twitch", "stream", "live", "server", "api", "send", "receive", "internet", "web", "socket", "input", "output"],
  };
  message?: T;
  address = "";
  protected sockets: Socket[] = [];

  execute(given: readonly Row<T>[]): Result[] {
    this.sockets.length = given.length;
    const changes = new Changes();
    const rows = given.map(({ message, address: input }, i) => {
      const address = input === null ? null : addressOf(input);
      if (!address) {
        delete this.sockets[i];
        return { message: null, connected: false, arrived: [] };
      }
      const before = this.sockets[i]?.to === address ? this.sockets[i] : undefined;
      const { connected, lost, came, news } = heard(address), text = written(message), stays = connected && before?.connected;
      let said = stays ? before.said : null;
      if (stays && text !== said && (text === null || write(address + (address.includes("?") ? "&" : "?") + "append", text))) said = text;
      const old = !connected || stays ? before : undefined, odd = news === undefined ? old?.odd ?? null : news;
      const until = news !== undefined ? performance.now() + glow : before?.until ?? 0, lit = until > 0 && performance.now() < until;
      if (lit || connected && !stays) soon();
      came.forEach((message, at) => changes.add(at, i, { message }));
      const received = came.at(-1) ?? old?.message ?? null;
      this.sockets[i] = { message: received, connected, lost, odd, to: address, said, until: lit ? until : 0 };
      return { message: received, arrived: came, connected };
    });
    return changes.send(rows, "message");
  }

  display({ message, address }: Row<T>) {
    const { message: latest, connected, lost, odd, said, until } = this.sockets[all().index] ?? {};
    const wired = plugged("address"), shown = veiled(address ?? "");
    const apart = travel("apart", connected ? 0 : open), plug = socket - apart, ink = connected ? "cable" : "faint";
    const face = canvas(width, height, p => {
      p.rect(0, 0, width, glass, "glass");
      const show = (text: string | null | undefined, y: number, room: number, look: { readonly align: "start" | "end"; readonly color: string }) =>
        p.show(text == null ? null : text.slice(0, 200).toWellFormed(), 12, y, room, row - 8, { size: text != null && text.length > 24 ? 13 : 18, ...look });
      show(said ?? (message == null || message === "" ? null : words(message)), 5, width - 48, { align: "start", color: "hand" });
      show(latest, row + cord + 3, width - 24, { align: "end", color: "cable" });
      p.path(`M6 ${row + cord - 8}C28 ${row + cord - 8} ${plug - 76} ${line} ${plug - 48} ${line}`, { stroke: ink, width: 5 });
      p.path(`M${socket + 46} ${line}C${socket + 62} ${line} ${width - 22} ${row + 8} ${width - 6} ${row + 8}`, { stroke: ink, width: 5 });
      p.path(`M${plug} ${line - 19}V${line + 19}H${plug - 12}C${plug - 28} ${line + 19} ${plug - 28} ${line + 7} ${plug - 38} ${line + 6}H${plug - 50}V${line - 6}H${plug - 38}C${plug - 28} ${line - 7} ${plug - 28} ${line - 19} ${plug - 12} ${line - 19}Z`, { fill: "steel" });
      p.path(`M${socket} ${line - 21}V${line + 21}H${socket + 16}C${socket + 32} ${line + 21} ${socket + 30} ${line + 7} ${socket + 38} ${line + 6}H${socket + 50}V${line - 6}H${socket + 38}C${socket + 30} ${line - 7} ${socket + 32} ${line - 21} ${socket + 16} ${line - 21}Z`, { fill: "steel" });
      for (const y of [-9, 9]) p.rect(socket, line + y - 4, tip + 2, 8, { fill: "hole", radius: 2 });
      for (const y of [-9, 9]) p.rect(plug, line + y - 2.5, tip, 5, { fill: "brass", radius: 1.5 });
      const note = connected ? odd : apart > open - 6 ? lost : null;
      if (note) p.show(note, socket - open / 2 - 70, line + 22, 140, 18, { size: 12, color: "hand" });
      p.show(shown, 0, height - strip, width - 30, strip, wired ? { fill: "glass", color: "cable", align: "start", type: string() } : {
        fill: "paper", align: "start", type: string({ hint: "wss://…" }), onPress: ({ value }) => ({ address: unveiled(value as string, address ?? "") }),
      });
      p.show(!!until, width - 22, height - strip, 22, strip, { color: "cable" });
    });
    return plate(gp.div().relative().size(width, height).children([face, sendLamp().absolute().left(width - 32).top(8)])
      .ports({ input: "message", at: row / 2 / height }).ports({ input: "address", at: (height - strip / 2) / height })
      .ports({ output: "connected", at: line / height }).ports({ output: "message", at: (row * 1.5 + cord) / height }).ports({ output: "arrived", at: (height - strip / 2) / height }));
  }
}
