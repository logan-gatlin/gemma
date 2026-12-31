import { existsSync } from "node:fs";
import { basename, join } from "node:path";
import { words } from "../../docs/markdown.js";
import { aim, contents, keyOf, pages } from "../../docs/pages.js";
import { el, html } from "../site/docs/card.js";
import { pieces } from "../site/docs/code.js";
import { namesOf } from "../site/docs/rank.js";
import { checkExample, example, staged } from "./examples.js";
import { source, text } from "./kinds.js";

const raw = text => ({ raw: text }), PLAIN = new Set(["any", "boolean", "color", "id", "look", "name", "number", "pass", "path", "picture", "play", "sound", "string", "view"]);
const listing = ({ type, rows, record }) => type === "table" && !record && rows.some(({ signs }) => signs);
const COPY = el("button", { class: "copy", type: "button", title: "Copy", "aria-label": "Copy" });
const SMALL = ["glass", "metal"], WIDE = 178, flat = ({ tag }) => tag === "dl" || tag === "table";

class Topic {
  constructor(docs, page) { Object.assign(this, page, { docs, troubles: [], title: page.title ?? page.slug }); }
  to(id) { return "#" + (this.slug === "index" ? "top" : this.slug) + (id ? "/" + id : ""); }

  place(line) { return `docs/${basename(this.file)}, line ${line}`; }
  wrong(line, said) {
    const issue = `${this.place(line)}: ${said}`;
    if (this.docs.strict) throw new Error(issue);
    this.troubles.push(issue);
    return el("p", { class: "wrong", role: "note" }, el("strong", null, this.place(line)), " ", said);
  }

