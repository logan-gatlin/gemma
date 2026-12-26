import { array, createSound, gp, instruments, node, sound, ui, type Tools, setting, string, input, optional } from "@gemma/core";
import { listen, play } from "@gemma/core/internal.ts";
import { measure, meter, width } from "./meter.ts";

const height = 124, pitch = instruments.jack, cone = 56;

function driver(p: Tools, y: number, push: number) {
  const { draw } = p, { linear } = gp, x = cone + 4, lift = 1 + 0.07 * push, cap = 1 + 0.22 * push;
  draw.circle(x, y, cone, { fill: "#20272a", shadow: p.cast(2) });
  draw.circle(x, y, cone - 0.8, { fill: linear("#fbfcf9", "#7c888c") });
  draw.circle(x, y, cone - 5, { fill: "#0c1012" });
  for (let i = 0; i < 4; i++) {
    const a = Math.PI * (0.25 + i / 2);
    p.screw(x + (cone - 2.6) * Math.cos(a), y + (cone - 2.6) * Math.sin(a), 2.4);
  }
  draw.circle(x, y, cone - 6, { fill: linear("#3b4448", "#14191b") });
  draw.circle(x, y, cone - 9.5, { fill: linear("#1a2022", "#4a5458") });
  const r = (cone - 13) * lift;
  draw.circle(x, y, r + 1, { fill: "#080b0c" });
  draw.circle(x, y, r, { fill: linear("#15191b", "#50595c") });
  draw.circle(x, y, r * 0.74, { fill: linear("#1b2022", "#454d50") });
  draw.circle(x, y, 15 * cap, { fill: "#0a0d0e", shadow: { y: 1 + 6 * push, blur: 2 + 8 * push, color: "#000000a0" } });
  draw.circle(x, y, 14 * cap, { fill: linear("#8d979a", "#2a3134") });
  draw.circle(x - 4 * cap, y - 5 * cap, 3.6 * cap, { fill: "#ffffff30" });
}

export default node({
  name: "Speaker", accent: "#f0a35e",
  description: "Play sounds. Films get them too",
  tags: ["audio", "output", "play", "listen", "device", "headphones", "volume", "meter", "level", "hear"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 6.8v4.4h3L9 14.8V3.2L5 6.8zM11.8 6.4q2 2.6 0 5.2M14 4q3.6 5 0 10"/>
  </svg>`,
  speaker: true,
  settings: { device: setting(string(), "") },
  inputs: { sound: () => input(optional(array(sound())), null, "A sound to play.") },
  outputs: {},
  execute({ sound, device }) {
    const sounds = Object.values(sound).flat().filter(sound => sound != null);
    if (!sounds.length) return { levels: null };
    const mixed = createSound("mix", { from: sounds });
    play(mixed, device);
    return { levels: measure(listen(mixed)) };
  },
  display({ ports, config: { device } }, { levels: heard }: { readonly levels?: readonly number[] | null }) {
    const levels = heard ?? [0, 0, 0, 0, 0], names = [...ports.sound.map(({ name }) => name), "sound"], tall = Math.max(height, names.length * pitch);
    const panel = instruments.face(width, tall, p => {
      driver(p, tall / 2, levels[4]);
      meter(p, tall, levels);
    });
    const places = Object.fromEntries(names.map((name, i) => [name, tall / 2 + (i - (names.length - 1) / 2) * pitch]));
    return [
      instruments.mount(ui.fixed(width, tall, panel), places),
      instruments.springKeys([[ui.device("device"), device || "System default"]], { width }),
    ];
  },
});
