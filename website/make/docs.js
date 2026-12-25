import { existsSync, readdirSync } from "node:fs";
import { basename, join } from "node:path";
import { el, html, plug } from "../site/docs/card.js";
import { code, fresh } from "../site/docs/code.js";
import { cut } from "../site/docs/engine/script.js";
import { NARROW } from "../site/docs/floor.js";
import { mapped } from "../site/docs/json.js";
import { reason, reel, running } from "../site/docs/runs.js";
import { face } from "./faces.js";
import { at, homes, source, text } from "./kinds.js";
import { markdown, words } from "./markdown.js";
import { plugs } from "./plugs.js";

const ending = process.env.GEMMA_ENDING ?? "";
export const home = ending ? "index" + ending : "./";
const raw = text => ({ raw: text }), list = value => value ? value.split(",").map(part => part.trim()).filter(Boolean) : [];
export const slug = text => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");
const isName = (text, level) => /^\.?[a-zA-Z_$][\w$.]*\(.*\)$/.test(text) || level > 2 && /^[a-z_$][\w$]*(\.[\w$]+)*$/.test(text);
const keyOf = text => text.replace(/\(.*$/, "");
const LIVE = new Set(["step", "bench", "node", "project", "graph", "ticks", "shader"]), OWNER = { Tool: "p.", Method: "." };
const quoted = text => `“${text}”`;
const KINDS = ["number()", "string()", "boolean()", "any()", "vector(2)", "vector(3)", "color(3)", "color(4)", "array(number())", "array(string())", "array(vector(3))", "transform(3)", "texture()", "sound()", "mesh({ position: vector(3) })"];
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

const shown = new Map();
for (const [node, { family, file }] of homes) {
  const [, name] = /^  (?:.*,\s*)?name:\s*"([^"]+)"/m.exec(text(file)) ?? [];
  if (name && !shown.has(name)) shown.set(name, `@gemma/${family}#${node}`);
}

