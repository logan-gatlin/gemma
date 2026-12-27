import { address, array, input, node, optional, setting, sound, write } from "@gemma/core";
import { canvas, field, plate, type Pen } from "@gemma/ui";
import { combine, format, overflow, type Channels } from "@gemma/core/blocks.ts";
import { period, soundSpan } from "@gemma/core/internal.ts";
import { silence, strips, unplugged } from "./samples.ts";
import { measure, meter, peaks, width, type Peaks } from "./meter.ts";

const height = 124, pitch = 47, cone = 56;

function driver(p: Pen, y: number, push: number) {
  const x = cone + 4, r = (cone - 13) * (1 + 0.07 * push), cap = 1 + 0.22 * push;
  p.circle(x, y, cone, { fill: "steel", lift: 2 });
  p.circle(x, y, cone - 5, "#0c1012");
  for (let i = 0; i < 4; i++) {
    const a = Math.PI * (0.25 + i / 2);
    p.circle(x + (cone - 2.6) * Math.cos(a), y + (cone - 2.6) * Math.sin(a), 2.4, "screw");
  }
  p.circle(x, y, cone - 6, ["#3b4448", "#14191b"]);
  p.circle(x, y, cone - 9.5, ["#1a2022", "#4a5458"]);
  p.circle(x, y, r, { fill: ["#15191b", "#50595c"], stroke: "#080b0c" });
  p.circle(x, y, r * 0.74, ["#1b2022", "#454d50"]);
  p.circle(x, y, 14 * cap, { fill: ["#8d979a", "#2a3134"], stroke: "#0a0d0e", lift: 1 + 6 * push });
  p.circle(x - 4 * cap, y - 5 * cap, 3.6 * cap, "#ffffff30");
}

export default node({
  name: "Speaker", accent: "#f0a35e",
  description: "Play sounds in the editor and exported programs",
  tags: ["audio", "output", "play", "listen", "device", "headphones", "volume", "meter", "level", "hear"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 6.8v4.4h3L9 14.8V3.2L5 6.8zM11.8 6.4q2 2.6 0 5.2M14 4q3.6 5 0 10"/>
  </svg>`,
  settings: { device: setting(address("sound:", { save: true }), "sound:") },
  inputs: { sound: () => input(optional(array(sound())), null, "A sound to play.") },
  outputs: {},
  execute({ sound, device }, { channels: previous, history }: { channels?: Channels; history?: Peaks }) {
    const inputs = strips(sound), parts = inputs.flatMap(input => input.parts), channels: Channels = {};
    if (!inputs.length) return { levels: null, channels, history: null };
    const mixed = parts.length ? combine(parts, channels, previous, period(), format(parts, previous, soundSpan)) : silence(history?.rate);
    unplugged(sound, mixed, channels, previous);
    if (device && parts.length) write(device + "?append", mixed);
    const heard = peaks(mixed, history);
    return { channels, history: heard, levels: measure(heard), error: overflow(channels) };
  },
  display({ sound }, { levels }: { readonly levels?: readonly number[] | null }) {
    const names = [...Object.keys(sound), "sound"], tall = Math.max(height, names.length * pitch);
    const panel = canvas(width, tall, p => {
      driver(p, tall / 2, levels?.[4] ?? 0);
      meter(p, tall, levels ?? [0, 0, 0, 0]);
    });
    names.forEach((input, i) => panel.ports({ input, at: 0.5 + (i - (names.length - 1) / 2) * pitch / tall }));
    return plate(panel, field("device", { label: "" }));
  },
});
