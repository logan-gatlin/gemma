import { warn, type Color, type Gappy, type Kind, type Range, type Step } from "@gemma/core";
import { clamp, itemOf, kindsOf, plural, sendLights, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { lines, universe, universeField, type Protocol } from "./dmx.ts";
import { nowhere, sendTo } from "./network.ts";

const width = 264, height = 112, edge = 10, left = 24, foot = 22;
const most = 512;
const destination = (protocol: Protocol) => protocol === "sACN" ? "" : "127.0.0.1";
type Levels = Gappy<readonly (number | Color | readonly number[])[]>;
const isColored = () => {
  const lists = kindsOf(itemOf(typeOf<Kind>("levels"))).filter(({ items }) => items);
  return lists.length > 0 && lists.every(({ name }) => name === "color");
};
const depths = ["8 bit", "16 bit", "Fine first"] as const;
type Depth = typeof depths[number];
const tints: Record<string, string> = { R: "x", G: "y", B: "z", W: "#ffffff" };
const wiring = (order: string) => /^[RGBW]{3,4}$/.test(order) && new Set(order).size === order.length && [..."RGB"].every(letter => order.includes(letter)) ? order : "RGB";

function pack(levels: Levels, order: string, depth: Depth) {
  const colored = isColored(), bytes: number[] = [], starts = [0], size = depth === "8 bit" ? 1 : 2;
  const wires = [...wiring(order)], white = wires.includes("W");
  const room = (slots: number) => {
    if (bytes.length - starts[starts.length - 1] + slots * size > most) starts.push(bytes.length);
  };
  const channel = (level: number) => {
    const value = Math.round((size === 1 ? 255 : 65535) * clamp(level));
    if (size === 1) bytes.push(value);
    else if (depth === "Fine first") bytes.push(value & 255, value >> 8);
    else bytes.push(value >> 8, value & 255);
  };
  for (const level of levels) {
    if (typeof level === "number") {
      room(1);
      channel(level);
    } else if (colored) {
      room(wires.length);
      const [red, green, blue, opacity] = level as Color ?? [0, 0, 0, 0];
      const w = white ? Math.min(red, green, blue) : 0;
      const values: Record<string, number> = { R: red - w, G: green - w, B: blue - w, W: w };
      for (const wire of wires) channel(values[wire] * opacity);
    } else {
      for (const value of level ?? [0]) {
        room(1);
        channel(value ?? 0);
      }
    }
  }
  const colors = colored && levels.every(level => typeof level !== "number") ? wires.flatMap(wire => Array<string>(size).fill(tints[wire])) : [];
  return { bytes, starts, colors, colored };
}

function shown(index: number, { bytes, starts }: ReturnType<typeof pack>, protocol: Protocol, host: string, universe: number) {
  const { last, port } = lines[protocol];
  if (universe + starts.length - 1 > last) return `The last universe is ${last}`;
  const data = Uint8Array.from(bytes);
  sendLights(index, [Buffer.from(JSON.stringify({ protocol, host, port, universe })), ...starts.map((start, i) => data.subarray(start, starts[i + 1]))]);
  return null;
}

function strip(order: string) {
  const white = order.includes("W"), pitch = (width - 64) / order.length;
  return canvas(width, 34, p => {
    [...order].forEach((letter, i) => {
      const x = i * pitch;
      p.rect(x, 0, pitch - 3, 34, { fill: "handle", radius: 4, cursor: "grab", onDrag: ({ dx }) => {
        const next = [...order];
        next.splice(i, 1);
        next.splice(clamp(i + Math.round(dx / pitch), 0, next.length), 0, letter);
        return { order: next.join("") };
      } }, () => {
        p.show(letter, x, 0, pitch - 3, 30, { size: 15 });
        p.rect(x + 6, 26, pitch - 15, 3, { fill: tints[letter], radius: 1 });
      });
    });
    p.show(white ? "− W" : "+ W", width - 61, 0, 61, 34, { fill: white ? "down" : "key", onPress: { order: white ? order.replace("W", "") : order + "W" } });
  });
}

type Row = {
  /** Levels from 0 to 1 in channel order, or colors for RGB or RGBW lamps. */
  levels: readonly (number | Color | readonly (number | null)[] | null)[] | null;
  /** The network address of the receiver, or blank for sACN multicast. */
  sendTo?: string | null;
  /** Which group of 512 channels, counted from 0 for Art-Net or 1 for sACN. */
  universe?: Range<0, 63999> & Step<1> | null;
};

export default class Lights {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.5 2.5h7l1 5h-9zM6 10.5 4.5 15M9 10.5V16m3-5.5 1.5 4.5"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Lights",
    description: "Set stage lights and lamps over the network",
    tags: ["art-net", "artnet", "sacn", "e1.31", "e131", "streaming acn", "multicast", "lighting", "dmx", "stage", "lamp", "led", "strip", "dimmer", "fixture", "universe", "output", "rgbw", "grb", "16 bit", "pixel mapping"],
  };
  protocol: "Art-Net" | "sACN" = "Art-Net";
  universe?: number;
  sendTo?: string;
  depth: Depth = "8 bit";
  order = "RGB";
  streams = 0;

  execute(given: readonly Row[]) {
    for (let i = given.length; i < this.streams; i++) sendLights(i, null);
    this.streams = given.length;
    const { protocol, order, depth } = this;
    return given.map(({ levels, sendTo: host = destination(protocol), universe: value }, i) => {
      const data = pack(levels ?? [], order, depth), to = host?.trim();
      const error = !data.bytes.length || to === undefined || value === null ? null
        : !to && protocol === "Art-Net" ? nowhere : shown(i, data, protocol, to, universe(protocol, value));
      if (error !== null || !data.bytes.length || to === undefined || value === null) sendLights(i, null);
      if (error) warn(error);
      return {};
    });
  }

  display({ levels, sendTo: host }: Row) {
    const { order, depth } = this;
    const { bytes, colors, colored } = pack(levels ?? [], order, depth), count = bytes.length;
    const board = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!count) return void p.show(null, 0, 0, width, height);
      const across = width - left - edge, columns = Math.min(count, across), tall = height - edge - foot;
      const step = across / Math.max(columns, 12), wide = step > 4 ? step - 2 : step;
      for (let i = 0; i < columns; i++) {
        let level = 0;
        for (let j = Math.floor(i * count / columns); j < Math.floor((i + 1) * count / columns); j++) level = Math.max(level, bytes[j]);
        const x = left + i * step, size = tall * level / 255;
        if (step > 4) p.rect(x, edge, wide, tall, { radius: 1.5, fill: "faint", opacity: 0.2 });
        if (size) p.rect(x, edge + tall - size, wide, size, { radius: Math.min(1.5, size / 2), fill: colors.length && columns === count ? colors[i % colors.length] : "hand" });
      }
      for (const level of [0, 1]) p.show(level, 4, edge + tall * (1 - level) - 8, 16, 16, { color: "quiet", size: 11 });
      p.show(plural(count, "channel"), left, height - foot, across, foot, { color: "quiet", size: 12, align: "start" });
    });
    return plate(board.ports({ input: "levels" }), colored && strip(wiring(order)), field("depth", { label: "" }),
      field("protocol", { label: "" }), sendTo(host, this.protocol === "sACN" ? "Multicast" : undefined, destination(this.protocol)), universeField(this.protocol));
  }
}
