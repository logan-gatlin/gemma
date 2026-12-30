const FENCE = /^(`{3,}|~{3,})\s*(.*)$/, HEADING = /^(#{1,6})\s+(.+?)\s*#*$/, ITEM = /^( *)([-*+]|\d+[.)])( +|$)/, QUOTE = /^ {0,3}> ?/, RULE = /^ {0,3}(?:\*\s*){3,}$|^ {0,3}(?:-\s*){3,}$|^ {0,3}(?:_\s*){3,}$/;
const blank = line => !line.trim();

export function inline(text, line) {
  const parts = [];
  let plain = "";
  const put = part => {
    if (plain) parts.push(plain);
    plain = "";
    if (part) parts.push(part);
  };
  for (let i = 0; i < text.length;) {
    const rest = text.slice(i);
    let match;
    if ((match = /^\\([\\`*_{}[\]()#+.!|>~-])/.exec(rest))) plain += match[1];
    else if ((match = /^(`+)([\s\S]*?[^`])\1(?!`)/.exec(rest))) put({ type: "code", line, text: match[2].replace(/^ (.*) $/s, "$1") });
    else if ((match = /^(!?)\[((?:[^[\]\\]|\\.|`[^`]*`|\[[^\]]*\])*)\]\(\s*(\S+?)\s*(?:"([^"]*)")?\)/.exec(rest))) put({ type: match[1] ? "image" : "link", line, to: match[3], title: match[4], children: inline(match[2], line) });
    else if ((match = /^(\*\*|__)(?=\S)([\s\S]*?\S)\1/.exec(rest))) put({ type: "strong", children: inline(match[2], line) });
    else if ((match = /^([*_])(?=\S)([\s\S]*?\S)\1(?!\w)/.exec(rest)) && !(match[1] === "_" && /\w$/.test(text.slice(0, i)))) put({ type: "em", children: inline(match[2], line) });
    else if ((match = /^<(https?:\/\/[^>\s]+)>/.exec(rest))) put({ type: "link", line, to: match[1], children: [match[1]] });
    else if ((match = /^(?: {2,}|\\)\n/.exec(rest))) put({ type: "break" });
    else {
      match = [rest[0] === "\n" ? " " : rest[0]];
      plain += match[0];
    }
    line += rest.slice(0, match[0].length).split("\n").length - 1;
    i += match[0].length;
  }
  put();
  return parts;
}

export const words = parts => parts.map(part => typeof part === "string" ? part : part.type === "break" ? " " : part.text ?? words(part.children)).join("");

function cells(row, line) {
  const found = [""], letters = [...row.trim().replace(/^\|/, "").replace(/(?<!\\)\|$/, "")];
  let coded = false;
  for (const [i, letter] of letters.entries()) {
    if (letter === "`") coded = !coded;
    if (letter === "|" && !coded && letters[i - 1] !== "\\") found.push("");
    else found[found.length - 1] += letter;
  }
  return Object.assign(found.map(cell => inline(cell.trim(), line)), { line });
}

const record = value => value !== null && typeof value === "object" && !Array.isArray(value);
function picture(block) {
  const match = /^(?:plan\s+)?(?:js|ts|wgsl)\s+drawn(?:\s+(.*))?$/.exec(block.info);
  if (!match) return;
  try {
    const value = JSON.parse(match[1] ?? "{}"), states = Array.isArray(value) ? value : [value];
    if (!states.length) throw new Error("Give at least one state to draw");
    for (const state of states) {
      if (!record(state)) throw new Error("A state must be an object");
      for (const [key, item] of Object.entries(state)) {
        if (key === "args" || key === "values" || key === "inputs") {
          if (!record(item)) throw new Error(`${key} must be an object`);
        } else if (key === "output") {
          if (typeof item !== "string" || !item) throw new Error("Give an output name");
        } else if (key === "at") {
          if (!Number.isFinite(item) || item < 0) throw new Error("Give a time in seconds");
        } else throw new Error(`Unknown picture option “${key}”`);
      }
    }
    block.drawn = states;
  } catch (error) { block.wrong = error.message; }
}