function value(text) {
  try { return JSON.parse(text); } catch {}
  const [, inner] = /^'(.*)'$/.exec(text) ?? [];
  if (inner !== undefined) return inner;
  if (/^[[{]/.test(text)) throw `${text} is not written like a JavaScript value`;
  return text;
}

export function given(line) {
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
  return { names, values };
}

class Page {
  constructor(docs, file) {
    Object.assign(this, { docs, file, slug: basename(file, ".md"), examples: [], troubles: [] });
    const { front, blocks } = markdown(text(file));
    this.after = list(front.after).map(name => name.replace(/\.md$/, ""));
    const [title, lead] = blocks[0]?.type === "heading" && blocks[0].level === 1 ? [blocks[0], blocks[1]] : [null, null];
    this.title = title ? words(title.children) : this.slug;
    this.lead = lead?.type === "text" ? lead : null;
    this.blocks = blocks.slice(title ? this.lead ? 2 : 1 : 0);
    for (let i = 0; i < this.blocks.length; i++) if (this.blocks[i].type === "heading") {
      let next = i + 1;
      while (this.blocks[next]?.type === "fence" && (LIVE.has(this.blocks[next].kind) || next > i + 1 && this.blocks[next].kind === "js")) next++;
      if (next === i + 1 || this.blocks[next]?.type !== "text") continue;
      const [first] = this.blocks.splice(next, 1);
      first.ahead = true;
      this.blocks.splice(i + 1, 0, first);
    }
    const used = new Set();
    for (const block of blocks) if (block.type === "heading" && block !== title) {
      const said = words(block.children);
      let id = slug(said) || "part";
      while (used.has(id)) id += "-2";
      used.add(id);
      Object.assign(block, { id, said, name: isName(said, block.level) ? keyOf(said) : undefined });
    }
    for (const table of this.blocks) if (table.type === "table") {
      const owner = OWNER[words(table.head[0])] ?? "";
      for (const row of table.rows) {
        const parts = row[0].filter(part => typeof part !== "string" || !/^[\s,]*$/.test(part)), signs = parts.map(part => part.type === "code" && /^\.?[a-zA-Z_$][\w$.]*(\(.*\))?$/.test(part.text) && !/^\.\w+$/.test(part.text) && (part.text.startsWith(owner) ? "" : owner) + part.text);
        if (!signs.length || !signs.every(Boolean)) continue;
        let id = slug(keyOf(signs[0]));
        while (used.has(id)) id += "-2";
        used.add(id);
        Object.assign(row, { id, signs, said: words(row[1] ?? []) });
      }
    }
    this.ids = used;
  }

  next() { return "x" + (this.count = (this.count ?? 0) + 1); }
  get to() { return this.slug === "index" ? home : this.slug + ending; }

  wrong(line, ...said) {
    this.troubles.push(`${this.place(line)}: ${said.map(part => typeof part === "string" ? part : words([part])).join("")}`);
    if (typeof said[0] === "string") said[0] = said[0][0].toUpperCase() + said[0].slice(1);
    return el("p", { class: "wrong", role: "note" }, el("strong", null, this.place(line)), " ", said);
  }
  place(line) { return `docs/${basename(this.file)}, line ${line}`; }

  inline(parts, line, inside) {
    return parts.map(part => {
      if (typeof part === "string") return part;
      if (part.type === "break") return el("br");
      if (part.type === "code") return this.coded(part.text, inside);
      if (part.type === "link") return this.link(part, line);
      if (part.type === "image") return this.picture(part, line);
      return el(part.type, null, this.inline(part.children, line, inside));
    });
  }

  coded(text, inside) {
    const { names } = this.docs, call = /^(\.?[\w$]+(?:\.[\w$]+)*)(?:\(|$)/.exec(text)?.[1], key = call && Object.hasOwn(names, call) ? call : undefined;
    if (!key || inside) return el("code", { "data-word": text }, text);
    return el("a", { class: "name", href: names[key].to, "data-name": key, "data-word": text }, el("code", null, text));
  }

  link({ to, children }, line) {
    const inner = this.inline(children, line, true);
    if (/^https?:/.test(to)) return el("a", { href: to }, inner);
    if (to.startsWith("at:")) return el("button", { class: "at", type: "button", "data-word": to.slice(3) }, inner);
    const [file, id] = to.split("#"), page = file ? this.docs.pages.get(basename(file, ".md")) : this;
    if (!page) {
      const planned = this.docs.planned.has(basename(file, ".md"));
      if (!planned) this.troubles.push(`${this.place(line)}: there is no page ${file}`);
      return el("span", { class: planned ? "planned" : "lost", title: planned ? "This page is not written yet." : `${this.place(line)}: there is no page ${file}` }, inner);
    }
    if (id && !page.ids.has(id)) {
      this.troubles.push(`${this.place(line)}: ${basename(page.file)} has no heading #${id}`);
      return el("span", { class: "lost", title: `${this.place(line)}: ${basename(page.file)} has no heading #${id}` }, inner);
    }
    return el("a", { href: (page === this ? "" : page.to) + (id ? "#" + id : page === this ? "#" : ""), "data-peek": "" }, inner);
  }

  picture({ to, children }, line) {
    const from = join(source(), to);
    if (!existsSync(from)) return this.wrong(line, `there is no picture ${to}`);
    this.docs.files.set("docs/" + to, { from });
    return el("img", { src: to, alt: words(children), loading: "lazy" });
  }

  example(path, line) {
    const file = join(source(), "examples", path + ".js");
    if (existsSync(file)) {
      const kind = basename(path).replace(/-\d+$/, "");
      return { kind, title: `nodes/${kind}.js`, source: text(file), own: true, path };
    }
    if (existsSync(join(source(), "examples", path + ".wgsl"))) return { kind: shown.get("Shader"), title: "Code in the Shader", source: this.kept(path + ".wgsl"), own: false, slot: "source", language: "wgsl", path };
    const kind = shown.get(path) ?? [...homes].filter(([node]) => node === path).map(([node, { family }]) => `@gemma/${family}#${node}`)[0];
    if (!kind) return { problem: this.wrong(line, `there is no example docs/examples/${path}.js and no node called ${quoted(path)}.`) };
    return { kind, title: path, source: text(homes.get(kind.split("#")[1]).file), own: false, path };
  }

  kept(file) { return text(join(source(), "examples", file)).trimEnd() + "\n"; }
  filed(values) {
    return Object.fromEntries(Object.entries(values).map(([name, value]) => {
      if (typeof value !== "string" || !/^@[\w/-]+\.\w+$/.test(value)) return [name, value];
      if (!existsSync(join(source(), "examples", value.slice(1)))) throw `there is no file docs/examples/${value.slice(1)}.`;
      return [name, this.kept(value.slice(1)).trimEnd()];
    }));
  }

  async block(block) {
    switch (block.type) {
      case "heading": {
        const { level, id, line, said = words(block.children), name = isName(said, level) } = block, inner = name ? this.signature(said) : this.inline(block.children, line, true);
        return el("h" + Math.min(4, level), { id, class: name ? "defines" : undefined }, id ? el("a", { href: "#" + id }, inner) : inner);
      }
      case "text": return el("p", { "data-ahead": block.ahead ? "" : undefined }, this.inline(block.children, block.line));
      case "rule": return el("hr");
      case "quote": return el("blockquote", null, await this.all(block.children));
      case "list": return el(block.ordered ? "ol" : "ul", { start: block.start > 1 ? block.start : undefined }, await Promise.all(block.items.map(async item => el("li", null, item.length === 1 && item[0].type === "text" ? this.inline(item[0].children, item[0].line) : await Promise.all(item.map((part, i) => part.type === "text" && !i ? el("span", null, this.inline(part.children, part.line)) : this.block(part)))))));
      case "table": return this.table(block);
      case "fence": return this.fence(block);
    }
  }
  all(blocks) { return Promise.all(blocks.map(block => this.block(block))); }

  signature(said) {
    const [, name, rest = ""] = /^([\w$.]+)(.*)$/.exec(said) ?? [, said];
    return [el("b", null, name), rest && el("span", null, rest)];
  }

  table({ head, rows, line }) {
    const rings = { orange: "required", green: "override", violet: "output", "no color": "optional" }, ringed = head[0] && words(head[0]) === "Ring";
    return el("div", { class: "scroll" }, el("table", null, el("thead", null, el("tr", null, head.map(cell => el("th", null, this.inline(cell, line))))),
      el("tbody", null, rows.map(row => el("tr", { id: row.id }, row.map((cell, i) => el("td", null, ringed && !i && rings[words(cell)] && el("span", { class: "node ring" }, el("span", { class: "jack", "data-role": rings[words(cell)] })), this.inline(cell, line))))))));
  }

  async fence(block) {
    const { kind, line, info, open } = block;
    if (open) return this.wrong(line, "this block has no end. Close it with ``` on a line of its own.");
    const known = { step: this.step, bench: this.bench, node: this.node, js: this.js, project: this.project, panel: this.panel, graph: this.graph, files: this.listed, terminal: this.terminal, fit: this.fit, ticks: this.ticks, repair: this.repair, exports: this.exported, shader: this.shader, wgsl: this.wgsl, json: this.json, md: this.md }[kind];
    if (!known) return this.wrong(line, `there is no block called ${quoted(kind)}.`);
    try {
      return await known.call(this, block, given(info.slice(kind.length)));
    } catch (error) {
      if (typeof error !== "string") throw error;
      return this.wrong(line, error);
    }
  }

  async live(block, { names: [path], values }, role) {
    const { line } = block, { at: time = 0, ...own } = values, found = this.example(path, line);
    if (found.problem) return found.problem;
    const { kind, title, source, own: ours, slot, language } = found, example = { id: this.next(), role, path, title, time, nodes: [{ id: "a", kind, values: { ...slot && { [slot]: source.trimEnd() }, ...this.filed(own) } }], cables: [], files: ours ? { [kind + ".js"]: source } : {}, source, own: ours, slot, language };
    const before = role === "step" && this.examples.findLast(({ role, nodes }) => role === "step" && nodes[0].kind === kind);
    if (role === "step") example.fresh = [...fresh(before?.source ?? "", source)];
    this.examples.push(example);
    const drawn = await face({ nodes: example.nodes, files: example.files, time });
    const troubles = this.troubled(line, drawn), marks = new Set(example.fresh);
    return [troubles,
      marks.size > 0 && el("pre", { class: "news print", "data-for": example.id, "aria-label": "New lines" }, el("code", null, code(source, { names: this.docs.names }).filter((_, i) => marks.has(i + 1)))),
      el("figure", { class: "example", id: example.id, "data-role": role },
        el("div", { class: "bed" }, el("div", { class: "fit" }, Object.values(drawn.cards ?? {}).map(({ html }) => raw(html)))),
        el("div", { class: "glass" }, el("div", { class: "tabs" }, el("b", null, title)),
          el("pre", { class: "code" }, el("code", null, code(source, { names: this.docs.names, fresh: marks, language })))))];
  }

  troubled(line, { problem, faults, strange, cards, pictures = {} }) {
    for (const [name, bytes] of Object.entries(pictures)) this.docs.files.set("docs/prints/" + name, { text: Buffer.from(bytes, "base64") });
    if (problem) return this.wrong(line, problem);
    if (faults) return Object.values(faults).map(fault => this.wrong(line, fault));
    return [...(strange ?? []).map(({ id, name }) => this.wrong(line, `${cards?.[id]?.title ?? id} has no input and no setting called ${quoted(name)}.`))];
  }

  step(block, told) { return this.live(block, told, "step"); }
  bench(block, told) { return this.live(block, told, "bench"); }
  async node(block, told) {
    if (told.names.length) return this.live(block, told, "node");
    return Promise.all(block.body.map((row, i) => row.trim() && this.live({ ...block, line: block.line + 1 + i }, given(row), "node")));
  }

  shader(block, told) { return this.live(block, told, "bench"); }
  wgsl({ body, line }, { names: [path] }) {
    const shown = (source, numbers) => el("pre", { class: "print" }, el("code", null, code(source, { names: this.docs.names, numbers, language: "wgsl" })));
    if (!path) return shown(body.join("\n") + "\n", false);
    if (!existsSync(join(source(), "examples", path + ".wgsl"))) return this.wrong(line, `there is no file docs/examples/${path}.wgsl.`);
    return el("figure", { class: "excerpt", "data-path": path }, el("figcaption", null, "Code in the node"), shown(this.kept(path + ".wgsl"), true));
  }
  json({ body }) { return el("pre", { class: "print" }, el("code", null, code(body.join("\n") + "\n", { numbers: false }))); }

  js({ body, line }, { names: [path] }) {
    if (!path) return el("pre", { class: "print" }, el("code", null, code(body.join("\n") + "\n", { names: this.docs.names, numbers: false })));
    const [file, part] = path.split("#"), found = this.example(file, line);
    if (found.problem) return found.problem;
    let { source, title } = found, from = 1;
    if (part) {
      const place = cut(source, part);
      if (!place) return this.wrong(line, `${title} has no part called ${quoted(part)}.`);
      const start = source.lastIndexOf("\n", place.from) + 1, end = source.indexOf("\n", place.to);
      from = source.slice(0, start).split("\n").length;
      source = source.slice(start, end < 0 ? undefined : end + 1);
    }
    const least = Math.min(...source.split("\n").filter(line => line.trim()).map(line => /^ */.exec(line)[0].length));
    source = source.split("\n").map(line => line.slice(least)).join("\n");
    return el("figure", { class: "excerpt", "data-path": file }, el("figcaption", null, title), el("pre", { class: "print" }, el("code", null, code(source, { names: this.docs.names, from }))));
  }

  listed({ body }) {
    return el("ul", { class: "files" }, body.filter(line => line.trim()).map(line => {
      const [, room, name, said = ""] = /^(\s*)(.*?)(?: {2,}(.*))?$/.exec(line), inside = name.endsWith("/");
      return el("li", { class: inside ? "folder" : "file", style: `--deep:${Math.floor(room.length / 2)}` }, el("code", null, name), said && el("span", null, this.inline(markdown(said).blocks[0].children)));
    }));
  }

  terminal({ body }) {
    return el("div", { class: "glass terminal" }, el("pre", null, body.map(line => line.startsWith("$ ") ? el("span", { class: "command" }, line.slice(2), "\n") : line + "\n")));
  }

  async floor(block, example, extra, positions) {
    example.id = this.next();
    this.examples.push(example);
    const drawn = await face({ nodes: example.nodes, cables: example.cables, groups: example.groups, channels: example.channels, files: example.files, time: example.time, positions });
    if (example.groups?.length) example.laid = { far: drawn.layouts, close: drawn.narrow };
    const { size = [0, 0], narrow, cards = {}, frames = [], cables = "", close = "" } = drawn, px = n => n + "px", rope = (name, [wide, high], drawn) => raw(`<svg class="cables ${name}" width="${wide}" height="${high}" aria-hidden="true">${drawn}</svg>`);
    return { floor: el("figure", { class: "floor", id: example.id, "data-role": example.role }, this.troubled(block.line, drawn),
      narrow && el("div", { class: "canvas", style: `--wide:${px(size[0])};--high:${px(size[1])};--first:${px(narrow.first)};--tall:${px(narrow.size[1])};--next:${px(narrow.columns?.length > 1 ? NARROW.next : 0)}` }, el("div", { class: "world" },
        frames.map(({ id, places: [[x, y], [a, b]], sizes: [[w, h], [c, e]], html }) => el("div", { class: "spot frame", "data-id": id, style: `--x:${px(x)};--y:${px(y)};--a:${px(a)};--b:${px(b)};--w:${px(w)};--h:${px(h)};--c:${px(c)};--e:${px(e)}` }, raw(html))),
        rope("far", size, cables), rope("close", narrow.size, close),
        Object.entries(cards).map(([id, { place, close, html }]) => el("div", { class: "spot", "data-id": id, style: `--x:${px(place[0])};--y:${px(place[1])};--a:${px(close[0])};--b:${px(close[1])}` }, raw(html))))), extra) };
  }

  async fit({ body, line }) {
    const rows = body.map((row, i) => [row, line + 1 + i]).filter(([row]) => row.trim()), pairs = rows.map(([row]) => row.split("->").map(part => part.trim())), odd = pairs.findIndex(pair => pair.length !== 2 || !pair.every(Boolean));
    if (odd >= 0) return this.wrong(rows[odd][1], "a line here is “kind() -> kind()”.");
    const known = [...new Set([...KINDS, ...pairs.flat()])], [told, all] = await Promise.all([face({ pairs }), face({ pairs: known.map(kind => [kind, kind]) })]);
    if (told.problem ?? all.problem) return this.wrong(line, told.problem ?? all.problem);
    const end = (kind, look, joined) => el("span", { class: "end " + look }, el("code", null, kind), el("span", { class: "jack", "data-role": look === "gives" ? "output" : "required" }, joined && plug(look === "takes", [0])));
    return el("figure", { class: "fits", "data-kinds": JSON.stringify(known) }, pairs.map(([given, wanted], i) => el("div", { class: "pair", "data-fits": told[i].fits ? "yes" : "no" },
      end(given, "gives", true), el("i", { class: "rope", "aria-hidden": "true" }), end(wanted, "takes", told[i].fits), el("p", null, reason(told[i])))));
  }

  async ticks({ body, line }, { names: [path], values }) {
    const found = this.example(path, line), rows = {};
    if (found.problem) return found.problem;
    for (const [i, row] of body.entries()) if (row.trim()) {
      const [, port, told] = /^\s*(\w+)\s*=\s*(.*)$/.exec(row) ?? [];
      if (!port) return this.wrong(line + 1 + i, "a line here is “port = value, value, …”.");
      rows[port] = parted(told).map(part => part === "-" ? null : value(part));
    }
    const { kind, title, source, own } = found, given = Object.fromEntries(Object.entries(rows).map(([port, row]) => [port, row[0]]));
    const example = { id: this.next(), role: "ticks", title, nodes: [{ id: "a", kind, values, given }], files: own ? { [kind + ".js"]: source } : {}, rows };
    this.examples.push(example);
    const drawn = await face({ nodes: example.nodes, files: example.files, rows }), { notes } = drawn;
    return [this.troubled(line, drawn), notes && el("figure", { class: "run", id: example.id },
      el("div", { class: "bed" }, el("div", { class: "fit" }, Object.values(drawn.cards).map(({ html }) => raw(html)))),
      el("div", { class: "scroll" }, reel(example, notes, notes.length - 1)))];
  }

  async repair({ body, line }, { names: [path] }) {
    const folder = join(source(), "examples", path ?? ""), [broken, fixed, tries] = ["broken.js", "fixed.js", "tries.json"].map(file => existsSync(join(folder, file)) ? text(join(folder, file)) : null);
    if (!broken || !fixed || !tries) return this.wrong(line, `docs/examples/${path} needs broken.js, fixed.js and tries.json.`);
    const kind = basename(path), given = JSON.parse(tries), example = { id: this.next(), role: "repair", path: path + "/broken", title: `nodes/${kind}.js`, time: 1, nodes: [{ id: "a", kind, values: {} }], cables: [], files: { [kind + ".js"]: broken }, source: broken, own: true };
    const [drawn, right, before] = await Promise.all([face({ nodes: example.nodes, files: example.files, time: 1 }), ...[fixed, broken].map(source => face({ tries: { kind, source, given } }))]);
    const failed = right.problem ?? right.find(({ error }) => error)?.error;
    if (failed) return this.wrong(line, `the repaired node fails too: ${failed}`);
    if (JSON.stringify(before) === JSON.stringify(right)) return this.wrong(line, "there is nothing to repair, both files do the same.");
    Object.assign(example, { tries: given.map((given, i) => ({ given, gave: right[i].gave })) });
    this.examples.push(example);
    this.troubled(line, { pictures: drawn.pictures });
    const [task, ...hints] = body.filter(row => row.trim()), said = text => this.inline(markdown(text).blocks[0].children, line), chip = (name, value) => el("span", { class: "value" }, el("b", null, name), " ", value);
    const marks = fresh(broken, fixed), lines = code(fixed, { names: this.docs.names }).filter((_, i) => marks.has(i + 1));
    return [el("section", { class: "mend", "data-for": example.id },
      el("p", { class: "task" }, said(task)),
      el("table", { class: "tries" }, el("thead", null, el("tr", null, el("th", null, "It gets"), el("th", null, "It has to give"), el("th", null, el("span", { class: "hidden" }, "Now")))),
        el("tbody", null, example.tries.map(({ given, gave }) => el("tr", null, el("td", null, Object.keys(given).length ? Object.entries(given).map(([name, value]) => chip(name, JSON.stringify(value))) : "nothing"), el("td", null, Object.entries(gave ?? { "": "null" }).map(([name, value]) => chip(name, value))), el("td", null, el("span", null, el("i", { class: "lamp" }), el("span", { class: "now" }))))))),
      hints.map((hint, i) => el("details", null, el("summary", null, i ? "One more hint" : "A hint"), el("p", null, said(hint)))),
      el("details", null, el("summary", null, "Show the repair"), el("pre", { class: "print" }, el("code", null, lines)))),
    el("figure", { class: "example", id: example.id, "data-role": "repair" },
      el("div", { class: "bed" }, el("div", { class: "fit" }, Object.values(drawn.cards ?? {}).map(({ html }) => raw(html)))),
      drawn.faults && el("p", { class: "fault" }, Object.values(drawn.faults)[0]),
      el("div", { class: "glass" }, el("div", { class: "tabs" }, el("b", null, example.title)), el("pre", { class: "code" }, el("code", null, code(broken, { names: this.docs.names })))))];
  }

  exported({ body, line }, { names: [group] }) {
    const { names } = this.docs, on = { types: "types", fields: "definition" }[group], lead = group === "methods" ? "." : group + ".";
    const own = group ? Object.keys(names).filter(name => on ? names[name].to.startsWith(this.docs.pages.get(on)?.to + "#") : name.startsWith(lead)) : body.join(" ").split(/\s+/).filter(Boolean);
    if (!own.length) return this.wrong(line, group ? `there are no names in ${quoted(group)}.` : "a list needs a group or names on the lines below.");
    const lost = own.find(name => !Object.hasOwn(names, name));
    if (lost) return this.wrong(line + Math.max(0, 1 + body.findIndex(row => row.split(/\s+/).includes(lost))), `no page explains ${quoted(lost)}.`);
    return el("dl", { class: "index" }, own.map(name => el("div", null, el("dt", null, el("a", { class: "name", href: names[name].to, "data-name": name }, el("code", null, name))), el("dd", null, /^.*?[.!?](?=\s|$)/s.exec(names[name].said)?.[0] ?? names[name].said))));
  }

  async md({ body, line }) {
    const { blocks } = markdown(body.join("\n"));
    for (const block of blocks) block.line += line;
    return [el("pre", { class: "print written" }, el("code", null, body.join("\n") + "\n")), await this.all(blocks)];
  }

  project(block, told, bare) {
    const { problem, example, files, layout } = this.projected(block, told, "project");
    return problem ?? this.floor(block, example, !bare && el("div", { class: "shelf" }, Object.entries(files).sort(([a], [b]) => a.includes("/") - b.includes("/")).map(([name, body]) => this.glass(name, body))), layout?.positions);
  }
  glass(name, body) { return el("div", { class: "glass", "data-file": name }, el("div", { class: "tabs" }, el("b", null, name)), el("pre", { class: "code" }, el("code", null, code(body, { names: name.endsWith(".js") ? this.docs.names : undefined })))); }

  projected({ line }, { names: [path] }, role) {
    const folder = [join(source(), "examples", path ?? ""), at("website/make", path ?? "")].find(folder => existsSync(join(folder, "workspace.json")));
    if (!path || !folder) return { problem: this.wrong(line, `there is no project docs/examples/${path}.`) };
    const files = Object.fromEntries(readdirSync(folder, { recursive: true, withFileTypes: true }).filter(entry => entry.isFile()).map(entry => join(entry.parentPath, entry.name).slice(folder.length + 1)).map(name => [name, text(join(folder, name))]));
    const { graph, layout } = JSON.parse(files["workspace.json"]);
    return { files, layout, example: { role, path, title: path.split("/").at(-1), time: 1.5, nodes: graph.nodes.map(({ id, kind, config }) => ({ id, kind, config: config ?? {} })), cables: graph.connections, groups: graph.groups, channels: graph.channels, files: running(files), shelf: files } };
  }

  async panel(block, told) {
    const { problem, example, files, layout } = this.projected(block, told, "panel"), title = "layout.plate";
    if (problem) return problem;
    if (!layout?.plate) return this.wrong(block.line, `the project ${example.path} has no ${title}.`);
    const { from, to } = mapped(files["workspace.json"]).span("layout", "plate"), rows = files["workspace.json"].split("\n").slice(from - 1, to), least = /^ */.exec(rows[0])[0].length;
    const source = rows.map(row => row.slice(least)).join("\n").replace(/^"plate": /, "").replace(/,$/, "") + "\n";
    Object.assign(example, { id: this.next(), source, own: true, language: "json" });
    this.examples.push(example);
    const { nodes, cables, groups, channels, files: own, time } = example, drawn = await face({ nodes, cables, groups, channels, files: own, time, plate: layout.plate, across: 366 });
    return { floor: el("figure", { class: "floor plated", id: example.id, "data-role": "panel" }, this.troubled(block.line, drawn),
      el("div", { class: "bed" }, el("div", { class: "fit" }, ["far", "close"].map(look => el("div", { class: look }, raw(drawn[look] ?? ""))))), this.glass(title, source)) };
  }

  async graph(block, told) {
    if (told.names.length) return this.project(block, told, true);
    const example = { role: "graph", title: "graph", time: 1, nodes: [], cables: [], files: {} };
    for (const [i, row] of block.body.entries()) {
      const line = block.line + 1 + i, [, from, a, to, b] = /^\s*(\S+)\.(\S+)\s*->\s*(\S+)\.(\S+)\s*$/.exec(row) ?? [], [, id, told] = from ? [] : /^\s*([\w-]+):\s*(.+)$/.exec(row) ?? [];
      if (from) example.cables.push({ from: { node: from, port: a }, to: { node: to, port: b } });
      else if (id) {
        const { names, values } = given(told), found = this.example(names.join(" "), line);
        if (found.problem) return found.problem;
        example.nodes.push({ id, kind: found.kind, values: this.filed(values) });
        if (found.own) example.files[found.kind + ".js"] = found.source;
      } else if (row.trim()) return this.wrong(line, "a line here is either “name: node” or “name.port -> name.port”.");
    }
    return this.floor(block, example);
  }
}

export async function docs(files) {
  const from = source();
  if (!existsSync(join(from, "index.md"))) return [];
  const all = { files, pages: new Map(), names: {}, planned: new Set() };
  for (const file of readdirSync(from).filter(file => file.endsWith(".md"))) all.pages.set(basename(file, ".md"), new Page(all, join(from, file)));
  const index = all.pages.get("index"), groups = [];
  for (const block of index.blocks) {
    if (block.type === "heading") groups.push({ title: block.said, id: block.id, pages: [] });
    if (block.type === "list" && groups.length) for (const [item] of block.items) {
      const [link, ...rest] = item.children, name = basename(link.to ?? "", ".md");
      if (link.type !== "link") continue;
      all.planned.add(name);
      groups.at(-1).pages.push({ slug: name, title: words(link.children), said: words(rest).trim(), page: all.pages.get(name) });
    }
  }
  all.groups = groups;
  all.order = groups.flatMap(({ pages }) => pages).filter(({ page }) => page);
  for (const page of all.pages.values()) for (const [i, block] of page.blocks.entries()) if (block.name && !all.names[block.name]) {
    const next = page.blocks[i + 1];
    all.names[block.name] = { to: `${page.to}#${block.id}`, sign: block.said, on: page.title, said: next?.type === "text" ? words(next.children) : "" };
  }
  for (const page of all.pages.values()) for (const table of page.blocks) if (table.type === "table") for (const { id, signs, said } of table.rows) for (const sign of signs ?? []) {
    const name = keyOf(sign);
    if (/[.(]/.test(sign) && !all.names[name]) all.names[name] = { to: `${page.to}#${id}`, sign, on: page.title, said };
  }
  const { sheet } = await import("./sheet.js"), { defs, jack } = await plugs();
  Object.assign(all, { defs });
  files.set("docs/art/jack.svg", { text: jack });
  for (const page of all.pages.values()) files.set(`docs/${page.slug}.html`, { text: "<!doctype html>\n" + html(await sheet(all, page)) + "\n" });
  const assets = join(from, "examples", "assets");
  if (existsSync(assets)) for (const file of readdirSync(assets)) files.set("docs/assets/" + file, { from: join(assets, file) });
  files.set("docs/names.json", { text: JSON.stringify(all.names) });
  const entries = [...all.pages.values()].flatMap(searched), lost = [], more = existsSync(join(from, "words.json")) ? JSON.parse(text(join(from, "words.json"))) : {};
  for (const [key, said] of Object.entries(more)) {
    const [, file, id] = /^([\w-]+)\.md(?:#(.+))?$/.exec(key) ?? [], page = file && all.pages.get(file), to = page && page.to + (id ? "#" + id : "");
    const meant = entries.filter(entry => file ? entry.to === to : ["name", "field"].includes(entry.kind) && entry.title.split(", ").some(sign => keyOf(sign) === key));
    if (!meant.length) lost.push(`docs/words.json: there is nothing called ${quoted(key)}`);
    for (const entry of meant) entry.more = said;
  }
  files.set("docs/search.json", { text: JSON.stringify(entries) });
  return [...[...all.pages.values()].flatMap(({ troubles }) => troubles), ...lost];
}

function searched(page) {
  const found = [{ page: page.title, to: page.to, title: page.title, said: page.lead ? words(page.lead.children) : "", kind: "page" }];
  const rows = [], told = block => block.type === "text" || block.type === "quote" && block.children ? words(block.children.flatMap(part => part.type === "text" ? [...part.children, " "] : part)) : block.type === "list" ? block.items.flat().map(told).join(" ") : block.type === "table" ? [block.head, ...block.rows.filter(({ signs }) => !signs)].map(row => row.map(words).join(" ")).join(" ") : "";
  for (const block of page.slug === "index" ? [] : page.blocks) {
    if (block.type === "heading") found.push({ page: page.title, to: `${page.to}#${block.id}`, title: block.said, said: "", kind: block.name ? "name" : "part" });
    else if (["text", "quote", "list", "table"].includes(block.type)) found.at(-1).said = (found.at(-1).said + " " + told(block)).trim();
    if (block.type === "table") for (const { id, signs, said } of block.rows) if (signs) rows.push({ page: page.title, to: `${page.to}#${id}`, title: signs.join(", "), said, kind: signs.some(sign => /[.(]/.test(sign)) ? "name" : "field" });
  }
  return [...found, ...rows];
}
