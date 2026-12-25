import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { root } from "./source.js";

export const folder = join(root, "docs");
export const anchorOf = words => words.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-|-$/g, "");
const bare = text => text.replace(/`/g, "").replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").trim();
const nameIn = heading => heading.match(/^(\.?[a-z][\w]*(?:\.\w+)*)(?=\(|$)/)?.[1];

function blockOf(line, body, at) {
  const [kind = "", ...words] = line.replace(/^`+/, "").match(/(?:[^\s"]|"[^"]*")+/g) ?? [];
  const options = words.filter(word => word.includes("=")).map(word => word.split(/=(.*)/s));
  const read = text => { try { return JSON.parse(text); } catch { return text; } };
  return {
    kind, body, line: at, path: words.filter(word => !word.includes("=")).join(" "),
    options: Object.fromEntries(options.map(([key, value]) => [key, read(value)])),
  };
}

function read(lines, page, first = 1) {
  let open = null;
  lines.forEach((text, i) => {
    const line = first + i;
    if (open) {
      if (text.trimEnd() === open.fence) {
        const block = blockOf(open.text, open.body, open.line);
        page.blocks.push(block);
        if (block.kind === "md") read(open.body, page, open.line + 1);
        open = null;
      } else open.body.push(text);
      return;
    }
    if (text.startsWith("```")) return void (open = { text, line, body: [], fence: text.match(/^`+/)[0] });
    if (line < 4 && text.startsWith("after:")) page.after = text.slice(6).split(",").map(name => name.trim());
    const heading = text.match(/^(#+) (.*)/);
    if (heading) {
      const words = bare(heading[2]);
      page.headings.push({ level: heading[1].length, words, line, anchor: anchorOf(words), name: nameIn(words) });
    }
    const cell = text.match(/^\| ((?:`[^`]+`(?:, )?)+) \|/);
    if (cell) for (const [, name] of cell[1].matchAll(/`([^`]+)`/g)) page.rows.push({ name: nameIn(name) ?? name, line });
    page.prose.push({ text, line });
  });
  if (open) page.open = open.line;
  return page;
}

const parse = file => read(readFileSync(join(folder, file), "utf8").split("\n"), { file, headings: [], blocks: [], prose: [], rows: [], after: [] });

export const pages = readdirSync(folder).filter(name => name.endsWith(".md")).map(file => parse(file));
