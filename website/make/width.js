import { readFileSync } from "node:fs";
import { brotliDecompressSync } from "node:zlib";

const TAGS = "cmap head hhea hmtx maxp name OS/2 post cvt  fpgm glyf loca prep CFF  VORG EBDT EBLC gasp hdmx kern LTSH PCLT VDMX vhea vmtx BASE GDEF GPOS GSUB EBSC JSTF MATH CBDT CBLC COLR CPAL SVG  sbix acnt avar bdat bloc bsln cvar fdsc feat fmtx fvar gvar hsty just lcar mort morx opbd prop trak Zapf Silf Glat Gloc Feat Sill".match(/.{4} ?/g).map(tag => tag.slice(0, 4));

function tables(file) {
  const bytes = readFileSync(file);
  let at = 48;
  const number = () => {
    let value = 0, byte;
    do value = value * 128 + ((byte = bytes[at++]) & 127); while (byte & 128);
    return value;
  };
  const listed = Array.from({ length: bytes.readUInt16BE(12) }, () => {
    const flags = bytes[at++], tag = (flags & 63) === 63 ? bytes.toString("latin1", at, at += 4) : TAGS[flags & 63], long = number();
    const changed = ["glyf", "loca"].includes(tag) ? flags >> 6 === 0 : flags >> 6 !== 0;
    return [tag, changed ? number() : long];
  });
  const whole = brotliDecompressSync(bytes.subarray(at, at + bytes.readUInt32BE(20)));
  let from = 0;
  return Object.fromEntries(listed.map(([tag, size]) => [tag, whole.subarray(from, from += size)]));
}

function glyphs(cmap) {
  const found = new Map();
  for (let i = 0; i < cmap.readUInt16BE(2); i++) {
    const at = cmap.readUInt32BE(8 + 8 * i), kind = cmap.readUInt16BE(at);
    if (kind === 12) for (let g = 0; g < cmap.readUInt32BE(at + 12); g++) {
      const [from, to, first] = [0, 4, 8].map(place => cmap.readUInt32BE(at + 16 + 12 * g + place));
      for (let letter = from; letter <= to; letter++) found.set(letter, first + letter - from);
    }
    if (kind !== 4) continue;
    const count = cmap.readUInt16BE(at + 6), part = (n, s) => at + 14 + n * count + (n ? 2 : 0) + 2 * s;
    for (let s = 0; s < count / 2; s++) {
      const to = cmap.readUInt16BE(part(0, s)), from = cmap.readUInt16BE(part(1, s)), delta = cmap.readUInt16BE(part(2, s)), offset = cmap.readUInt16BE(part(3, s));
      for (let letter = from; letter <= to && letter < 0xffff; letter++) {
        const glyph = offset ? cmap.readUInt16BE(part(3, s) + offset + 2 * (letter - from)) : letter;
        if (glyph || !offset) found.set(letter, glyph + delta & 0xffff);
      }
    }
  }
  return found;
}

export function widths(file) {
  const { cmap, head, hhea, hmtx } = tables(file), known = glyphs(cmap), count = hhea.readUInt16BE(34), units = head.readUInt16BE(18);
  const advance = letter => hmtx.readUInt16BE(4 * Math.min(known.get(letter.codePointAt(0)) ?? 0, count - 1)) / units;
  return (text, size) => size * [...text].reduce((sum, letter) => sum + advance(letter), 0);
}
