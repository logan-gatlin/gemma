import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { Desk } from "../site/docs/engine/desk.ts";
import { host } from "../site/docs/engine/host.ts";
import { engine } from "./engine.js";
import { at } from "./kinds.js";
import { verified } from "./verify.js";

test("a prepared card runs before the first edit and survives a type error", async () => {
  const files = new Map();
  expect(await engine(files)).toEqual([]);
  const { calls, start } = host({
    get(name) { return files.get("engine/" + name).text; },
    width: text => text.length * 8,
  });
  await start(readFileSync(files.get("engine/gemma.wasm").from));
  const source = `import type { Range } from "@gemma/core";
type Input = { value: number };
export default class Example {
  value: Range<0, 20> = 4;
  execute({ value }: Input) { return { result: value }; }
}`;
  const data = await verified({ "example.ts": source });
  const open = async checked => {
    const desk = new Desk(async (name, ...args) => calls[name](...args), { ...checked, nodes: [{ id: "a", kind: "example" }] });
    expect(await desk.open()).toBe(true);
    await desk.play(10);
    return desk;
  };
  const initial = await open(data);
  expect(initial.notes.example.gave.result).toBe("4");
  expect(initial.layouts.a).toBeDefined();
  const worker = new Worker(at("target/website-engine/checker.js"), { type: "module" });
  const edit = code => new Promise((done, fail) => {
    worker.onmessage = event => done(event.data);
    worker.onerror = fail;
    worker.postMessage({ files: { "example.ts": code }, entries: { example: "example.ts" } });
  });
  try {
    const { problem } = await edit(source.replace("= 4", '= "four"'));
    expect(problem).toMatchObject({ file: "example.ts", line: 4 });
    await initial.play(10);
    expect(initial.notes.example.gave.result).toBe("4");
    const fixed = await edit(source.replace("result:", "answer:").replace("= 4", "= 5"));
    const next = await open(fixed.data);
    try { expect(next.notes.example.gave).toEqual({ answer: "5" }); }
    finally { await next.close(); }
  } finally {
    worker.terminate();
    await initial.close();
  }
}, 20000);

test("both readers preserve a conditional result and its type parameter", async () => {
  const data = await verified({ "example.ts": `type Result<T> = T extends string ? T : T extends boolean ? number : T;
    type ByMode = { count: number; name: string };
    export default class Example<T, M extends "count" | "name" = "count"> {
      execute({ value, item }: { value: T; item: ByMode[M] }): { result: Result<T>; item: ByMode[M] } { return { result: value as Result<T>, item }; }
    }` });
  expect(data.signatures.example.variables[1].fallback).toEqual({ type: "literal", literal: "count" });
  expect(data.signatures.example.outputs.item.kind).toMatchObject({ type: "conditional", id: 1 });
  expect(data.signatures.example.outputs.result.kind).toMatchObject({
    type: "conditional", id: 0, yes: { type: "variable", id: 0 }, no: { type: "conditional", id: 0 },
  });
}, 20000);

test("a mapped point record has the same name in both compilers", async () => {
  const data = await verified({ "example.ts": `import type { Thing } from "@gemma/scene";
    type Lines = Extract<Thing["geometry"], { links: unknown }>;
    export default class Example {
      execute(): { lines: Lines } { throw "No lines"; }
    }` });
  expect(data.signatures.example.outputs.lines.kind.fields.points.items.name).toBe("place");
}, 20000);
