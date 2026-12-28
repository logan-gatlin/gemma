import { array, color, input, node, number, typeOf, union, type Color, type Gappy, type Kind } from "@gemma/core";
import { clamp, itemOf, kindsOf, plural } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { host, send, sendTo } from "./network.ts";

const width = 264, height = 112, edge = 10, left = 24, foot = 22;
const port = 6454, most = 512, pace = 25, again = 800;

type Levels = Gappy<readonly (number | Color | readonly number[])[]>;
const isColored = () => {
  const lists = kindsOf(itemOf(typeOf("levels") as Kind | undefined)).filter(({ items }) => items);
  return lists.length > 0 && lists.every(({ name }) => name === "color");
};
const channelsOf = (levels: Levels, colored: boolean) => !colored ? levels.flat() : levels.flatMap(level => {
  if (typeof level === "number") return level;
  if (!level) return [0, 0, 0];
  const [red, green, blue, opacity] = level as Color;
  return [red * opacity, green * opacity, blue * opacity];
});

function packets(levels: readonly number[], room: number, universe: number, sequence: number) {
  return Array.from({ length: Math.ceil(levels.length / room) }, (_, i) => {
    const some = levels.slice(i * room, (i + 1) * room), size = some.length + some.length % 2;
    const packet = Buffer.alloc(18 + size);
    packet.write("Art-Net\0", "latin1");
    packet.writeUInt16LE(0x5000, 8);
    packet.writeUInt16BE(14, 10);
    packet[12] = sequence;
    packet.writeUInt16LE(universe + i, 14);
    packet.writeUInt16BE(size, 16);
    some.forEach((level, k) => { packet[18 + k] = Math.round(255 * clamp(level ?? 0)); });
    return packet;
  });
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 2.5h7l1 5h-9zM6 10.5 4.5 15M9 10.5V16m3-5.5 1.5 4.5"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Lights", description: "Set stage lights and lamps over the network",
  tags: ["art-net", "artnet", "lighting", "dmx", "stage", "lamp", "led", "strip", "dimmer", "fixture", "universe", "output"],
  inputs: {
    levels: input(array(union(number(), color(), array(number()))), null, "How bright each channel is, from 0 to 1, or a color for three channels in a row."),
    sendTo: host("The network address of the lamp or its control box."),
    universe: input(number({ min: 0, max: 32767, step: 1 }), 0, "Which group of 512 channels to set, counted from 0."),
  },
  outputs: {},
  execute({ levels, sendTo: host, universe }, last) {
    if (levels === null || host === null || universe === null) return { error: null, pending: true };
    const now = performance.now(), elapsed = now - (last.then ?? -again);
    const pending = last.pending || levels !== last.levels || host !== last.sendTo || universe !== last.universe;
    if (elapsed < (pending ? pace : again)) return { pending };
    const sequence = (last.sequence ?? 0) % 255 + 1;
    const colored = isColored(), room = colored ? most - most % 3 : most;
    const frames = packets(channelsOf(levels, colored).map(level => level ?? 0), room, Math.floor(universe), sequence);
    return { error: send(host, port, frames), then: now, sequence, pending: false };
  },
  display({ levels, sendTo: host }) {
    const colored = isColored(), triple = colored && !!levels?.every(level => typeof level !== "number"), values = levels ? channelsOf(levels, colored) : [], count = values.length;
    const board = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!count) return void p.show(null, 0, 0, width, height);
      const across = width - left - edge, columns = Math.min(count, across), tall = height - edge - foot;
      const step = across / Math.max(columns, 12), wide = step > 4 ? step - 2 : step;
      for (let i = 0; i < columns; i++) {
        let level = 0;
        for (let j = Math.floor(i * count / columns); j < Math.floor((i + 1) * count / columns); j++) level = Math.max(level, values[j] ?? 0);
        const x = left + i * step, size = tall * clamp(level);
        if (step > 4) p.rect(x, edge, wide, tall, { radius: 1.5, fill: "faint", opacity: 0.2 });
        if (size) p.rect(x, edge + tall - size, wide, size, { radius: Math.min(1.5, size / 2), fill: triple && columns === count ? "xyz"[i % 3] : "hand" });
      }
      for (const level of [0, 1]) p.show(level, 4, edge + tall * (1 - level) - 8, 16, 16, { color: "quiet", size: 11 });
      p.show(plural(count, "channel"), left, height - foot, across, foot, { color: "quiet", size: 12, align: "start" });
    });
    return plate(board.ports({ input: "levels" }), sendTo(host), field("universe"));
  },
});
