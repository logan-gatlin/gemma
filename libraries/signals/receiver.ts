import { read, type Address } from "@gemma/core";
import { radio } from "./radio.ts";

type Result = {
  /** What the transmitter of the channel sends now. */
  value: unknown;
};

export default class Receiver {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2.6 5.4a7.4 7.4 0 0 0 10 10ZM7.6 10.4 11.5 6.5M12 6v0M7.6 13.6 9 16.5H4.5l.8-3.6M11.8 2.6a4 4 0 0 1 3.6 3.6"/>
    </svg>`,
    accent: "#61e3c2",
    name: "Receiver",
    description: "The value of a channel, wherever it is sent from",
    tags: ["wireless", "radio", "receive", "channel", "listen", "variable", "global", "remote", "share", "named", "cable", "wire", "reroute", "tunnel"],
  };
  receives: Address<"channel:"> = "";

  execute(): Result | undefined {
    if (!this.receives) return;
    const value = read<unknown>(this.receives);
    if (value != null) return { value };
  }

  display(_row: unknown, output?: Result) {
    const value = output?.value;
    return radio("receives", value);
  }
}
