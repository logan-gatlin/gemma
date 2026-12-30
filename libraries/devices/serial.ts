import { all, read, write, type Address, type Range, type Step } from "@gemma/core";
import { connection } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { Changes } from "./arrivals.ts";
import { destination } from "./learn.ts";
import { words } from "./osc-message.ts";

const line = (speed: number | null) => speed === null ? null : `Line at ${Math.round(speed)}`;
const spelled = (value: unknown): string => Array.isArray(value) ? value.map(spelled).join(",") : typeof value === "boolean" ? String(Number(value)) : String(value ?? "");

function lines(bytes: Buffer, arrived: unknown[]) {
  let start = 0;
  for (let end; (end = bytes.indexOf(10, start)) >= 0; start = end + 1) {
    if (end - start > 65536) continue;
    const line = bytes.toString("utf8", start, end).trim(), parts = line.split(/[,; \t]+/).filter(Boolean);
    if (!parts.length) continue;
    const numbers = parts.map(Number);
    arrived.push(numbers.every(Number.isFinite) ? numbers.length === 1 ? numbers[0] : numbers : line);
  }
  return bytes.length - start < 65536 ? [...bytes.subarray(start)] : [];
}

type Row = {
  /** What to send to the board. */
  value?: readonly (number | boolean | string | readonly (number | boolean | string | null)[] | null)[] | null;
  /** How fast the two talk, in baud; the board needs the same number. */
  speed: Range<50, 4000000> & Step<1> | null;
};

type Result = {
  /** The last line that the board sent. */
  value: unknown;
  /** Every complete line since the last picture, in order. */
  arrived: readonly unknown[] | null;
};

export default class Serial {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6 5.5V2.2m6 3.3V2.2M3.8 5.5h10.4v3a5.2 5.2 0 0 1-10.4 0ZM9 13.7V16"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Serial",
    description: "Talk with an Arduino or another board, line by line",
    tags: ["arduino", "usb", "sensor", "microcontroller", "esp32", "uart", "com port", "baud", "read", "send", "input", "output"],
  };
  device: Address<"serial:", "save"> = "";

  speed: Range<50, 4000000> & Step<1> = 9600;
  private lines: { wire: string; session: number; rest: number[]; value: unknown }[] = [];

  execute(given: readonly Row[]): Result[] {
    const { device } = this;
    const wires = given.map(({ speed }) => device && speed !== null ? `${device}?${Math.round(speed)}` as const : null);
    const active = new Set<string | null>(wires);
    for (const line of this.lines) if (line && !active.has(line.wire)) write(line.wire, null);
    this.lines.length = given.length;
    const changes = new Changes();
    const rows = given.map(({ value }, i) => {
      const before = this.lines[i], wire = wires[i];
      const arrived: unknown[] = [];
      if (!wire) {
        delete this.lines[i];
        return { value: null, arrived };
      }
      write(wire, value == null ? null : spelled(value).replace(/[\r\n]+/g, " ") + "\n");
      const bytes = read(wire), session = connection(wire), same = before?.wire === wire && before.session === session;
      const tail = same ? before.rest : [];
      const rest = bytes?.length ? lines(Buffer.concat([Buffer.from(tail), bytes]), arrived) : tail;
      arrived.forEach((value, at) => changes.add(at, i, { value }));
      const received = arrived.at(-1) ?? (same ? before.value : null);
      this.lines[i] = { wire, session, rest, value: received };
      return { arrived, value: received };
    });
    return changes.send(rows, "value");
  }

  display({ value, speed }: Row) {
    const view = all<Serial>(), { value: reply } = view.outputs[view.index] ?? {};
    const width = 236, height = 92;
    const lines = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      p.path(`M12 46H${width - 12}`, { stroke: "faint" });
      p.show(value == null ? null : words(value), 12, 5, width - 24, 36, { size: 19, align: "start", color: "hand" });
      p.show(reply == null ? null : words(reply), 12, 51, width - 24, 36, { size: 19, align: "end", color: "cable" });
    });
    return plate(lines.ports({ input: "value", at: 0.25 }).ports({ output: "value", at: 0.75 }), field("speed").ports({ output: "arrived" }), destination(this.device, line(speed)));
  }
}
