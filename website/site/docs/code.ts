interface Word { text: string; look?: string; word?: string; name?: string }
export type Names = Record<string, { sign: string; to: string }>;
export interface Style { names?: Names; fresh?: Set<number>; from?: number; faults?: Record<number, string>; numbers?: boolean; language?: string }
import { el } from "./card.js";
import { tokens } from "./engine/script.js";

const kinds: Record<string, string> = { keyword: "k", value: "n", number: "n", string: "s", comment: "c", regex: "s" };
const simple = /^[\w$]+$/, MADE = /\b(?:const |let |function |catch \()([\w$]+)/g;
const WGSL = /(\/\/.*|\/\*[^]*?\*\/)|("(?:[^"\\\n]|\\.)*"?)|(#[\da-fA-F]{3,8}\b|\b(?:0x[\da-f]+|\d[\d_]*\.?\d*(?:e[+-]?\d+)?)[iufh]?\b)|(@?[A-Za-z_]\w*)|(\s+)|([^])/g;
const SPOKEN = new Set("alias break case const const_assert continue continuing default diagnostic discard else enable false fn for if input let loop name output override return struct switch true var while to".split(" "));
const KIND = /^(?:f16|f32|i32|u32|bool|color|picture|gray|map|array|atomic|ptr|sampler|[A-Z]\w*|vec[234]\w?|mat[234]x[234]\w?|texture_\w+)$/;

function shaded(source: string, names?: Names) {
  const list: (Word & { named: boolean; plain: boolean })[] = [...source.matchAll(WGSL)].map(([text, comment, string, number, name, space]) => ({ text, look: comment ? "c" : string ? "s" : number ? "n" : undefined, plain: !!(comment || space), named: !!name })), solid = list.filter(({ plain }) => !plain);
  for (const [i, token] of solid.entries()) {
    if (!token.named) continue;
    const { text } = token, before = solid[i - 1]?.text, after = solid[i + 1]?.text, top = before === undefined || before === ";" || before === "}";
    if (text[0] === "@" || SPOKEN.has(text) && (!["input", "output", "name", "to"].includes(text) || top || text === "to" && /\d$/.test(before))) token.look = "k";
    else {
      token.word = text;
      token.look = before === "." ? "p" : KIND.test(text) ? "f" : after === "(" ? "f" : "v";
      if (after === "(" && before !== "fn" && /^#(?:textures|scenes)\//.test(names?.[text]?.to ?? "")) token.name = text;
    }
  }
  return list;
}

function rowed(list: Word[]) {
  const rows: Word[][] = [[]];
  for (const { text, look, word, name } of list) for (const [i, part] of text.split("\n").entries()) {
    if (i) rows.push([]);
    if (part) rows.at(-1)!.push({ text: part, look, word, name });
  }
  if (rows.length > 1 && !rows.at(-1)!.length) rows.pop();
  return rows;
}

export function pieces(source: string, names?: Names, language?: string) {
  if (language === "wgsl") return rowed(shaded(source, names));
  const list: (Word & ReturnType<typeof tokens>[number])[] = tokens(source), solid = list.filter(({ type }) => type !== "space" && type !== "comment");
  const own = /\bexport\s+default\s+class\b/.test(source) ? 1 : 0, made = new Set([...source.matchAll(MADE)].map(([, name]) => name));
  let depth = 0, meta = 0;
  for (const [i, token] of solid.entries()) {
    if (/^[{([]$/.test(token.text)) depth++;
    if (/^[})\]]$/.test(token.text)) depth--;
    const before = solid[i - 1]?.text, after = solid[i + 1]?.text;
    if (token.text === "{" && before === "=" && solid[i - 2]?.text === "meta") meta = depth;
    if (depth < meta) meta = 0;
    if (token.type === "string") {
      const word = token.text.slice(1, -1);
      if (simple.test(word)) token.word = word;
      if (after === ":") token.look = "p";
    }
    if (token.type !== "name") continue;
    if (token.text === "type" && solid[i + 1]?.type === "name" && (!before || /^[{,;}]$|^(?:im|ex)port$/.test(before)) || token.text === "as" && after === "const") {
      token.look = "k";
      continue;
    }
    token.word = token.text;
    token.look = after === "(" || after === "=>" ? "f" : before === "." || after === ":" ? "p" : "v";
    if (meta && depth === meta && after === ":") {
      const field = "meta." + token.text;
      if (names && Object.hasOwn(names, field)) token.name = field;
      continue;
    }
    const whole = before !== "." ? token.text : solid[i - 2]?.type === "name" && names && Object.hasOwn(names, `${solid[i - 2].text}.${token.text}`) ? `${solid[i - 2].text}.${token.text}` : "." + token.text;
    if (made.has(whole) || after === ":" && depth !== own) continue;
    if (names && Object.hasOwn(names, whole) && (whole[0] !== "." || after === "(") && (after === "(" || !names[whole].sign.includes("("))) token.name = whole;
  }
  return rowed(list.map(token => ({ ...token, look: token.look ?? kinds[token.type] })));
}

const token = (names?: Names) => ({ text, look, word, name }: Word) => name && names ? el("a", { class: "name " + (look ?? ""), href: names[name].to, "data-word": word, "data-name": name, tabindex: "-1" }, text)
  : look || word ? el("span", { class: look, "data-word": word }, text) : text;

export function code(source: string, { names, fresh, from = 1, faults = {}, numbers = true, language }: Style = {}) {
  return pieces(source, names, language).map((row, i) => el("span", { class: "line", "data-line": from + i, "data-fresh": fresh?.has(from + i) ? "" : undefined, "data-fault": faults[from + i] },
    numbers && el("i", { "aria-hidden": "true" }, from + i), el("span", null, row.map(token(names)), "\n")));
}

export function fresh(old: string, now: string) {
  const a = old.split("\n"), b = now.split("\n"), rows = Array.from({ length: a.length + 1 }, () => new Uint16Array(b.length + 1));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) rows[i][j] = a[i] === b[j] ? rows[i + 1][j + 1] + 1 : Math.max(rows[i + 1][j], rows[i][j + 1]);
  const found = new Set<number>();
  for (let i = 0, j = 0; j < b.length;) {
    if (i < a.length && a[i] === b[j]) i++, j++;
    else if (i < a.length && rows[i + 1][j] >= rows[i][j + 1]) i++;
    else {
      if (b[j].trim()) found.add(j + 1);
      j++;
    }
  }
  return found;
}
