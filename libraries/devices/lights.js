import { array, input, instruments, number, plural, ui, union } from "@gemma/core";
import { host, sender, sendTo } from "./network.js";

const { amber, low } = instruments;
const width = 264, height = 112, edge = 10, left = 24, foot = 22;
const universes = { min: 0, max: 32767 }, port = 6454, room = 512, pace = 25, again = 800;
const flat = levels => [levels].flat(Infinity);
const inside = level => Math.max(0, Math.min(1, level ?? 0));

function packets(levels, universe, sequence) {
  return Array.from({ length: Math.ceil(levels.length / room) }, (_, i) => {
    const some = levels.slice(i * room, (i + 1) * room), size = some.length + some.length % 2;
    const packet = Buffer.alloc(18 + size);
    packet.write("Art-Net\0", "latin1");
    packet.writeUInt16LE(0x5000, 8);
    packet.writeUInt16BE(14, 10);
    packet[12] = sequence;
    packet.writeUInt16LE(universe + i, 14);
    packet.writeUInt16BE(size, 16);
    some.forEach((level, k) => { packet[18 + k] = Math.round(255 * inside(level)); });
    return packet;
  });
}

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 2.5h7l1 5h-9zM6 10.5 4.5 15M9 10.5V16m3-5.5 1.5 4.5"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Lights", description: "Set stage lights and lamps over the network",
  tags: ["art-net", "artnet", "dmx", "stage", "lamp", "led", "strip", "dimmer", "fixture", "universe", "lighting", "output"],
  inputs: { levels: union(number(), array(union(number(), array(number())))), host, universe: input(number(), 0) },
  labels: { inputs: { host: "Send to" } },
  outputs: {},
  connect(node) {
    const send = sender(node);
    let frame, timer, went, due = 0, sequence = 0;
    const later = wait => {
      clearTimeout(timer);
      if (!node.signal.aborted) timer = setTimeout(show, wait);
    };
    async function show() {
      due = performance.now() + pace;
      later(again);
      sequence = sequence % 255 + 1;
      went = await send(packets(frame.levels, frame.universe, sequence), port, frame.host);
    }
    node.signal.addEventListener("abort", () => clearTimeout(timer));
    return async ({ inputs: { levels, host, universe } }) => {
      if (levels === null || host === null || universe === null) return;
      const first = Math.round(universe);
      frame = { levels: flat(levels), host, universe: Math.max(universes.min, Math.min(universes.max, first)) };
      const wait = due - performance.now();
      if (wait > 0) later(wait);
      else await show();
      if (went) node.sent();
    };
  },
  display({ ports }) {
    const levels = ports.levels.value == null ? [] : flat(ports.levels.value);
    const board = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (!levels.length) return p.note("—");
      const across = width - left - edge, wide = across / Math.max(levels.length, 12), tall = height - edge - foot;
      const columns = Math.min(levels.length, across), each = levels.length / columns;
      for (let i = 0; i < columns; i++) {
        const level = inside(Math.max(...levels.slice(Math.floor(i * each), Math.max(Math.floor(i * each) + 1, Math.floor((i + 1) * each)))));
        const step = Math.max(wide, 1), gap = step > 4 ? 2 : 0, x = left + i * step, size = tall * level;
        if (step > 4) p.draw.rect(x, edge, step - gap, tall, { radius: 1.5, fill: "#2b3d4170" });
        if (size) p.draw.rect(x, edge + tall - size, step - gap, size, { radius: Math.min(1.5, size / 2), fill: amber });
      }
      for (const level of [0, 1]) {
        const y = edge + tall * (1 - level);
        p.line(left - 6, y, left - 2, y, low, 1);
        p.text(left - 9, y + 4, String(level), low, 11, "end");
      }
      p.text(left, height - 6, plural(levels.length, "channel"), low, 11, "start");
    });
    return [
      ui.ports(ui.fixed(width, height, board), { input: "levels" }),
      sendTo(ports.host.value),
      ui.number("universe", { format: "integer", ...universes }),
    ];
  },
};
