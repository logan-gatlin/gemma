import { any, array, boolean, input, node, number, output, string, ui, union } from "@gemma/core";
import { chosen, nearest, plate, towards } from "./learn.ts";
import { words } from "./osc-message.ts";

const speeds = { min: 50, max: 4_000_000 };
const line = (speed: number | null) => speed === null ? null : `Line at ${nearest(speed, speeds)}`;
const one = union(number(), boolean(), string());
const spelled = (value: unknown): string => Array.isArray(value) ? value.map(spelled).join(",") : typeof value === "boolean" ? String(Number(value)) : String(value ?? "");

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 5.5V2.2m6 3.3V2.2M3.8 5.5h10.4v3a5.2 5.2 0 0 1-10.4 0ZM9 13.7V16"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Serial", description: "Talk with an Arduino or another board, line by line",
  tags: ["arduino", "usb", "sensor", "microcontroller", "esp32", "uart", "com port", "baud", "read", "send", "input", "output"],
  drives: true,
  config: { device: "" },
  inputs: {
    value: input(array(union(one, array(one))), null, "What to send to the board.", { role: "optional" }),
    speed: input(number(), 9600, "How fast the two talk, in baud; the board needs the same number."),
  },
  outputs: { value: output(any(), "The last line that the board sent.") },
  connect({ config, watch, emit }) {
    const { device } = config;
    let stop: (() => void) | undefined, now: string | null | undefined;
    return ({ inputs: { speed } }) => {
      const at = line(speed), next = device && at ? `${at} on ${device}` : null;
      if (next === now) return;
      stop?.();
      now = next;
      stop = next ? watch(next, value => emit({ value })) : undefined;
    };
  },
  inFilm: ({ config }) => !config.device,
  execute({ inputs: { value = null, speed }, config: { device }, arrived, drive }) {
    const to = line(speed);
    if (device && to && value !== null) drive(towards(to, device), spelled(value).replace(/[\r\n]+/g, " "));
    return arrived ?? { value: null };
  },
  display({ config, outputs, ports }) {
    const value = outputs.value ?? null, sent = ports.value.value ?? null;
    const said = [value === null ? "" : words(value), sent === null ? "" : `Sends ${words(sent)}`];
    return [
      ui.ports(plate(said), { input: "value", output: "value" }),
      ui.number("speed", { format: "integer", ...speeds }),
      chosen(config.device, "serial", line(ports.speed.value)),
    ];
  },
});
