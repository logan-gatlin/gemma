import { el } from "./card.js";
import { Desk } from "./engine/desk.js";

const HZ = 120, LATER = 1e-6;
const faulted = desk => Object.values(desk.faults)[0];

export async function shapes(call, kinds) {
  const files = Object.fromEntries(kinds.map((kind, i) => [`kind-${i}.js`, `import { ${[...new Set(kind.match(/\b[a-z]\w*(?=\()/g))].join(", ")} } from "@gemma/core";\nexport default { name: "Kind", inputs: { it: ${kind} }, outputs: { it: ${kind} }, execute: () => ({ it: null }) };\n`]));
  const desk = new Desk(call, { nodes: kinds.map((_, i) => ({ id: "kind-" + i, kind: "kind-" + i })), files });
  if (!await desk.open()) throw faulted(desk);
  const found = kinds.map((_, i) => ({ given: desk.interfaces["kind-" + i].outputs.it, wanted: desk.interfaces["kind-" + i].inputs.it }));
  await desk.close();
  return found;
}
export const matched = (call, { given }, { wanted }) => call("fit", { given, wanted, taker: "This node", port: "The port" });

const HOW = { whole: "It fits.", list: "It fits. The node gets a list with this one value.", each: "It fits. The node runs once for each value.", flat: "It fits. The last number is left out.", number: "It fits. True counts as 1, false as 0.", text: "It fits. The number is written as text." };
export const reason = ({ sure, how, why }) => why ?? (how === "whole" && !sure ? "It can be plugged in. What comes is only known later." : HOW[how]);

export async function walked(call, desk, rows, last = Infinity) {
  const [{ id, kind, given }] = desk.nodes, count = Math.max(...Object.values(rows).map(row => row.length)), notes = [];
  await call("reset", desk.stage);
  for (let i = 0; i < count && i <= last; i++) {
    for (const [port, row] of Object.entries(rows)) given[port] = row[i] ?? null;
    await desk.update();
    desk.time = i / HZ + LATER;
    await desk.play(1);
    const { got = {}, gave, kept, times = 0 } = desk.notes[kind] ?? {};
    notes.push({ got, gave, kept, times, error: desk.errors[id] ?? desk.displays[id]?.error });
  }
  return notes.map((note, i) => ({ ...note, ran: note.times > (notes[i - 1]?.times ?? 0) }));
}

export async function tried(call, kind, source, tries) {
  const answers = [];
  for (const given of tries) {
    const desk = new Desk(call, { nodes: [{ id: "a", kind, given: { ...given } }], files: { [kind + ".js"]: source } });
    if (!await desk.open()) {
      answers.push({ error: faulted(desk) });
      continue;
    }
    await desk.update();
    desk.time = 1;
    await desk.play(1000);
    answers.push({ gave: desk.notes[kind]?.gave ?? null, error: desk.errors.a ?? desk.displays.a?.error });
    await desk.close();
  }
  return answers;
}

const cell = (at, i, attrs, ...inner) => el("td", { ...attrs, "data-tick": i, "data-on": i === at ? "" : undefined }, inner);
export function reel({ rows }, notes, at, { live = false, fresh = new Set() } = {}) {
  const outputs = [...new Set(notes.flatMap(({ gave }) => Object.keys(gave ?? {})))], kept = notes.some(({ kept }) => kept && kept !== "null"), told = value => value ?? "null";
  const row = (name, port, look, text) => el("tr", { class: look, "data-port": port }, el("th", { scope: "row" }, el("span", null, name), port && el("b", null, port)), notes.map((note, i) => cell(at, i, { "data-fresh": fresh.has(`${look} ${port} ${i}`) ? "" : undefined }, text(note, i))));
  return el("table", { class: "reel" },
    el("thead", null, el("tr", null, el("th", { scope: "col" }, "Tick"), notes.map((_, i) => cell(at, i, {}, String(i))))),
    el("tbody", null,
      Object.keys(rows).map(port => row("Gets", port, "gets", ({ got }, i) => live ? el("button", { type: "button", "aria-label": `${port} in tick ${i}: ${told(got[port])}` }, told(got[port])) : told(got[port]))),
      row("Runs", "", "ran", ({ ran }) => el("i", { class: ran ? "lamp on" : "lamp", title: ran ? "The node ran in this tick." : "The node did not run in this tick." })),
      kept && row("Keeps", "", "keeps", ({ kept }) => told(kept || undefined)),
      outputs.length ? outputs.map(port => row("Gives", port, "gives", ({ gave, error }) => error ? el("em", { title: error }, "fault") : told(gave?.[port]))) : row("Gives", "", "gives", ({ error }) => error ? el("em", { title: error }, "fault") : "null")));
}

export const running = files => Object.fromEntries(Object.entries(files).filter(([name]) => /^(nodes|libraries)\/.*\.js(on)?$/.test(name)).map(([name, text]) => [name.replace(/^nodes\//, ""), text]));
