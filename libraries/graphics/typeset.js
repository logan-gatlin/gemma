import { font } from "./font.js";

const { max } = Math;

const characters = new Intl.Segmenter("en", { granularity: "grapheme" });
const lineBreak = /\r\n|[\n\v\f\r\u0085\u2028\u2029]/u;
const space = /^\s$/u, unseen = /[\p{Default_Ignorable_Code_Point}\p{Cc}]/u;
const between = /^[^\S\u00a0\u2007\u202f\ufeff]/u;
const scripts = Object.entries({ latn: /\p{Script=Latin}/u, cyrl: /\p{Script=Cyrillic}/u, grek: /\p{Script=Greek}/u });

export function shape(face, line) {
  const parts = Array.from(characters.segment(line)), glyphs = [], blank = face.glyph(" ");
  let script = "latn";
  parts.forEach(({ segment }, cluster) => {
    let boxed = false;
    for (const character of segment.length > 1 ? segment.normalize("NFC") : segment) {
      script = scripts.find(([, letters]) => letters.test(character))?.[0] ?? script;
      const add = (glyph, options) => glyphs.push({ glyph, cluster, part: cluster, script, ...options });
      const own = face.glyph(character), found = own === undefined ? [...character.normalize("NFD")].map(face.glyph) : [own];
      const missing = found.includes(undefined);
      if (character === "\t") add(blank, { width: 4 * face.width(blank) });
      else if (unseen.test(character)) missing || add(own, { hidden: true });
      else if (!missing) for (const glyph of found) add(glyph);
      else if (space.test(character)) add(blank, character === "\u3000" && { width: face.em });
      else if (!boxed) {
        add(0, { missing: segment });
        boxed = true;
      }
    }
  });
  const shaped = face.shape(glyphs), ends = parts.map(({ index, segment }) => index + segment.length), letters = [];
  for (const { part, cluster } of glyphs) ends[cluster] = max(ends[cluster], ends[part]);
  for (const { glyph, cluster, pen, x, y, width, missing } of shaped) {
    let letter = letters.at(-1);
    if (letter?.cluster !== cluster) letters.push(letter = { cluster, start: parts[cluster].index, end: ends[cluster], x: pen, width: 0, glyphs: [], missing: null });
    letter.width = max(letter.width, pen + width - letter.x);
    letter.glyphs.push({ glyph, x: x - letter.x, y });
    letter.missing ??= missing ?? null;
  }
  return letters;
}

export function typeset({ text, size, leading, tracking, align, weight, position: [x, y] }) {
  const face = font(weight), em = max(0, size), unit = em / face.em, cap = face.capHeight * unit;
  const step = leading * em, extra = tracking / 1000 * em, lines = text.split(lineBreak);
  const rows = [], letters = [], missing = new Set();
  const first = y + (step * (lines.length - 1) - cap) / 2;
  let word = 0, line = 0;
  lines.forEach((content, i) => {
    const row = shape(face, content), printed = row.map(letter => letter.glyphs.some(({ glyph }) => face.outline(glyph).contours.length));
    const last = printed.lastIndexOf(true), baseline = first - step * i;
    const width = last < 0 ? 0 : (row[last].x + row[last].width) * unit + last * extra;
    const left = x - width * { Left: 0, Center: 0.5, Right: 1 }[align];
    rows.push({ y: baseline, left, right: left + width });
    let apart = true;
    row.forEach((letter, k) => {
      if (!printed[k]) {
        apart ||= between.test(content.slice(letter.start, letter.end));
        return;
      }
      if (apart) word++;
      apart = false;
      if (letter.missing) missing.add(letter.missing);
      letters.push({
        character: letters.length + 1, word, line: line + 1, row: i, start: letter.start, end: letter.end,
        x: left + letter.x * unit + k * extra, y: baseline, width: letter.width * unit,
        glyphs: letter.glyphs.map(({ glyph, x, y }) => ({ outline: face.outline(glyph), x: x * unit, y: y * unit })),
      });
    });
    if (last >= 0) line++;
  });
  return { lines, rows, letters, unit, cap, small: face.xHeight * unit, missing: [...missing] };
}
