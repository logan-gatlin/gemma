import { any, array, boolean, input, number, role, string, ui, union } from "@gemma/core";
import { chosen, plate, towards } from "./learn.js";
import { words } from "./osc-message.js";

const line = speed => `Line at ${Math.round(speed)}`;
const one = union(number(), boolean(), string());
const spelled = value => Array.isArray(value) ? value.map(spelled).join(",") : typeof value === "boolean" ? String(Number(value)) : String(value ?? "");

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 5.5V2.2m6 3.3V2.2M3.8 5.5h10.4v3a5.2 5.2 0 0 1-10.4 0ZM9 13.7V16"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Serial", description: "Talk with an Arduino or another board, line by line",
  tags: ["arduino", "usb", "sensor", "microcontroller", "esp32", "uart", "com port", "baud", "read", "send", "input", "output"],
  drives: true,
  config: { device: "" },
  validate: { device: value => typeof value === "string" },
  inputs: { send: role("optional", union(one, array(union(one, array(one))))), speed: input(number(), 9600) },
  outputs: { value: any() },
  connect({ config, watch, emit }) {
    const { device } = config;
    let stop, now;
    return ({ inputs: { speed } }) => {
      const next = device && speed !== null ? `${line(speed)} on ${device}` : null;
      if (next === now) return;
      stop?.();
      now = next;
      stop = next ? watch(next, value => emit({ value })) : undefined;
    };
  },
  execute({ inputs: { send = null, speed }, config: { device }, arrived, drive }) {
    if (device && speed !== null && send !== null) drive(towards(line(speed), device), spelled(send).replace(/[\r\n]+/g, " "));
    return arrived ?? { value: null };
  },
  display({ config, output, ports: { send, speed } }) {
    const value = output("value") ?? null, sent = send.value ?? null;
    const said = [value === null ? "" : words(value), sent === null ? "" : `Sends ${words(sent)}`];
    return [
      ui.ports(plate(said), { input: "send", output: "value" }),
      ui.number("speed", { format: "integer", min: 50, max: 4000000 }),
      chosen(config.device, "serial", line(speed.value)),
    ];
  },
};
