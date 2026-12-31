import { readdirSync } from "node:fs";
import { join } from "node:path";
import { el } from "../site/docs/card.js";
import { NARROW } from "../site/docs/floor.js";
import { opened as project } from "../site/docs/engine/sheet.js";
import { running } from "../site/docs/runs.js";
import { ask } from "./kit.js";
import { text } from "./kinds.js";

const raw = text => ({ raw: text }), px = n => n + "px", placed = (names, values) => names.map((name, i) => `--${name}:${px(values[i])}`).join(";");

export function opened(folder, path, role) {
  const files = Object.fromEntries(readdirSync(folder, { recursive: true, withFileTypes: true }).filter(entry => entry.isFile()).map(entry => join(entry.parentPath, entry.name).slice(folder.length + 1)).map(name => [name, text(join(folder, name))]));
  const { positions, ...graph } = project(ask, files["workspace.json"]);
  return { files, positions, example: { role, path, title: path.split("/").at(-1), time: 1.5, ...graph, files: running(files), shelf: files } };
}

export function canvas({ size = [0, 0], narrow, cards = {}, frames = [], far, close }) {
  const rope = (name, [wide, high], drawn) => raw(`<svg class="cables ${name}" width="${wide}" height="${high}" aria-hidden="true">${drawn}</svg>`);
  return narrow && el("div", { class: "canvas", style: placed(["wide", "high", "first", "tall", "next"], [...size, narrow.first, narrow.size[1], narrow.columns?.length > 1 ? NARROW.next : 0]) }, el("div", { class: "world" },
    frames.map(({ id, places, sizes, html }) => el("div", { class: "spot frame", "data-id": id, style: placed([..."xyabwhce"], [...places, ...sizes].flat()) }, raw(html))),
    rope("far", size, far.behind), rope("close", narrow.size, close.behind),
    rope("far raised", size, far.raised), rope("close raised", narrow.size, close.raised),
    Object.entries(cards).map(([id, { place, close, html }]) => el("div", { class: "spot", "data-id": id, style: placed([..."xyab"], [...place, ...close]) }, raw(html)))));
}