export function blocks(lines, first = 1) {
  const found = [];
  let i = 0;
  const line = () => first + i;
  while (i < lines.length) {
    const text = lines[i], next = lines[i + 1] ?? "";
    let match;
    if (blank(text)) i++;
    else if ((match = FENCE.exec(text))) {
      const [, fence, info] = match, at = line(), body = [];
      const shut = new RegExp(`^${fence[0]}{${fence.length},}\\s*$`);
      i++;
      while (i < lines.length && !shut.test(lines[i])) body.push(lines[i++]);
      const open = i++ >= lines.length, [kind] = info.trim().split(/\s/);
      found.push({ type: "fence", line: at, kind, info: info.trim(), body, open });
      picture(found.at(-1));
    } else if ((match = HEADING.exec(text))) {
      found.push({ type: "heading", line: line(), level: match[1].length, children: inline(match[2], line()) });
      i++;
    } else if (RULE.test(text)) {
      found.push({ type: "rule", line: line() });
      i++;
    } else if (QUOTE.test(text)) {
      const at = line(), inner = [];
      while (i < lines.length && QUOTE.test(lines[i])) inner.push(lines[i++].replace(QUOTE, ""));
      found.push({ type: "quote", line: at, children: blocks(inner, at) });
    } else if (text.includes("|") && /^[\s|:-]+$/.test(next) && next.includes("-") && next.includes("|")) {
      const table = { type: "table", line: line(), head: cells(text, line()), rows: [] };
      i += 2;
      for (; i < lines.length && lines[i].includes("|") && !blank(lines[i]); i++) table.rows.push(cells(lines[i], line()));
      found.push(table);
    } else if ((match = ITEM.exec(text))) {
      const list = { type: "list", line: line(), ordered: /\d/.test(match[2]), start: parseInt(match[2]) || 1, items: [] }, [, indent] = match;
      while (i < lines.length && (match = ITEM.exec(lines[i])) && match[1].length <= indent.length + 1 && /\d/.test(match[2]) === list.ordered) {
        const at = line(), room = match[0].length, item = [lines[i++].slice(room)];
        while (i < lines.length && (blank(lines[i]) ? !blank(lines[i + 1] ?? "") && /^ +/.exec(lines[i + 1])?.[0].length >= room : /^ */.exec(lines[i])[0].length >= Math.min(room, 2) || !blank(lines[i - 1]) && !ITEM.test(lines[i]) && !HEADING.test(lines[i]) && !FENCE.test(lines[i]))) item.push(lines[i++].replace(new RegExp(`^ {0,${room}}`), ""));
        list.items.push(blocks(item, at));
        while (i < lines.length && blank(lines[i]) && ITEM.test(lines[i + 1] ?? "")) i++;
      }
      found.push(list);
    } else {
      const at = line(), body = [];
      while (i < lines.length && !blank(lines[i]) && !(body.length && (FENCE.test(lines[i]) || HEADING.test(lines[i]) || QUOTE.test(lines[i]) || ITEM.test(lines[i])))) body.push(lines[i++].replace(/^ +/, ""));
      found.push({ type: "text", line: at, children: inline(body.join("\n").trimEnd(), at) });
    }
  }
  return found;
}

export function markdown(source) {
  const lines = source.replace(/\r\n?/g, "\n").split("\n"), front = {};
  let from = 0;
  if (lines[0] === "---") {
    from = lines.indexOf("---", 1) + 1;
    for (const line of lines.slice(1, from - 1)) {
      const [, key, value] = /^(\w+):\s*(.*)$/.exec(line) ?? [];
      if (key) front[key] = value;
    }
  }
  return { front, blocks: blocks(lines.slice(from), from + 1) };
}
