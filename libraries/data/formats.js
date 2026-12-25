import { any, boolean, color, literal, number, string, union, withGaps } from "@gemma/core";

export const forms = ["JSON", "CSV", "XML"];

const year = /^[12]\d{3}$/, truth = /^(?:true|false)$/i, shade = /^#(?:[\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i;
const plain = /^-?(?:(?:0|[1-9]\d{0,14})(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d{1,2})?$/;
const comma = /^-?(?:0|[1-9]\d{0,14})(?:,\d+)?$/;
export const clear = /^-?(?![1-9]\d{0,2},\d{3}$)(?:(?:0|[1-9]\d{0,14})(?:[.,]\d+)?|\.\d+)$/;
const decimals = { ";": comma, "\t": clear, "|": clear };

const near = 200;

function fault(text, at, words) {
  const start = text.lastIndexOf("\n", at - 1) + 1, end = text.indexOf("\n", at);
  let line = 1;
  for (let i = text.indexOf("\n"); i >= 0 && i < at; i = text.indexOf("\n", i + 1)) line++;
  const deep = (end < 0 ? text.length : end) - start > near ? `, character ${at - start + 1}` : "";
  return `Line ${line}${deep}: ${words}`;
}

const lineOf = (text, at) => fault(text, at, "").match(/\d+/)[0];
function shown(text) {
  const words = text.length > 24 ? text.slice(0, 24).toWellFormed() + "…" : text;
  return words.startsWith('"') ? words : `“${words}”`;
}

export function formOf(text) {
  const first = text.match(/^\s*(\S?)/)[1];
  if (first === "{" || first === "[") return "JSON";
  if (first === "<") return "XML";
  if (/[\n,;\t|]/.test(text.trim())) return "CSV";
  try {
    JSON.parse(text);
    return "JSON";
  } catch {}
}

export function placeOf(message) {
  const [, line, character = 0] = message?.match(/Line (\d+)(?:, character (\d+))?:/) ?? [];
  return line && { line: Number(line), character: Number(character) };
}

function mark(value) {
  if (Array.isArray(value)) return withGaps(value.map(mark));
  if (value !== null && typeof value === "object") for (const name of Object.keys(value)) {
    const part = value[name];
    if (part !== null && typeof part === "object") value[name] = mark(part);
  }
  return value;
}

function jsonFault(text) {
  const space = /[ \t\r\n]*/y, scalar = /"(?:[^"\\\x00-\x1f]|\\(?:["\\/bfnrt]|u[\da-fA-F]{4}))*"|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?(?![\w.+-])|(?:true|false|null)(?!\w)/y;
  const word = /[^\s,:[\]{}]+/y, open = [];
  const take = (kind, at) => (kind.lastIndex = at, kind.exec(text)?.[0] ?? "");
  const no = (at, words) => fault(text, at, words);
  const broken = at => text[at] === '"' ? no(at, 'this text has no closing " or a character that JSON does not know.')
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
    if (want === "next") {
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

function json(text) {
  let value;
  try {
    value = JSON.parse(text);
  } catch (error) {
    throw jsonFault(text) ?? String(error.message);
  }
  return text.includes("null") ? mark(value) : value;
}

const readers = {
  number: Number,
  comma: words => Number(words.replace(",", ".")),
  truth: words => words.length === 4,
  color: words => words.match(words.length < 6 ? /[\da-f]/gi : /[\da-f]{2}/gi).map(part => parseInt(part.padEnd(2, part), 16) / 255),
  glass: words => [...readers.color(words), 1].slice(0, 4),
  text: words => words,
};

const types = { number: number(), comma: number(), truth: boolean(), color: color(3), glass: color(4), text: string() };

export const typeOf = (kind, gaps) => gaps ? union(types[kind], literal(null)) : types[kind];

export function kindOf(count, cell, comma) {
  let filled = false;
  const all = kind => {
    for (let i = 0; i < count; i++) {
      const words = cell(i);
      if (words && !kind.test(words)) return false;
      filled ||= !!words;
    }
    return true;
  };
  const kind = all(plain) ? "number" : comma && all(comma) ? "comma" : all(truth) ? "truth" : all(shade) ? "color" : "text";
  if (!filled) return "text";
  if (kind === "color") for (let i = 0; i < count; i++) if ([5, 9].includes(cell(i)?.length)) return "glass";
  return kind;
}

function separatorOf(text) {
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

export function cellsOf(text, separator, { most = Infinity, blanks = false } = {}) {
  const rows = [], end = text.length, stop = separator.charCodeAt(0);
  let row = [], at = 0;
  while (at < end && rows.length < most) {
    let from = at, code = text.charCodeAt(at), cell;
    while (code === 32) code = text.charCodeAt(++from);
    if (code === 34) {
      cell = "";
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

const hasNames = row => row.some(cell => cell && !plain.test(cell)) && row.every(cell => !plain.test(cell) || year.test(cell));

export function columnsOf(names, word = "Column") {
  const taken = new Set();
  return names.map((name, i) => {
    const plain = name === "__proto__" ? "proto" : name.replace(/\s+/g, " ") || word + " " + i;
    let own = plain;
    for (let n = 1; taken.has(own); n++) own = plain + " " + n;
    taken.add(own);
    return own;
  });
}

export function firstRow(text) {
  const separator = separatorOf(text);
  try {
    const [row = []] = cellsOf(text, separator, { most: 1 });
    return { separator, names: hasNames(row) };
  } catch {
    return { separator, names: false };
  }
}

export const kindsOf = (width, rows, comma) => Array.from({ length: width }, (_, k) => kindOf(rows.length, i => rows[i][k], comma));

export function recordsOf(names, rows, kinds) {
  const columns = columnsOf(names), read = kinds.map(kind => readers[kind]);
  return rows.map(row => {
    const record = {};
    for (let k = 0; k < columns.length; k++) record[columns[k]] = row[k] ? read[k](row[k]) : null;
    return record;
  });
}

export function entryOf(text) {
  const kind = kindOf(1, () => text, clear);
  return text ? { type: types[kind], value: readers[kind](text) } : { type: any(), value: null };
}

export function blockOf(text) {
  if (!/[\n\t]/.test(text)) return [[text.trim()]];
  try {
    return cellsOf(text, "\t", { blanks: true });
  } catch {
    return text.split("\n").map(line => line.split("\t"));
  }
}

function csv(text, names) {
  const separator = separatorOf(text), rows = cellsOf(text, separator), [head = []] = rows;
  const titled = names === "Auto" ? hasNames(head) : names === "First row";
  if (titled) rows.shift();
  const width = rows.reduce((most, row) => Math.max(most, row.length), head.length);
  return recordsOf(Array.from({ length: width }, (_, k) => titled ? head[k] ?? "" : ""), rows, kindsOf(width, rows, decimals[separator]));
}

const none = Object.freeze([]);
const signs = { lt: "<", gt: ">", amp: "&", quot: '"', apos: "'" };
const spelled = text => text.includes("&") ? text.replace(/&(?:#x([\da-f]{1,6})|#(\d{1,7})|(\w+));/gi, (whole, hex, digits, name) => {
  if (name) return signs[name] ?? whole;
  const code = hex ? parseInt(hex, 16) : Number(digits);
  return code <= 0x10ffff ? String.fromCodePoint(code) : whole;
}) : text;

const asides = [["<!--", "-->"], ["<?", "?>"], ["<![CDATA[", "]]>"]];
const badName = /[\s="'&]|^!|^$/;

function sidesOf(words) {
  const sides = [];
  for (const [, name, a, b] of words.matchAll(/([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g))
    if (!/^xmlns(?::|$)/.test(name)) sides.push([name, spelled(a ?? b)]);
  return sides;
}

function tree(text) {
  const top = { kids: [], words: "", sides: none }, open = [top];
  const no = (at, words) => { throw fault(text, at, words); };
  const tag = /<\/?([^\s/<>="'&!?]+)((?:\s+[^\s=/<>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/y;
  let at = 0, inner = top;
  const write = words => {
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
    let end = text.indexOf(">", at), sides = none, empty = !closing && text.charCodeAt(end - 1) === 47;
    let name = end < 0 ? "" : text.slice(closing ? at + 2 : at + 1, empty ? end - 1 : end);
    if (badName.test(name)) {
      tag.lastIndex = at;
      const [whole, first, words, last] = tag.exec(text) ?? [];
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
      inner = open.at(-1);
    } else {
      if (inner === top && top.kids.length) no(at, `<${name}> comes after the end.`);
      const node = { name, at, kids: none, words: "", sides };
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

function typed(cells) {
  const read = readers[kindOf(cells.length, i => cells[i])];
  return cells.map(words => words ? read(words) : null);
}

function add(groups, name, i, item) {
  let group = groups.get(name);
  if (!group) groups.set(name, group = { owners: [], items: [], many: false });
  const { owners, items } = group;
  group.many ||= owners.at(-1) === i;
  owners.push(i);
  items.push(item);
}

function valuesOf(nodes) {
  const words = nodes.map(node => node.words.trim());
  if (nodes.every(node => node.kids === none && node.sides === none)) return typed(words);
  const records = nodes.map(() => ({})), kids = new Map(), sides = new Map();
  for (let i = 0; i < nodes.length; i++) {
    for (const kid of nodes[i].kids) add(kids, kid.name, i, kid);
    for (const [name, value] of nodes[i].sides) add(sides, name, i, value);
  }
  const put = (name, { owners, many }, values) => {
    const key = name === "__proto__" ? "proto" : name;
    for (const record of records) record[key] = many ? [] : null;
    for (let n = 0; n < owners.length; n++) {
      const record = records[owners[n]];
      if (many) record[key].push(values[n]);
      else record[key] = values[n];
    }
    if (many) for (const record of records) withGaps(record[key]);
  };
  for (const [name, group] of sides) put(kids.has(name) ? "@" + name : name, group, typed(group.items));
  for (const [name, group] of kids) put(name, group, valuesOf(group.items));
  if (words.some(Boolean)) put(kids.has("text") || sides.has("text") ? "@text" : "text", { owners: words.map((_, i) => i) }, typed(words));
  return records;
}

export function read(text, form, names) {
  text = text.replace(/^\ufeff/, "");
  const known = form === "Auto" ? formOf(text) : form;
  if (known === "JSON") return json(text);
  if (known === "XML") return valuesOf([tree(text)])[0];
  if (known === "CSV") return csv(text, names);
  throw "This text is neither JSON nor CSV nor XML.";
}

export function mediaIn(value) {
  if (value === null || typeof value !== "object") return null;
  if (Object.hasOwn(value, "resourceId")) return value.texture ? "a picture" : "a shape";
  if (Object.hasOwn(value, "sound") && Object.hasOwn(value, "voice")) return "a sound";
  for (const part of Object.values(value)) {
    const found = mediaIn(part);
    if (found) return found;
  }
  return null;
}

const wordsOf = value => value == null ? "" : typeof value === "object" ? JSON.stringify(value) : String(value);
const cellOf = value => {
  const words = wordsOf(value);
  return /[",\n\r]|^\s|\s$/.test(words) ? `"${words.replaceAll('"', '""')}"` : words;
};
const isRecord = value => value !== null && typeof value === "object" && !Array.isArray(value);

function table(data) {
  if (typeof data === "string") return data;
  const items = Array.isArray(data) ? data : [data], names = [...new Set(items.filter(isRecord).flatMap(Object.keys))];
  const rows = items.map(item => names.length ? names.map(name => isRecord(item) ? item[name] : undefined) : Array.isArray(item) ? item : [item]);
  return (names.length ? [names, ...rows] : rows).map(row => row.map(cellOf).join(",") + "\n").join("");
}

export function written(ending, data) {
  return ending === "csv" ? table(data) : JSON.stringify(data, null, 2) + "\n";
}
