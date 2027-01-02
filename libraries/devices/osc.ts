import { internal, plugged } from "@gemma/core/internal.ts";
import { read, type Step } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { listen } from "./learn.ts";
import { isPort, noPort, ports, slashed } from "./network.ts";
import { unpack, words } from "./osc-message.ts";

type Row = {
  /** The name of the messages to listen for, such as /value. */
  address: string;
  /** The network port to listen on. */
  port: Step<1>;
};

type Result = {
  /** What the last message said. */
  value: unknown;
  /** Every matching message since the last picture, in order. */
  arrived: readonly unknown[];
};

export default class Osc {
  static [internal] = { access: "network" };
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M8.5 9H16m-3-3 3 3-3 3M6 4.5a6.4 6.4 0 0 0 0 9M2.9 2a10 10 0 0 0 0 14"/>
    </svg>`,
    accent: "#ffb45c",
    name: "OSC",
    description: "Receive values from other programs and phones",
    tags: ["osc", "network", "udp", "touchosc", "message", "receive", "remote", "phone", "tablet", "learn", "input"],
  };
  port: Step<1> = 8000;
  private listener?: { address: string; port: number; value: unknown; pulse: boolean };
  address = "/value";

  execute({ address, port: number }: Row): Result {
    const port = Math.floor(number);
    if (!isPort(port)) throw noPort;
    const before = this.listener;
    const arrived: unknown[] = [], name = slashed(address);
    let pulse = false;
    for (const packet of read(`udp:${port}`) ?? []) {
      unpack(packet, name, (parts, tapped) => {
        arrived.push(parts.length === 1 ? parts[0] : parts);
        pulse = tapped;
      });
    }
    let value = arrived.at(-1);
    if (!arrived.length && before?.address === address && before.port === port) value = before.pulse ? false : before.value;
    this.listener = { address, port, value, pulse };
    return { value, arrived };
  }

  display(given: Partial<Row>, result?: Result) {
    const value = result?.value, port = given.port === undefined ? undefined : Math.floor(given.port);
    return plate(
      readout(value == null ? null : words(value), { align: "center", size: 20, color: "cable" }).height(50).ports({ output: "value" }),
      listen("address", { device: `port ${port}` }, plugged("address") || !isPort(port)).ports({ output: "arrived" }),
      field("address"), field("port", ports),
    );
  }
}
