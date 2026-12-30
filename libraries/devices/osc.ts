import { plugged } from "@gemma/core/internal.ts";
import { all, read, warn, type Step } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";
import { Changes } from "./arrivals.ts";
import { listen } from "./learn.ts";
import { isPort, noPort, ports, slashed } from "./network.ts";
import { unpack, words } from "./osc-message.ts";

const portOf = (n: number | null) => n === null ? null : Math.floor(n);

type Row = {
  /** The name of the messages to listen for, such as /value. */
  address: string | null;
  /** The network port to listen on. */
  port: Step<1> | null;
};

type Result = {
  /** What the last message said. */
  value: unknown;
  /** Every matching message since the last picture, in order. */
  arrived: readonly unknown[] | null;
};

export default class Osc {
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
  private listeners: { address: string; port: number; value: unknown; pulse: boolean }[] = [];
  address = "/value";

  execute(given: readonly Row[]): Result[] {
    this.listeners.length = given.length;
    const changes = new Changes();
    const rows = given.map(({ address, port: number }, i) => {
      const port = portOf(number), arrived: unknown[] = [];
      if (address === null || port === null || !isPort(port)) {
        if (port !== null && !isPort(port)) warn(noPort);
        delete this.listeners[i];
        return { value: null, arrived };
      }
      const before = this.listeners[i], same = before?.address === address && before.port === number;
      let value = same ? before.value : null, pulse = same && before.pulse, offset = 0;
      changes.initial[i] = { value: pulse ? false : value };
      for (const packet of read(`udp:${port}`) ?? []) {
        unpack(packet, slashed(address), (parts, tapped, start) => {
          const next = parts.length === 1 ? parts[0] : parts, at = offset + start - packet.byteOffset;
          if (value === true && next === true && (pulse || tapped)) changes.add(at - 1, i, { value: false });
          value = next;
          pulse = tapped;
          arrived.push(value);
          changes.add(at, i, { value });
        });
        offset += packet.length;
      }
      if (!arrived.length && pulse) value = false;
      this.listeners[i] = { address, port, value, pulse: !!arrived.length && pulse };
      return { value, arrived };
    });
    return changes.send(rows, "value");
  }

  display(given: Row) {
    const view = all<Osc>(), { value } = view.outputs[view.index] ?? {};
    const port = portOf(given.port);
    return plate(
      readout(value == null ? null : words(value), { align: "center", size: 20, color: "cable" }).height(50).ports({ output: "value" }),
      listen("address", { device: `port ${port}` }, plugged("address") || !isPort(port)).ports({ output: "arrived" }),
      field("address"), field("port", ports),
    );
  }
}
