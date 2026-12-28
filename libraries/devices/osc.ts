import { any, input, node, output, read, string, typeOf } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { arrivals, latest } from "./arrivals.ts";
import { listen } from "./learn.ts";
import { isPort, noPort, portInput, ports, slashed } from "./network.ts";
import { unpack, words } from "./osc-message.ts";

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
  outputs: {
    value: output(any(), "What the last message said."),
    arrived: arrivals(any(), "matching message"),
  },
  execute({ address, port: given }, last) {
    const port = portOf(given), arrived: unknown[] = [];
    if (address === null || port === null || !isPort(port)) return { value: null, arrived, error: port !== null && !isPort(port) ? noPort : null };
    const same = last.address === address && last.port === given, events: unknown[] = [];
    let value = same ? last.value : null, pulse = same && last.pulse;
    for (const packet of read(`udp:${port}`) ?? []) unpack(packet, slashed(address), (parts, tapped) => {
      const next = parts.length === 1 ? parts[0] : parts;
      if (value === true && next === true && (pulse || tapped)) events.push(false);
      value = next;
      pulse = tapped;
      arrived.push(value);
      events.push(value);
    });
    return { value: latest(events, pulse ? false : value), arrived, pulse: !!events.length && pulse, error: null };
  },
  display(given, { value }) {
    const port = portOf(given.port);
    return plate(
      readout(value == null ? null : words(value), { align: "center", size: 20, color: "cable" }).height(50).ports({ output: "value" }),
      listen("address", { device: `port ${port}` }, !!typeOf("address") || !isPort(port)).ports({ output: "arrived" }),
      field("address"), field("port", ports),
    );
  },
});
