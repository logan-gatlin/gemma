import { all, warn, type Address, type Several } from "@gemma/core";
import { canvas, field, plate, type Pen } from "@gemma/ui";
import { combine, format, overflow, type Channels } from "@gemma/core/blocks.ts";
import { period, rowKeys, soundSpan, speaker } from "@gemma/core/internal.ts";
import { silence, strips, unplugged, type Sounds } from "./samples.ts";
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

type Row = {
  /** A sound to play. */
  sound: Several<Sounds>;
};

export default class Speaker {
  static meta = {
    name: "Speaker", accent: "#f0a35e",
    description: "Play sounds",
    tags: ["audio", "output", "play", "listen", "device", "headphones", "volume", "meter", "level", "hear"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 6.8v4.4h3L9 14.8V3.2L5 6.8zM11.8 6.4q2 2.6 0 5.2M14 4q3.6 5 0 10"/>
    </svg>`,
  };
  device: Address<"sound:", "save"> = "sound:";
  private channels: Channels[] = [];
  private history: (Peaks | undefined)[] = [];

  execute(given: readonly Row[]) {
    const { device } = this, names = rowKeys("sound");
    this.history.length = this.channels.length = given.length;
    return given.map(({ sound }, i) => {
      const previous = this.channels[i], history = this.history[i];
      const inputs = strips(sound, names), parts = inputs.flatMap(input => input.parts), channels: Channels = {};
      this.channels[i] = channels;
      if (!inputs.length) {
        this.history[i] = undefined;
        return {};
      }
      const mixed = parts.length ? combine(parts, channels, previous, period(), format(parts, previous, soundSpan)) : silence(history?.rate);
      unplugged(mixed, channels, previous);
      if (device && parts.length) speaker(device, mixed, i);
      this.history[i] = peaks(mixed, history);
      const error = overflow(channels);
      if (error) warn(error);
      return {};
    });
  }

  display({ sound }: Row) {
    const heard = this.history[all<Speaker>().index], levels = heard && measure(heard);
    const count = sound.length + 1, tall = Math.max(height, count * pitch);
    const panel = canvas(width, tall, p => {
      driver(p, tall / 2, levels?.[4] ?? 0);
      meter(p, tall, levels ?? [0, 0, 0, 0]);
    });
    for (let i = 0; i < count; i++) {
      const input = i < sound.length ? "sound" + i : "sound";
      panel.ports({ input, at: 0.5 + (i - sound.length / 2) * pitch / tall });
    }
    return plate(panel, field("device", { label: "" }));
  }
}
