import { array, boolean, input, node, number, string, ui, union } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { plate } from "./learn.ts";
import { host, portInput, ports as numbers, sender, sendTo, slashed } from "./network.ts";
import { message, words } from "./osc-message.ts";

const one = union(number(), boolean(), string());

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9h7.5m-3-3 3 3-3 3M12 4.5a6.4 6.4 0 0 1 0 9M15.1 2a10 10 0 0 1 0 14"/>
  </svg>`,
  accent: "#ffb45c",
  name: "OSC Out", description: "Send values to other programs and devices",
  tags: ["message", "osc", "udp", "touchosc", "network", "send", "ableton", "resolume", "remote", "output"],
  inputs: {
    value: input(array(union(one, array(one))), null, "What to send."),
    address: input(string(), "/value", "The name to send it under, such as /value."),
    sendTo: host("The network address of the computer to send to."),
    port: portInput(9000, "The network port that the other program listens on."),
  },
  outputs: {},
  connect(node) {
    const send = sender(node);
    return async ({ inputs }) => {
      if (!filled(inputs)) return;
      const { value, address, sendTo: host, port } = inputs;
      const packet = message(slashed(address), value);
      if (packet && await send([packet], Math.floor(port), host)) node.sent();
    };
  },
  display({ ports: { value, sendTo: host } }) {
    return [
      ui.ports(plate(value.value == null ? [] : [words(value.value)], { across: 242 }), { input: "value" }),
      ui.textLine("address"),
      sendTo(host.value),
      ui.number("port", { ...numbers }),
    ];
  },
});
