import { address, any, array, boolean, input, node, number, output, string, union, setting, optional, read, write } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { destination } from "./learn.ts";
import { words } from "./osc-message.ts";

const line = (speed: number | null) => speed === null ? null : `Line at ${Math.round(speed)}`;
const one = union(number(), boolean(), string());
const spelled = (value: unknown): string => Array.isArray(value) ? value.map(spelled).join(",") : typeof value === "boolean" ? String(Number(value)) : String(value ?? "");

function lines(bytes: Buffer, previous: unknown) {
  let value = previous, start = 0;
  for (let end; (end = bytes.indexOf(10, start)) >= 0; start = end + 1) {
    if (end - start > 65536) continue;
    const line = bytes.toString("utf8", start, end).trim(), parts = line.split(/[,; \t]+/).filter(Boolean);
    if (!parts.length) continue;
    const numbers = parts.map(Number);
    value = numbers.every(Number.isFinite) ? numbers.length === 1 ? numbers[0] : numbers : line;
  }
  return { value, rest: bytes.length - start < 65536 ? [...bytes.subarray(start)] : [] };
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 5.5V2.2m6 3.3V2.2M3.8 5.5h10.4v3a5.2 5.2 0 0 1-10.4 0ZM9 13.7V16"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Serial", description: "Talk with an Arduino or another board, line by line",
  tags: ["arduino", "usb", "sensor", "microcontroller", "esp32", "uart", "com port", "baud", "read", "send", "input", "output"],
  settings: { device: setting(address("serial:", { save: true }), "") },
  inputs: {
    value: input(optional(array(union(one, array(one)))), null, "What to send to the board."),
    speed: input(number({ min: 50, max: 4_000_000, step: 1 }), 9600, "How fast the two talk, in baud; the board needs the same number."),
  },
  outputs: { value: output(any(), "The last line that the board sent.") },
  execute({ value, speed, device }, last) {
    const wire = device && speed !== null ? `${device}?${Math.round(speed)}` as const : null;
    const same = last.wire === wire;
    if (!same && last.wire) write(last.wire, null);
    if (!wire) return { value: null, wire, rest: [] };
    write(wire, value == null ? null : spelled(value).replace(/[\r\n]+/g, " ") + "\n");
    const bytes = read(wire), rest = same ? last.rest ?? [] : [], heard = same ? last.value : null;
    return { wire, ...bytes?.length ? lines(Buffer.concat([Buffer.from(rest), bytes]), heard) : { value: heard, rest } };
  },
  display({ value, device, speed }, { value: reply }) {
    const width = 236, height = 92;
    const lines = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.path(`M12 46H${width - 12}`, { stroke: "faint" });
      p.show(value == null ? null : words(value), 12, 5, width - 24, 36, { size: 19, align: "start", color: "hand" });
      p.show(reply == null ? null : words(reply), 12, 51, width - 24, 36, { size: 19, align: "end", color: "cable" });
    });
    return plate(lines.ports({ input: "value", at: 0.25 }).ports({ output: "value", at: 0.75 }), field("speed"), destination(device, line(speed)));
  },
});
