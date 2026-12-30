import { warn, type Step } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { field, plate, readout } from "@gemma/ui";
import { ports, send, sendTo, slashed } from "./network.ts";
import { message, words } from "./osc-message.ts";

type Row = {
  /** What to send. */
  value: readonly (number | boolean | string | readonly (number | boolean | string | null)[] | null)[] | null;
  /** The name to send it under, such as /value. */
  address: string | null;
  /** The network address of the computer to send to. */
  sendTo: string | null;
  /** The network port that the other program listens on. */
  port: Step<1> | null;
};

export default class OscOut {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 9h7.5m-3-3 3 3-3 3M12 4.5a6.4 6.4 0 0 1 0 9M15.1 2a10 10 0 0 1 0 14"/>
    </svg>`,
    accent: "#ffb45c",
    name: "OSC Out",
    description: "Send values to other programs and devices",
    tags: ["message", "osc", "udp", "touchosc", "network", "send", "ableton", "resolume", "remote", "output"],
  };
  port: Step<1> = 9000;
  sendTo = "127.0.0.1";
  address = "/value";

  execute(given: readonly Row[]) {
    return given.map((inputs) => {
      if (!filled(inputs)) return {};
      const { value, address, sendTo: host, port } = inputs;
      const packet = message(slashed(address), value);
      const error = packet && send(host, Math.floor(port), [packet]);
      if (error) warn(error);
      return {};
    });
  }

  display({ value, sendTo: host }: Row) {
    return plate(
      readout(value == null ? null : words(value), { align: "center", size: 20, color: "cable" }).width(242).height(50).ports({ input: "value" }),
      field("address"), sendTo(host), field("port", ports),
    );
  }
}
