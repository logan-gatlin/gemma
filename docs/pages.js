import { readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { inline, markdown, words } from "./markdown.js";

export const folder = import.meta.dir;
const OWNER = { Function: "", Type: "", Method: "." }, CALL = /^\.?[a-zA-Z_$][\w$.]*(?:<.*>(?:\(.*\))?|\(.*\))$/, NAME = /^\.?[a-zA-Z_$][\w$]*(\.[\w$]+)*$/;
const slugged = text => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");
export const keyOf = sign => sign.replace(/[<(].*$/s, "");

export function aim(to) {
  const [, page, id] = /^(?:([\w-]+)\.md)?(?:#(.+))?$/.exec(to) ?? [];
  return page || id ? { page, id } : null;
}

const planned = (line, at, language) => {
  const typed = language === "ts" || language === "js" && /^\s*(?:\/\*|\*)/.test(line);
  const mark = typed ? "  | " : " | ", split = line.indexOf(mark);
  if (split < 0 || !line.slice(0, split).trim()) return { code: line };
  return { code: line.slice(0, split).trimEnd(), told: inline(line.slice(split + mark.length).trim(), at) };
};
function fence(block) {
  if (block.kind === "plan" || !block.drawn) block.path = /^\S+\s+(\S+)/.exec(block.info)?.[1];
  if (block.open) block.wrong = "this block has no end. Close it with ``` on a line of its own.";
  if (block.kind === "plan") block.rows = block.body.map((line, i) => planned(line, block.line + 1 + i, block.path));
}

export function* every(blocks) {
  for (const block of blocks) {
    if (block.type === "fence") fence(block);
    yield block;
    if (block.type === "list") yield* every(block.items.flat());
    if (block.type === "quote") yield* every(block.children);
  }
}
export function* within(parts) {
  for (const part of parts) if (typeof part !== "string") {
    yield part;
    yield* within(part.children ?? []);
  }
}
export const spoken = ({ type, children, head, rows }) => type === "heading" || type === "text" ? children : type === "table" ? [head, ...rows].flat(2) : type === "fence" ? (rows ?? []).flatMap(({ told }) => told || []) : [];

function page(file) {
  const source = readFileSync(file, "utf8"), { blocks } = markdown(source), all = [...every(blocks)], ids = new Set();
  const [title, second] = blocks[0]?.type === "heading" && blocks[0].level === 1 ? blocks : [], lead = second?.type === "text" ? second : undefined;
  const marked = text => {
    let id = slugged(text) || "part";
    while (ids.has(id)) id += "-2";
    ids.add(id);
    return id;
  };
  const parts = [{ ahead: [], rows: [] }];
  for (const block of blocks.slice(title ? lead ? 2 : 1 : 0)) {
    const part = parts.at(-1), row = part.rows.at(-1);
    if (block.type === "heading") {
      const said = words(block.children);
      if (block.level === 2) parts.push({ title: said, line: block.line, id: marked(said), ahead: [], rows: [] });
      else {
        const [first] = block.children, name = CALL.test(said) || NAME.test(said) ? keyOf(said) : undefined;
        part.rows.push({ said, name, line: block.line, id: first.type === "link" ? undefined : marked(name ?? said), to: first.type === "link" ? first.to : undefined, more: [] });
      }
    } else if (row) {
      if (block.type === "table" && words(block.head[0]) === "Field" && NAME.test(row.said) && row.name && !row.to) block.record = row.name;
      if (!row.told && !row.more.length && block.type === "text") row.told = block; else row.more.push(block);
    } else part.ahead.push(block);
  }
  for (const { ahead } of parts) for (const { type, children } of ahead) if (type === "text") for (const part of children) if (part.type === "strong") part.id = marked(words(part.children));
  for (const table of all) if (table.type === "table") {
    const owner = table.record ? table.record + "." : OWNER[words(table.head[0])];
    if (owner !== undefined) for (const row of table.rows) {
      const signs = row[0].filter(part => typeof part !== "string" || !/^[\s,]*$/.test(part)).map(({ type, text }) => type === "code" && (CALL.test(text) || NAME.test(text)) && (text.startsWith(owner) ? "" : owner) + text);
      if (signs.length && signs.every(Boolean)) Object.assign(row, { id: marked(keyOf(signs[0])), signs, said: words(row[1] ?? []) });
    }
  }
  return { file, slug: basename(file, ".md"), long: source.length, title: title && words(title.children), lead, parts, ids, all, fences: all.filter(({ type }) => type === "fence"), inner: all.flatMap(block => [...within(spoken(block))]) };
}

export const pages = (from = folder) => new Map(readdirSync(from).filter(file => file.endsWith(".md")).map(file => [basename(file, ".md"), page(join(from, file))]));

export const contents = ({ parts }) => parts.filter(({ title }) => title).map(({ title, id, ahead }) => {
  const links = ahead.filter(({ type }) => type === "list").flatMap(({ items }) => items).map(([{ children: [link, ...rest] }]) => ({ slug: aim(link.to ?? "")?.page, title: words(link.children), said: words(rest).trim() }));
  return { title, id, links, pages: [{ slug: `${id}_intro` }, ...links] };
});
