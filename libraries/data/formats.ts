import { any, boolean, color, literal, number, string, union, withGaps, type Kind, type Table } from "@gemma/core";

export const forms = ["JSON", "CSV", "XML"] as const;
export type Form = typeof forms[number];
export type Titles = "Auto" | "First row" | "None";
type Row = readonly string[];

const year = /^[12]\d{3}$/, truth = /^(?:true|false)$/i, shade = /^#(?:[\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i;
const plain = /^-?(?:(?:0|[1-9]\d{0,14})(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d{1,2})?$/;
const comma = /^-?(?:0|[1-9]\d{0,14})(?:,\d+)?$/;
export const clear = /^-?(?![1-9]\d{0,2},\d{3}$)(?:(?:0|[1-9]\d{0,14})(?:[.,]\d+)?|\.\d+)$/;
const decimals: Table<RegExp> = { ";": comma, "\t": clear, "|": clear };

const near = 200;

function lineOf(text: string, at: number) {
  let line = 1;
  for (let i = text.indexOf("\n"); i >= 0 && i < at; i = text.indexOf("\n", i + 1)) line++;
  return line;
}
function fault(text: string, at: number, words: string) {
  const start = text.lastIndexOf("\n", at - 1) + 1, end = text.indexOf("\n", at);
  const deep = (end < 0 ? text.length : end) - start > near ? `, character ${at - start + 1}` : "";
  return `Line ${lineOf(text, at)}${deep}: ${words}`;
}
function shown(text: string) {
  const words = text.length > 24 ? text.slice(0, 24).toWellFormed() + "…" : text;
  return words.startsWith('"') ? words : `“${words}”`;
}

export function formOf(text: string): Form | undefined {
  const first = text.trimStart()[0];
  if (first === "{" || first === "[") return "JSON";
  if (first === "<") return "XML";
  if (/[\n,;\t|]/.test(text.trim())) return "CSV";
  try {
    JSON.parse(text);
    return "JSON";
  } catch {}
}

export function placeOf(message: string | null) {
  const [, line, character = 0] = message?.match(/Line (\d+)(?:, character (\d+))?:/) ?? [];
  return line ? { line: Number(line), character: Number(character) } : undefined;
}

const isRecord = (value: unknown): value is Record<string, unknown> => value !== null && typeof value === "object" && !Array.isArray(value);

function mark(value: unknown): unknown {
  if (Array.isArray(value)) return withGaps(value.map(mark));
  if (isRecord(value)) for (const name of Object.keys(value)) {
    const part = value[name];
    if (part !== null && typeof part === "object") value[name] = mark(part);
  }
  return value;
}

function jsonFault(text: string) {
  const space = /[ \t\r\n]*/y, scalar = /"(?:[^"\\\x00-\x1f]|\\(?:["\\/bfnrt]|u[\da-fA-F]{4}))*"|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?(?![\w.+-])|(?:true|false|null)(?!\w)/y;
  const word = /[^\s,:[\]{}]+/y, open: { readonly at: number; readonly end: string }[] = [];
  const take = (kind: RegExp, at: number) => (kind.lastIndex = at, kind.exec(text)?.[0] ?? "");
  const no = (at: number, words: string) => fault(text, at, words);
  const broken = (at: number) => text[at] === '"' ? no(at, 'this text has no closing " or a character that JSON does not know.')
    : text[at] === "'" ? no(at, 'JSON puts texts in ", not in \'.') : no(at, `${shown(take(word, at) || text[at])} is no value.`);
  let at = 0, want = "value";
  const close = () => {
    open.pop();
    at++;
    want = open.length ? "next" : "end";
  };
  for (;;) {
    at += take(space, at).length;
    const c = text[at], outer = open.at(-1), end = outer?.end;
    if (c === undefined) return want === "end" ? null : outer
      ? no(text.length, `the ${text[outer.at]} of line ${lineOf(text, outer.at)} is never closed.`) : no(at, "there is no value.");
    if (want === "end") return no(at, `${shown(take(word, at) || c)} comes after the end.`);
    if (want === "next" && outer) {
      if (c === ",") {
        at++;
        want = end === "}" ? "name" : "value";
      } else if (c === end) close();
      else return no(at, c === "}" || c === "]" ? `${c} closes the ${text[outer.at]} of line ${lineOf(text, outer.at)}.` : `a comma is missing before ${shown(take(word, at) || c)}.`);
      continue;
    }
    if ((want === "first" || want === "names") && c === end) {
      close();
      continue;
    }
    if (want === "name" || want === "names") {
      const name = c === '"' ? take(scalar, at) : "";
      if (!name) return no(at, c === end ? `there is a comma before ${c}.` : c === '"' ? "this name has no closing \"." : `${shown(take(word, at) || c)} is a name and belongs in ".`);
      at += name.length;
      at += take(space, at).length;
      if (text[at] !== ":") return no(at, `a colon is missing after ${shown(name)}.`);
      at++;
      want = "value";
      continue;
    }
    if (c === "{" || c === "[") {
      open.push({ at, end: c === "{" ? "}" : "]" });
      at++;
      want = c === "{" ? "names" : "first";
      continue;
    }
    if (c === "]" || c === "}") return no(at, `there is no value before ${c}.`);
    const value = take(scalar, at);
    if (!value) return broken(at);
    at += value.length;
    want = open.length ? "next" : "end";
  }
}

function json(text: string) {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch (error) {
    throw jsonFault(text) ?? String(error);
  }
  return text.includes("null") ? mark(value) : value;
}

const channels = (words: string) => (words.match(words.length < 6 ? /[\da-f]/gi : /[\da-f]{2}/gi) ?? []).map(part => parseInt(part.padEnd(2, part), 16) / 255);
const readers = {
  number: Number,
  comma: words => Number(words.replace(",", ".")),
  truth: words => words.length === 4,
  color: channels,
  glass: words => [...channels(words), 1].slice(0, 4),
  text: words => words,
} satisfies Table<(words: string) => unknown>;
export type Cell = keyof typeof readers;

const types: Readonly<Record<Cell, Kind>> = { number: number(), comma: number(), truth: boolean(), color: color(3), glass: color(4), text: string() };

export const typeOf = (kind: Cell, gaps: boolean) => gaps ? union(types[kind], literal(null)) : types[kind];

export function kindOf(count: number, cell: (i: number) => string | undefined, comma?: RegExp): Cell {
  let filled = false;
  const all = (kind: RegExp) => {
    for (let i = 0; i < count; i++) {
      const words = cell(i);
      if (words && !kind.test(words)) return false;
      filled ||= !!words;
    }
    return true;
  };
  const kind = all(plain) ? "number" : comma && all(comma) ? "comma" : all(truth) ? "truth" : all(shade) ? "color" : "text";
  if (!filled) return "text";
  if (kind === "color") for (let i = 0; i < count; i++) if ([5, 9].includes(cell(i)?.length ?? 0)) return "glass";
  return kind;
}

function separatorOf(text: string) {
  const lines = text.slice(0, 20000).replace(/"(?:[^"]|"")*"/g, "").split(/\r?\n/).filter(line => line.trim()).slice(0, 12);
  let best = ",", good = 0;
  for (const mark of ["\t", ";", "|", ","]) {
    const counts = lines.map(line => line.split(mark).length - 1);
    if (!counts[0]) continue;
    const same = counts.filter(n => n === counts[0]).length / lines.length;
    if (same > good) [best, good] = [mark, same];
  }
  return best;
}

function cellsOf(text: string, separator: string, { most = Infinity, blanks = false } = {}) {
  const rows: string[][] = [], end = text.length, stop = separator.charCodeAt(0);
  let row: string[] = [], at = 0;
  while (at < end && rows.length < most) {
    let from = at, code = text.charCodeAt(at), cell = "";
    while (code === 32) code = text.charCodeAt(++from);
    if (code === 34) {
      for (let i = from + 1; ;) {
        const quote = text.indexOf('"', i);
        if (quote < 0) throw fault(text, from, "the quote \" that opens here is never closed.");
        cell += text.slice(i, quote);
        at = quote + 1;
        if (text.charCodeAt(at) !== 34) break;
        cell += '"';
        i = at + 1;
      }
      const rest = at;
      while (at < end && (code = text.charCodeAt(at)) !== stop && code !== 10 && code !== 13) at++;
      cell += text.slice(rest, at).trimEnd();
    } else {
      at = from;
      while (at < end && (code = text.charCodeAt(at)) !== stop && code !== 10 && code !== 13) at++;
      let to = at;
      while (to > from && text.charCodeAt(to - 1) === 32) to--;
      cell = text.slice(from, to);
    }
    row.push(cell);
    if (at < end && text.charCodeAt(at) === stop) {
      if (++at === end) row.push("");
      else continue;
    }
    if (text.charCodeAt(at) === 13) at++;
    if (text.charCodeAt(at) === 10) at++;
    if (blanks || row.length > 1 || cell) rows.push(row);
    row = [];
  }
  return rows;
}

const hasNames = (row: Row) => row.some(cell => cell && !plain.test(cell)) && row.every(cell => !plain.test(cell) || year.test(cell));

export function columnsOf(names: Row, word = "Column") {
  const taken = new Set<string>();
  return names.map((name, i) => {
    const plain = name === "__proto__" ? "proto" : name.replace(/\s+/g, " ") || word + " " + i;
    let own = plain;
    for (let n = 1; taken.has(own); n++) own = plain + " " + n;
    taken.add(own);
    return own;
  });
}

export function firstRow(text: string) {
  const separator = separatorOf(text);
  try {
    const [row = []] = cellsOf(text, separator, { most: 1 });
    return { separator, names: hasNames(row) };
  } catch {
    return { separator, names: false };
  }
}

const kindsOf = (width: number, rows: readonly Row[], comma?: RegExp) => Array.from({ length: width }, (_, k) => kindOf(rows.length, i => rows[i][k], comma));

export function recordsOf(names: Row, rows: readonly Row[], kinds: readonly Cell[]) {
  const columns = columnsOf(names), read = kinds.map(kind => readers[kind]);
  return rows.map(row => {
    const record: Record<string, unknown> = {};
    for (let k = 0; k < columns.length; k++) record[columns[k]] = row[k] ? read[k](row[k]) : null;
    return record;
  });
}

export function entryOf(text: string) {
  const kind = kindOf(1, () => text, clear);
  return text ? { type: types[kind], value: readers[kind](text) } : { type: any(), value: null };
}

export function blockOf(text: string) {
  if (!/[\n\t]/.test(text)) return [[text.trim()]];
  try {
    return cellsOf(text, "\t", { blanks: true });
  } catch {
    return text.split("\n").map(line => line.split("\t"));
  }
}

function csv(text: string, names: Titles) {
  const separator = separatorOf(text), rows = cellsOf(text, separator), [head = []] = rows;
  const titled = names === "Auto" ? hasNames(head) : names === "First row";
  if (titled) rows.shift();
  const width = rows.reduce((most, row) => Math.max(most, row.length), head.length);
  return recordsOf(Array.from({ length: width }, (_, k) => titled ? head[k] ?? "" : ""), rows, kindsOf(width, rows, decimals[separator]));
}

type Side = readonly [name: string, value: string];
interface Tag { readonly name: string; readonly at: number; kids: Tag[]; words: string; readonly sides: readonly Side[] }
interface Group<T> { readonly owners: number[]; readonly items: T[]; many: boolean }

const none: never[] = [];
const signs: Table<string> = { lt: "<", gt: ">", amp: "&", quot: '"', apos: "'" };
const spelled = (text: string) => text.includes("&") ? text.replace(/&(?:#x([\da-f]{1,6})|#(\d{1,7})|(\w+));/gi, (whole, hex, digits, name) => {
  if (name) return signs[name] ?? whole;
  const code = hex ? parseInt(hex, 16) : Number(digits);
  return code <= 0x10ffff ? String.fromCodePoint(code) : whole;
}) : text;

const asides = [["<!--", "-->"], ["<?", "?>"], ["<![CDATA[", "]]>"]] as const;
const badName = /[\s="'&]|^!|^$/;

function sidesOf(words: string) {
  const sides: Side[] = [];
  for (const [, name, a, b] of words.matchAll(/([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g))
    if (!/^xmlns(?::|$)/.test(name)) sides.push([name, spelled(a ?? b)]);
  return sides;
}

function tree(text: string) {
  const top: Tag = { name: "", at: 0, kids: [], words: "", sides: none }, open = [top];
  const no = (at: number, words: string) => { throw fault(text, at, words); };
  const tag = /<\/?([^\s/<>="'&!?]+)((?:\s+[^\s=/<>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/y;
  let at = 0, inner = top;
  const write = (words: string) => {
    if (inner !== top) inner.words += words;
    else if (words.trim()) no(at + words.search(/\S/), `${shown(words.trim())} stands outside of the tags.`);
  };
  while (at < text.length) {
    const start = text.indexOf("<", at);
    if (start !== at) {
      const words = text.slice(at, start < 0 ? text.length : start);
      write(spelled(words));
      if (start < 0) break;
      at = start;
    }
    const second = text.charCodeAt(at + 1);
    if (second === 33 || second === 63) {
      const aside = asides.find(([begin]) => text.startsWith(begin, at));
      if (aside) {
        const [begin, close] = aside, from = at + begin.length, end = text.indexOf(close, from);
        if (end < 0) no(at, `${begin} is never closed.`);
        if (close === "]]>") write(text.slice(from, end));
        at = end + close.length;
        continue;
      }
      const type = /<!DOCTYPE(?:[^[>]|\[[^\]]*\])*>/iy;
      type.lastIndex = at;
      if (type.test(text)) {
        at = type.lastIndex;
        continue;
      }
    }
    const closing = second === 47;
    let end = text.indexOf(">", at), sides: Side[] = none, empty = !closing && text.charCodeAt(end - 1) === 47;
    let name = end < 0 ? "" : text.slice(closing ? at + 2 : at + 1, empty ? end - 1 : end);
    if (badName.test(name)) {
      tag.lastIndex = at;
      const [whole, first = "", words, last] = tag.exec(text) ?? [];
      if (!whole || words && closing) no(at, `${shown(text.slice(at).split(/[\n>]/, 1)[0])} is no tag.`);
      end = tag.lastIndex - 1;
      name = first;
      empty = !!last;
      if (words) sides = sidesOf(words);
    }
    if (closing) {
      if (inner === top) no(at, `</${name}> closes nothing.`);
      if (inner.name !== name) no(at, `</${name}> closes the <${inner.name}> of line ${lineOf(text, inner.at)}.`);
      open.pop();
      inner = open[open.length - 1];
    } else {
      if (inner === top && top.kids.length) no(at, `<${name}> comes after the end.`);
      const node: Tag = { name, at, kids: none, words: "", sides };
      if (inner.kids === none) inner.kids = [];
      inner.kids.push(node);
      if (!empty) open.push(inner = node);
    }
    at = end + 1;
  }
  if (inner !== top) no(inner.at, `<${inner.name}> is never closed.`);
  if (!top.kids.length) no(0, "there is no tag.");
  return top.kids[0];
}

function typed(cells: Row) {
  const read = readers[kindOf(cells.length, i => cells[i])];
  return cells.map(words => words ? read(words) : null);
}

function add<T>(groups: Map<string, Group<T>>, name: string, i: number, item: T) {
  let group = groups.get(name);
  if (!group) groups.set(name, group = { owners: [], items: [], many: false });
  const { owners, items } = group;
  group.many ||= owners.at(-1) === i;
  owners.push(i);
  items.push(item);
}

function valuesOf(nodes: readonly Tag[]): unknown[] {
  const words = nodes.map(node => node.words.trim());
  if (nodes.every(node => node.kids === none && node.sides === none)) return typed(words);
  const records = nodes.map((): Record<string, unknown> => ({})), kids = new Map<string, Group<Tag>>(), sides = new Map<string, Group<string>>();
  for (let i = 0; i < nodes.length; i++) {
    for (const kid of nodes[i].kids) add(kids, kid.name, i, kid);
    for (const [name, value] of nodes[i].sides) add(sides, name, i, value);
  }
  const put = (name: string, owners: readonly number[], values: readonly unknown[], many = false) => {
    const key = name === "__proto__" ? "proto" : name, lists = many ? records.map((): unknown[] => []) : null;
    for (let i = 0; i < records.length; i++) records[i][key] = lists?.[i] ?? null;
    for (let n = 0; n < owners.length; n++) {
      if (lists) lists[owners[n]].push(values[n]);
      else records[owners[n]][key] = values[n];
    }
    for (const list of lists ?? []) withGaps(list);
  };
  for (const [name, { owners, items, many }] of sides) put(kids.has(name) ? "@" + name : name, owners, typed(items), many);
  for (const [name, { owners, items, many }] of kids) put(name, owners, valuesOf(items), many);
  if (words.some(Boolean)) put(kids.has("text") || sides.has("text") ? "@text" : "text", words.map((_, i) => i), typed(words));
  return records;
}

export function read(text: string, form: Form | "Auto", names: Titles) {
  text = text.replace(/^\ufeff/, "");
  const known = form === "Auto" ? formOf(text) : form;
  if (known === "JSON") return json(text);
  if (known === "XML") return valuesOf([tree(text)])[0];
  if (known === "CSV") return csv(text, names);
  throw "This text is neither JSON nor CSV nor XML";
}

export function mediaIn(value: unknown): string | null {
  if (value === null || typeof value !== "object") return null;
  if (Object.hasOwn(value, "resourceId")) return "texture" in value ? "a picture" : "a shape";
  if (Object.hasOwn(value, "sound") && Object.hasOwn(value, "voice")) return "a sound";
  for (const part of Object.values(value)) {
    const found = mediaIn(part);
    if (found) return found;
  }
  return null;
}

const wordsOf = (value: unknown) => value == null ? "" : typeof value === "object" ? JSON.stringify(value) : String(value);
const cellOf = (value: unknown) => {
  const words = wordsOf(value);
  return /[",\n\r]|^\s|\s$/.test(words) ? `"${words.replaceAll('"', '""')}"` : words;
};

function table(data: unknown) {
  if (typeof data === "string") return data;
  const items: readonly unknown[] = Array.isArray(data) ? data : [data], names = [...new Set(items.filter(isRecord).flatMap(item => Object.keys(item)))];
  const rows = items.map(item => names.length ? names.map(name => isRecord(item) ? item[name] : undefined) : Array.isArray(item) ? item : [item]);
  return (names.length ? [names, ...rows] : rows).map(row => row.map(cellOf).join(",") + "\n").join("");
}

export function written(ending: string, data: unknown) {
  return ending === "csv" ? table(data) : JSON.stringify(data, null, 2) + "\n";
}