  inline(parts, inside) {
    return parts.map(part => {
      if (typeof part === "string") return part;
      if (part.type === "break") return el("br");
      if (part.type === "code") return this.coded(part.text, inside);
      if (part.type === "link") return inside ? this.inline(part.children, true) : this.link(part);
      if (part.id) return el("dfn", { id: this.to(part.id).slice(1) }, this.inline(part.children, inside));
      return el(part.type, null, this.inline(part.children, inside));
    });
  }
  coded(text, inside) {
    const { names } = this, made = el("code", { class: text.length > 26 && "long" }, text), name = /^(\.?[\w$]+(?:\.[\w$]+)*)(?:\(|$)/.exec(text)?.[1];
    if (inside || !name || PLAIN.has(text) || !Object.hasOwn(names, name) || names[name] === this.within || !names[name].to.includes("/")) return made;
    return el("a", { class: "name chip", href: names[name].to }, made);
  }
  aimed({ to, line }) {
    if (/^https?:/.test(to)) return to;
    const { page: name, id } = aim(to) ?? { page: "" }, page = name === undefined ? this : this.docs.pages.get(name);
    if (!page || id && !page.ids.has(id)) this.wrong(line, page ? `${basename(page.file)} has nothing called #${id}` : `there is no page ${to}`);
    return page?.to(id);
  }
  link(part) { return el("a", { class: part.children.every(({ type }) => type === "code") && "chip", href: this.aimed(part) }, this.inline(part.children, true)); }

  async block(block) {
    switch (block.type) {
      case "text": return el("p", null, this.inline(block.children));
      case "list": return this.list(block);
      case "quote": return el("blockquote", null, await this.several(block.children));
      case "table": return this.table(block);
      case "fence": return this.fence(block);
      default: return this.wrong(block.line, `a ${block.type} can't stand here.`);
    }
  }
  several(blocks) { return Promise.all(blocks.map(block => this.block(block))); }

  async list({ ordered, items }) {
    const given = items.map(([{ children = [] }]) => {
      const end = children.findIndex((part, i) => i % 2 ? part !== ", " : part.type !== "code");
      if (children[0]?.type !== "code" || end > 0 && (end % 2 === 0 || !/^:?\s/.test(children[end]))) return;
      return end < 0 ? [children, []] : [children.slice(0, end), [children[end].replace(/^:?\s+/, ""), ...children.slice(end + 1)]];
    });
    if (given.every(Boolean)) return el("dl", { class: "given" }, await Promise.all(items.map(async ([, ...more], i) => {
      const [first, told] = given[i];
      return el("div", null, el("dt", null, this.inline(first, !first.some(({ text }) => text?.includes(".")))), el("dd", null, this.inline(told), await this.several(more)));
    })));
    return el(ordered ? "ol" : "ul", null, await Promise.all(items.map(async ([first, ...more]) => el("li", null, first.type === "text" ? this.inline(first.children) : await this.block(first), await this.several(more)))));
  }
  table({ head, rows }) {
    const long = way => Math.max(9, Math.min(44, Math.max(...[head, ...rows].map(row => words(row[way] ?? []).length))));
    return el("table", head.length > 2 ? { style: `--rest:${head.slice(1).map((_, i) => `minmax(0,${long(i + 1)}fr)`).join(" ")}` } : null, head.some(cell => words(cell)) && el("thead", null, el("tr", null, head.map(cell => el("th", null, this.inline(cell))))),
      el("tbody", null, rows.map(row => el("tr", { id: row.id && this.to(row.id).slice(1) }, row.map(cell => el("td", null, this.inline(cell)))))));
  }

  async fence(block) {
    if (block.wrong) return this.wrong(block.line, block.wrong);
    const known = { js: this.code, ts: this.code, wgsl: this.code, json: this.code, text: this.code, plan: this.plan }[block.kind];
    if (!known) return this.wrong(block.line, `there is no block called “${block.kind}”.`);
    const code = known.call(this, block);
    if (!block.drawn) return code;
    const pictures = await Promise.all(block.drawn.map(state => this.picture(block, state)));
    return el("div", { class: "example" }, code, el("div", { class: "states" }, pictures));
  }
  get names() {
    const { names, project } = this.docs;
    return this.known ??= Object.fromEntries(Object.entries(names).filter(([, { slug }]) => slug === this.slug || !project.has(slug) && !project.has(this.slug)));
  }
  shown(lines, language) {
    const names = ["json", "text"].includes(language) ? undefined : this.names;
    return pieces(lines.join("\n") + "\n", names, language).map(row => row.map(({ text, look, name }) => name ? el("a", { class: "name", href: names[name].to, tabindex: "-1" }, text) : "ckns".includes(look ?? "-") ? el("span", { class: look }, text) : text));
  }
  code(block) {
    const { kind, path, body, line } = block;
    if (path && !staged(block)) return this.wrong(line, `there is no picture called “${path}”.`);
    return el("div", { class: "code" }, el("pre", null, el("code", null, this.shown(body, kind).map((row, i) => i ? ["\n", row] : el("span", { class: "first" }, row)), "\n")), COPY);
  }

  plan({ rows, path }) {
    const files = path === "files", codes = rows.map(({ code }) => code), shown = files ? codes : this.shown(codes, path);
    const lines = rows.map(({ told }, i) => told ? el("span", { class: "line told" }, el("span", null, shown[i], "\n"), el("span", { class: "note" }, this.inline(told))) : el("span", { class: "line" }, shown[i], "\n"));
    const most = Math.max(0, ...rows.map(({ code, told }) => told ? code.length : 0));
    return el("div", { class: files ? "code big tree" : "code big" }, el("pre", null, el("code", { style: `--c:${most}ch` }, lines)), COPY);
  }

  async picture(block, state = {}) {
    try {
      const { pictures, size: [width, height], title, html } = await example(block, state);
      for (const [name, bytes] of Object.entries(pictures)) this.docs.files.set("docs/prints/" + name, { text: Buffer.from(bytes, "base64") });
      const path = block.drawn ? "drawn" : block.path, fit = ["glass", "metal", "draw"].includes(path) ? 1 : Math.min(0.9, (block.drawn ? 232 : WIDE) / width);
      const label = [title, state.output, state.at !== undefined && `at ${state.at} s`, ...[state.args, state.values, state.inputs].flatMap(values => Object.entries(values ?? {}).map(([key, value]) => `${key} ${JSON.stringify(value)}`))].filter(Boolean).join(", ");
      return el("div", { class: "shown", "data-on": path, style: `--w:${width}px;--h:${height}px;--fit:${Math.round(fit * 1000) / 1000}`, role: "img", "aria-label": block.drawn ? label : block.body.join(" ") }, el("div", { inert: true }, raw(html)));
    } catch (error) { return this.wrong(block.line, error.message); }
  }

  word(sign, to) {
    const name = keyOf(sign), dot = name.lastIndexOf(".") + 1, rest = sign.slice(name.length);
    return el("h5", { class: "word" }, el("a", { href: to }, dot > 1 && [el("span", null, name.slice(0, dot)), el("wbr")], el("b", null, name.slice(dot > 1 ? dot : 0)), rest && el("i", null, rest.slice(0, 1), rest.length > 2 && el("wbr"), rest.slice(1))));
  }
  line({ id, signs }, told) {
    const word = signs.length === 1 ? this.word(signs[0], this.to(id)) : el("h5", { class: "word many" }, signs.map((sign, i) => { const name = keyOf(sign); return [i > 0 && ", ", el("span", null, el("b", null, name), el("i", null, sign.slice(name.length)))]; }));
    return el("div", { class: "entry small", id: this.to(id).slice(1) }, el("div", { class: "row" }, word, el("div", { class: "body" }, el("p", { class: "said" }, told.map(cell => this.inline(cell))))));
  }
  async laid(blocks, named, flow = []) {
    const made = [], put = () => { if (flow.length) made.push(el("div", { class: named }, flow)); flow = []; };
    for (const block of blocks) {
      if (listing(block)) { put(); made.push(...block.rows.map(row => this.line(row, row.slice(1)))); continue; }
      const one = await this.block(block);
      if (one && (flat(one) || block.drawn)) { put(); made.push(one); } else if (one) flow.push(one);
    }
    put();
    return made;
  }
  async entry(row) {
    const stage = row.more.find(staged), shown = stage && await this.picture(stage), seen = stage && SMALL.includes(stage.path), told = seen && stage.body.every(line => line.startsWith(row.name + "("));
    this.within = this.docs.names[row.name];
    const cut = row.more.findIndex(listing), own = (cut < 0 ? row.more : row.more.slice(0, cut)).filter(block => !told || block !== stage);
    const [first, ...rest] = await this.laid(own, "body", row.told ? [el("p", { class: "said" }, this.inline(row.told.children))] : []);
    const made = [el("div", { class: seen ? "entry seen" : "entry", id: row.id && this.to(row.id).slice(1) }, el("div", { class: "row" }, this.word(row.said, row.to ? this.aimed(row) : this.to(row.id)), shown, first), rest)];
    if (cut >= 0) {
      let open = [];
      for (const one of await this.laid(row.more.slice(cut), "body")) if (one.attrs.class === "entry small") { if (open.length) made.push(el("div", { class: "entry on" }, open)); open = []; one.attrs.class = "entry small of"; made.push(one); } else open.push(one);
      if (open.length) made.push(el("div", { class: "entry on" }, open));
    }
    this.within = undefined;
    return made;
  }
  get plates() { const { ahead } = this.parts[0], end = ahead.findIndex(({ type }) => type !== "fence"); return end < 0 ? ahead : ahead.slice(0, end); }
  properties({ ahead, rows }) {
    const [meta] = rows, [fields, members, ...notes] = meta?.more ?? [];
    if (ahead.length || rows.length !== 1 || meta.name !== "meta" || !meta.told || notes.some(block => block.type !== "text") ||
        fields?.record !== "meta" || fields.head.length !== 2 || fields.rows.some(row => !row.id) ||
        members?.type !== "table" || members.head.length !== 2 || words(members.head[0]) !== "Member") return;
    const types = { name: "string", description: "string", tags: "string[]", icon: "string", accent: "string" };
    const field = (key, name, type) => el("dt", null, el("a", { href: this.to(key) }, name), type && el("span", null, ": ", type));
    const nested = fields.rows.map(row => {
      const name = words(row[0]);
      return el("div", { id: this.to(row.id).slice(1) }, field(row.id, name, types[name]), el("dd", null, this.inline(row[1])));
    });
    const body = members.rows.map(([member, role]) =>
      el("tr", null, el("th", { scope: "row" }, this.inline(member)), el("td", null, this.inline(role))));
    return el("div", { class: "part node-shape" },
      el("dl", { id: this.to(meta.id).slice(1) }, field(meta.id, "static meta", "object"), el("dd", null, this.inline(meta.told.children)),
        el("dd", { class: "nested" }, el("dl", null, nested))),
      el("table", null, el("thead", null, el("tr", null, members.head.map(cell => el("th", { scope: "col" }, this.inline(cell))))), el("tbody", null, body)),
      notes.length > 0 && el("div", { class: "prose" }, notes.map(note => el("p", null, this.inline(note.children)))));
  }
  async told() {
    const made = [];
    let opening;
    for (const [i, { title, id, ahead, rows }] of this.parts.entries()) {
      if (this.slug === "properties" && !i) {
        const shape = this.properties(this.parts[i]);
        if (shape) { made.push(shape); continue; }
      }
      const own = await this.laid(i ? ahead : ahead.slice(this.plates.length), "prose");
      if (!i && own[0]?.attrs.class === "prose") opening = own.shift();
      for (const row of rows) own.push(...await this.entry(row));
      if (title || own.length) made.push(el("div", { class: "part" }, title && el("h4", { id: this.to(id).slice(1) }, title), own));
    }
    return { opening, parts: made };
  }
}

export async function docs(files, { made = () => {}, strict = false } = {}) {
  const from = source();
  if (!existsSync(join(from, "index.md"))) return [];
  const all = { files, strict, pages: new Map(), names: Object.create(null) };
  for (const [slug, page] of pages(from)) all.pages.set(slug, new Topic(all, page));
  if (strict) for (const page of all.pages.values()) for (const block of page.fences) {
    if (block.drawn || staged(block)) continue;
    try { await checkExample(block, page.slug); }
    catch (error) { page.wrong(block.line, error.message); }
  }
  all.front = all.pages.get("index");
  all.groups = contents(all.front);
  all.project = new Set(all.groups.find(({ id }) => id === "project")?.pages.map(({ slug }) => slug));
  const listed = all.groups.flatMap(({ pages }) => pages).map(({ slug }) => all.pages.get(slug)).filter(Boolean), rowsOf = page => page.parts.flatMap(({ rows }) => rows).filter(({ name, to }) => name && !to);
  const rowed = (page, { name, said, id, told }) => all.names[name] ??= { slug: page.slug, to: page.to(id), sign: said, said: told ? words(told.children) : "", on: page.title };
  const properties = all.pages.get("properties");
  for (const { rows } of properties?.fences ?? []) for (const { code, told } of rows ?? []) for (const [name] of code.matchAll(/\w+/g)) {
    const page = told && all.pages.get(aim(told[0].to)?.page ?? properties.slug), row = page && rowsOf(page).find(row => row.name === name);
    if (row) rowed(page, row);
    else if (page && page !== properties) all.names[name] ??= { slug: page.slug, to: page.to(), sign: name, said: page.lead ? words(page.lead.children) : "", on: page.title };
  }
  for (const page of listed) for (const row of rowsOf(page)) rowed(page, row);
  for (const page of listed) for (const { type, rows } of page.all) if (type === "table") for (const { id, signs, said } of rows) for (const sign of signs ?? []) all.names[keyOf(sign)] ??= { slug: page.slug, to: page.to(id), sign, said, on: page.title };
  const { sheet } = await import("./sheet.js");
  files.set("docs/index.html", { text: "<!doctype html>\n" + html(await sheet(all)) + "\n" });
  made("docs/index.html");
  const entries = listed.flatMap(searched), lost = [], more = existsSync(join(from, "words.json")) ? JSON.parse(text(join(from, "words.json"))) : {};
  for (const [key, said] of Object.entries(more)) {
    const { page: slug, id } = aim(key) ?? {}, to = all.pages.get(slug)?.to(id);
    const meant = entries.filter(entry => slug ? entry.to === to : entry.kind === "name" && namesOf(entry.title).includes(key));
    if (!meant.length) lost.push(`docs/words.json: there is nothing called “${key}”`);
    for (const entry of meant) entry.more = said;
  }
  files.set("docs/search.json", { text: JSON.stringify(entries) });
  return [...[...all.pages.values()].flatMap(({ troubles }) => troubles), ...lost];
}

function searched(page) {
  const told = block => block.type === "text" ? words(block.children) : block.type === "list" ? block.items.flat().map(told).join(" ") : block.type === "quote" ? block.children.map(told).join(" ") : block.type === "table" ? block.rows.filter(({ signs }) => !signs).map(row => row.map(words).join(" ")).join(" ") : "";
  const chapter = page.docs.groups.find(({ pages }) => pages[0].slug === page.slug);
  const label = chapter ? `${chapter.title} ${page.title.toLowerCase()}` : page.title;
  const found = [{ page: label, to: page.to(), title: label, said: page.lead ? words(page.lead.children) : "", rest: page.parts[0].ahead.map(told).join(" ").trim() || undefined, kind: "page" }];
  for (const { title, id, ahead, rows } of page.parts) {
    for (const { type, children } of ahead) if (type === "text") for (const part of children) if (part.id) found.push({ page: page.title, to: page.to(part.id), title: words(part.children), said: words(children), kind: "part" });
    if (title) found.push({ page: page.title, to: page.to(id), title, said: ahead.map(told).join(" ").trim(), kind: "part" });
    for (const row of rows) if (!row.to) found.push({ page: page.title, to: page.to(row.id), title: row.said, said: row.told ? words(row.told.children) : "", rest: row.more.map(told).join(" ").trim() || undefined, kind: row.name ? "name" : "part" });
  }
  for (const { type, rows } of page.all) if (type === "table") for (const { id, signs, said } of rows) if (signs) found.push({ page: page.title, to: page.to(id), title: signs.join(", "), said, kind: "name" });
  return found;
}
