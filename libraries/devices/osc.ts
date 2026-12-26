import { any, input, node, output, string, ui } from "@gemma/core";
import { learn, plate } from "./learn.ts";
import { isPort, noPort, portInput, ports as numbers, slashed } from "./network.ts";
import { words } from "./osc-message.ts";

const portOf = (n: number | null) => n === null ? null : Math.floor(n);

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M8.5 9H16m-3-3 3 3-3 3M6 4.5a6.4 6.4 0 0 0 0 9M2.9 2a10 10 0 0 0 0 14"/>
  </svg>`,
  accent: "#ffb45c",
  name: "OSC", description: "Receive values from other programs and phones",
  tags: ["osc", "network", "udp", "touchosc", "message", "receive", "remote", "phone", "tablet", "learn", "input"],
  inputs: {
    address: input(string(), "/value", "The name of the messages to listen for, such as /value."),
    port: portInput(8000, "The network port to listen on."),
  },
  outputs: { value: output(any(), "What the last message said.") },
  connect({ watch, emit, complain }) {
    let stop: (() => void) | undefined, now: string | null | undefined;
    return ({ inputs: { address, port: given } }) => {
      const port = portOf(given), wrong = port !== null && !isPort(port);
      const next = address === null || port === null || wrong ? null : `${slashed(address)} on port ${port}`;
      complain(wrong ? noPort : null);
      if (next === now) return;
      stop?.();
      now = next;
      stop = next ? watch(next, value => emit({ value })) : undefined;
    };
  },
  display({ ports, outputs }) {
    const { address } = ports, port = portOf(ports.port.value), value = outputs.value ?? null;
    const wish = { device: `port ${port}` };
    return [
      ui.ports(plate(value === null ? [] : [words(value)], { asked: ["Send or move", "the control to follow"] }), { output: "value" }),
      learn("address", { wish, locked: address.connected || !isPort(port) }),
      ui.ports(ui.textLine("address"), { input: "address" }),
      ui.number("port", { ...numbers }),
    ];
  },
});
