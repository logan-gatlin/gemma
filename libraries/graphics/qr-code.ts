import { type PictureSource } from "@gemma/core";
import { memo, plugged } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { codeOf, longest, outline, type Code } from "./qr.ts";

const { floor } = Math;
const side = 212, edge = 4, print = 1024, sample = codeOf("Gemma")!;
let recent: readonly [string, Code | null] = ["", null];

function read(text: string) {
  if (recent[0] !== text) recent = [text, codeOf(text)];
  return recent[1];
}

const drawn = memo((code: Code) => {
  const whole = code.side + 2 * edge, unit = side / whole;
  return outline(code, edge * unit, edge * unit, code.side * unit);
});

function printed({ side, dark }: Code) {
  const whole = side + 2 * edge, unit = floor(print / whole), size = unit * whole;
  const data = () => {
    const pixels = new Uint8Array(4 * size * size).fill(255), words = new Uint32Array(pixels.buffer);
    const black = new Uint32Array(new Uint8Array([0, 0, 0, 255]).buffer)[0];
    for (let y = 0; y < side; y++) {
      const top = (y + edge) * unit * size;
      for (let x = 0; x < side; x++) if (dark[y * side + x]) words.fill(black, top + (x + edge) * unit, top + (x + edge + 1) * unit);
      for (let line = 1; line < unit; line++) words.copyWithin(top + line * size, top, top + size);
    }
    return pixels;
  };
  return { width: size, height: size, data };
}

type Row = {
  /** The link or text to encode. */
  text: string | null;
};

type Result = {
  /** The code in black on white. */
  image: PictureSource | null;
};

export default class QRCode {
  static meta = {
    name: "QR Code",
    description: "Turn a link or text into a code to scan",
    tags: ["qr", "barcode", "scan", "link", "url", "address", "phone", "camera", "website", "wifi", "ticket", "poster", "matrix code"],
    accent: "#e9eef0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M2.2 2.2H7.2V7.2H2.2ZM10.8 2.2H15.8V7.2H10.8ZM2.2 10.8H7.2V15.8H2.2Z"/><path d="M10 10h2.4v2.4H10ZM14.2 10h2.4v2.4h-2.4ZM12.1 12.1h2.4v2.4h-2.4ZM10 14.2h2.4v2.4H10ZM14.2 14.2h2.4v2.4h-2.4Z" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  text = "";

  execute(given: readonly Row[]): Result[] {
    return given.map(({ text }) => {
      if (!text) return { image: null };
      const code = read(text);
      if (!code) throw `Too long for a code. ${longest} plain letters fit`;
      return { image: printed(code) };
    });
  }

  display({ text }: Row) {
    const blank = !text && !plugged("text"), code = text ? read(text) : null;
    return plate(
      canvas(side, side, p => {
        p.rect(0, 0, side, side, { fill: "#ffffff", radius: 5, lift: 2 });
        for (const way of code || blank ? drawn(code ?? sample) : []) p.path(way, code ? "#000000" : "#dde2e4");
        if (!code && !blank) p.show(null, 0, 0, side, side, { color: "#8b9599" });
      }).ports({ output: "image" }),
      field("text", { rows: 3 }),
    );
  }
}
