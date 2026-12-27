import { address, any, input, node, union, array, setting, string, write } from "@gemma/core";
import { radio } from "./radio.ts";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 7.5 5.5 16M9 7.5 12.5 16M6.7 13h4.6M9 6v0M5.9 9a4.2 4.2 0 0 1 0-6M12.1 9a4.2 4.2 0 0 0 0-6M3.3 11a7.6 7.6 0 0 1 0-10M14.7 11a7.6 7.6 0 0 0 0-10"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Transmitter", description: "Send a value on a channel, to every receiver tuned to it",
  tags: ["wireless", "send", "radio", "broadcast", "channel", "global", "variable", "share", "remote", "named", "cable", "wire", "reroute", "tunnel"],
  settings: {
    transmits: setting(address("channel:", { save: true })),
    description: setting(string()), icon: setting(string()), category: setting(string()),
  },
  inputs: { value: input(union(any(), array(any())), null, "The value to send.") },
  outputs: {},
  execute({ transmits, value }, last) {
    if (last.transmits && last.transmits !== transmits) write("channel:" + last.transmits.replaceAll("?", "%3F"), null);
    if (transmits) write("channel:" + transmits.replaceAll("?", "%3F"), value);
    return {};
  },
  display: ({ ports: { value } }) => radio("transmits", value.value, value.shape),
});
