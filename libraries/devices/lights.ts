import { array, choice, color, input, node, number, setting, typeOf, union, write, type Color, type Gappy, type Kind } from "@gemma/core";
import { clamp, itemOf, kindsOf, plural } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { host, nowhere, sendTo } from "./network.ts";

const width = 264, height = 112, edge = 10, left = 24, foot = 22;
const most = 512;
const protocols = ["Art-Net", "sACN"] as const;
type Protocol = typeof protocols[number];
const lines = { "Art-Net": { first: 0, last: 32767, port: 6454 }, sACN: { first: 1, last: 63999, port: 5568 } } as const;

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

function shown(levels: readonly number[], room: number, protocol: Protocol, host: string, universe: number) {
  const { last, port } = lines[protocol], count = Math.ceil(levels.length / room);
  if (universe + count - 1 > last) return `The last universe is ${last}`;
  const bytes = Uint8Array.from(levels, level => Math.round(255 * clamp(level)));
  write("lights:", [Buffer.from(JSON.stringify({ protocol, host, port, universe })), ...Array.from({ length: count }, (_, i) => bytes.subarray(i * room, (i + 1) * room))]);
  return null;
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 2.5h7l1 5h-9zM6 10.5 4.5 15M9 10.5V16m3-5.5 1.5 4.5"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Lights", description: "Set stage lights and lamps over the network",
  tags: ["art-net", "artnet", "sacn", "e1.31", "e131", "streaming acn", "multicast", "lighting", "dmx", "stage", "lamp", "led", "strip", "dimmer", "fixture", "universe", "output"],
  settings: { protocol: setting(choice(...protocols), "Art-Net") },
  inputs({ protocol }) {
    const { first: min, last: max } = lines[protocol], everyone = protocol === "sACN";
    return {
      levels: input(array(union(number(), color(), array(number()))), null, "How bright each channel is, from 0 to 1, or a color for three channels in a row."),
      sendTo: host(`The network address of the lamp or its control box${everyone ? ", or empty for every box on the universe" : ""}.`, everyone ? "" : undefined),
      universe: input(number({ min, max, step: 1 }), min, `Which group of 512 channels to set, counted from ${min}.`),
    };
  },
  outputs: {},
  execute({ levels, sendTo: host, universe, protocol }) {
    const colored = isColored(), channels = channelsOf(levels ?? [], colored).map(level => level ?? 0), to = host?.trim();
    const error = !channels.length || to === undefined || universe === null ? null
      : !to && protocol === "Art-Net" ? nowhere : shown(channels, colored ? most - most % 3 : most, protocol, to, Math.floor(universe));
    if (error !== null || !channels.length || to === undefined || universe === null) write("lights:", null);
    return { error };
  },
  display({ levels, sendTo: host, protocol }) {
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
    return plate(board.ports({ input: "levels" }), field("protocol", { label: "" }), sendTo(host, protocol === "sACN" ? "Multicast" : undefined), field("universe"));
  },
});
