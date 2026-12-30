import { write, type Address } from "@gemma/core";
import { radio } from "./radio.ts";

type Row<T> = {
  /** The value to send. */
  value: T | null;
};

export default class Transmitter<T> {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M9 7.5 5.5 16M9 7.5 12.5 16M6.7 13h4.6M9 6v0M5.9 9a4.2 4.2 0 0 1 0-6M12.1 9a4.2 4.2 0 0 0 0-6M3.3 11a7.6 7.6 0 0 1 0-10M14.7 11a7.6 7.6 0 0 0 0-10"/>
    </svg>`,
    accent: "#61e3c2",
    name: "Transmitter",
    description: "Send a value on a channel, to every receiver tuned to it",
    tags: ["wireless", "send", "radio", "broadcast", "channel", "global", "variable", "share", "remote", "named", "cable", "wire", "reroute", "tunnel"],
  };
  transmits: Address<"channel:", "save"> = "";

  execute(given: readonly Row<T>[]) {
    const { transmits } = this;
    return given.map(({ value }) => {
      if (transmits) write(transmits, value);
      return {};
    });
  }

  display({ value }: Row<T>) {
    return radio("transmits", value);
  }
}
