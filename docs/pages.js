import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { blocks, inline, markdown, words } from "./markdown.js";

export const folder = import.meta.dir;
const OWNER = { Tool: "p.", Method: "." }, SIGN = /^\.?[a-zA-Z_$][\w$.]*(\(.*\))?$/;
const slug = text => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");
const named = (text, level) => /^\.?[a-zA-Z_$][\w$.]*\(.*\)$/.test(text) || level > 2 && /^[a-z_$][\w$]*(\.[\w$]+)*$/.test(text);
export const keyOf = text => text.replace(/\(.*$/, "");

export function aim(to) {
  const [, page, id] = /^(?:([\w-]+)\.md)?(?:#(.+))?$/.exec(to) ?? [];
  return page || id ? { page, id } : null;
}

export const fileOf = value => typeof value === "string" ? /^@([\w/-]+\.\w+)$/.exec(value)?.[1] : undefined;
export const projectAt = (path, from = folder) => path ? [join(from, "examples", path), resolve(import.meta.dir, "../website/make", path)].find(place => existsSync(join(place, "workspace.json"))) : undefined;

function parted(text) {
  const found = [""];
  let depth = 0, quote = "";
  for (const letter of text) {
    if (quote) quote = letter === quote ? "" : quote;
    else if (letter === '"') quote = letter;
    else if ("([{".includes(letter)) depth++;
    else if (")]}".includes(letter)) depth--;
    if (letter === "," && !depth && !quote) found.push(""); else found[found.length - 1] += letter;
  }
  return found.map(part => part.trim());
}

function value(text) {
  try { return JSON.parse(text); } catch {}
  const [, inner] = /^'(.*)'$/.exec(text) ?? [];
  if (inner !== undefined) return inner;
  if (/^[[{]/.test(text)) throw `${text} is not written like a JavaScript value`;
  return text;
}

function given(line) {
  const names = [], values = {};
  for (let i = 0; i < line.length;) {
    if (/\s/.test(line[i])) { i++; continue; }
    let depth = 0, quote = "", at = i;
    for (; i < line.length && (depth || quote || !/\s/.test(line[i])); i++) {
      if (quote) quote = line[i] === "\\" ? (i++, quote) : line[i] === quote ? "" : quote;
      else if (`"'`.includes(line[i])) quote = line[i];
      else if ("[{".includes(line[i])) depth++;
      else if ("]}".includes(line[i])) depth--;
    }
    const part = line.slice(at, i), [, key, told] = /^([\w$.-]+)=(.*)$/s.exec(part) ?? [];
    if (key) values[key] = value(told);
    else names.push(value(part));
  }
  return { path: names.join(" "), values };
}

const rows = {
  node: given,
  graph(row) {
    const [, from, out, to, into] = /^\s*(\S+)\.(\S+)\s*->\s*(\S+)\.(\S+)\s*$/.exec(row) ?? [];
    if (from) return { from: { node: from, port: out }, to: { node: to, port: into } };
    const [, id, told] = /^\s*([\w-]+):\s*(.+)$/.exec(row) ?? [];
    if (!id) throw "a line here is either “name: node” or “name.port -> name.port”.";
    return { id, ...given(told) };
  },
  ticks(row) {
    const [, port, told] = /^\s*(\w+)\s*=\s*(.*)$/.exec(row) ?? [];
    if (!port) throw "a line here is “port = value, value, …”.";
    return { port, values: parted(told).map(part => part === "-" ? null : value(part)) };
  },
  fit(row) {
    const pair = row.split("->").map(part => part.trim());
    if (pair.length !== 2 || !pair.every(Boolean)) throw "a line here is “kind() -> kind()”.";
    return { pair };
  },
  exports: row => ({ names: row.trim().split(/\s+/) }),
  repair: (row, line) => ({ said: inline(row.trim(), line) }),
  files(row, line) {
    const [, room, name, said = ""] = /^(\s*)(.*?)(?: {2,}(.*))?$/.exec(row);
    return { deep: Math.floor(room.length / 2), name, said: inline(said, line) };
  },
};

function told(line, make) {
  try { return { line, ...make() }; } catch (error) {
    if (typeof error !== "string") throw error;
    return { line, wrong: error };
  }
}

function fence(block) {
  const { kind, info, body, line, open } = block, read = Object.hasOwn(rows, kind) && rows[kind];
  if (open) block.wrong = "this block has no end. Close it with ``` on a line of its own.";
  else Object.assign(block, told(line, () => given(info.slice(kind.length))));
  if (read) block.rows = body.flatMap((row, i) => row.trim() ? told(line + 1 + i, () => read(row, line + 1 + i)) : []);
  if (kind === "md") block.children = blocks(body, line + 1);
}

function* every(blocks) {
  for (const block of blocks) {
    if (block.type === "fence") fence(block);
    yield block;
    if (block.type === "list") yield* every(block.items.flat());
    else if (block.type === "quote" || block.kind === "md") yield* every(block.children);
  }
}

function* within(parts) {
  for (const part of parts) if (typeof part !== "string") {
    yield part;
    yield* within(part.children ?? []);
  }
}

const spoken = ({ type, children, head, rows }) => type === "heading" || type === "text" ? children : type === "table" ? [head, ...rows].flat(2) : type === "fence" ? (rows ?? []).flatMap(({ said }) => said ?? []) : [];

function page(file) {
  const { front, blocks } = markdown(readFileSync(file, "utf8")), all = [...every(blocks)];
  const [title, second] = blocks[0]?.type === "heading" && blocks[0].level === 1 ? blocks : [], lead = second?.type === "text" ? second : null;
  const headings = blocks.filter(block => block.type === "heading" && block !== title), tables = blocks.filter(({ type }) => type === "table"), ids = new Set();
  const marked = text => {
    let id = slug(text) || "part";
    while (ids.has(id)) id += "-2";
    ids.add(id);
    return id;
  };
  for (const block of all) if (block.type === "heading") {
    const said = words(block.children);
    Object.assign(block, { said, name: named(said, block.level) ? keyOf(said) : undefined });
  }
  for (const block of headings) block.id = marked(block.said);
  for (const { head, rows } of tables) {
    const owner = OWNER[words(head[0])] ?? "";
    for (const row of rows) {
      const signs = row[0].filter(part => typeof part !== "string" || !/^[\s,]*$/.test(part)).map(({ type, text }) => type === "code" && SIGN.test(text) && !/^\.\w+$/.test(text) && (text.startsWith(owner) ? "" : owner) + text);
      if (signs.length && signs.every(Boolean)) Object.assign(row, { id: marked(keyOf(signs[0])), signs, said: words(row[1] ?? []) });
    }
  }
  return {
    file, slug: basename(file, ".md"), after: (front.after ?? "").split(",").map(name => name.trim().replace(/\.md$/, "")).filter(Boolean),
    title: title && words(title.children), lead, blocks: blocks.slice(title ? lead ? 2 : 1 : 0), headings, tables, ids,
    fences: all.filter(({ type }) => type === "fence"), parts: all.flatMap(block => [...within(spoken(block))]), said: all.map(block => words(spoken(block))).join("\n"),
  };
}

export const pages = (from = folder) => new Map(readdirSync(from).filter(file => file.endsWith(".md")).map(file => [basename(file, ".md"), page(join(from, file))]));

export function contents(index) {
  const groups = [];
  for (const block of index.blocks) {
    if (block.type === "heading") groups.push({ title: block.said, id: block.id, pages: [] });
    if (block.type === "list" && groups.length) for (const [item] of block.items) {
      const [link, ...rest] = item.children, slug = aim(link.to ?? "")?.page;
      if (slug) groups.at(-1).pages.push({ slug, title: words(link.children), said: words(rest).trim() });
    }
  }
  return groups;
}
