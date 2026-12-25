import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

export const root = resolve(import.meta.dir, "..");
export const text = path => readFileSync(join(root, path), "utf8");
export const read = path => JSON.parse(text(path));

function metrics() {
  const consts = Object.fromEntries([...text("src/runtime.rs").matchAll(/pub const (\w+): (?:f32|u32) = ([^;]+);/g)]
    .map(([, name, value]) => [name, value]));
  const number = name => Function("return " + consts[name].replace(/[A-Z_]{3,}/g, number).replace(/(\d)\.(?!\d)/g, "$1"))();
  const paint = name => "#" + number(name).toString(16).padStart(6, "0");
  return {
    fieldSize: { width: number("FIELD"), height: number("CONTROL_HEIGHT") },
    spacing: { joined: 0, tight: number("TIGHT_GAP"), normal: number("GAP"), section: number("SECTION_GAP") },
    jack: number("PORT_STEP"),
    corners: { display: number("DISPLAY_RADIUS"), control: number("CONTROL_RADIUS"), detail: number("DETAIL_RADIUS") },
    ink: paint("INK"), legend: paint("LEGEND"), ivory: paint("IVORY"), glass: paint("GLASS"),
    mint: paint("MINT"), amber: paint("AMBER"), red: paint("RED"), checks: ["#7f878a", "#6c7477"],
  };
}

export const core = await import(join(root, "libraries/core/index.js"));

export const toolkit = (() => {
  const body = read("ui/order.json").map(name => text("ui/" + name)).join("\n");
  const names = text("src/scripts.rs").match(/const TOOLKIT: &str = "([^"]+)"/)[1];
  const media = { mediaError: () => null, nodeError: () => null, glance: () => null };
  globalThis[Symbol.for("gemma.media")] ??= media;
  return Function("host", "media", `"use strict";\n${body}\nreturn { ${names} };`)(metrics(), media);
})();

const between = (code, from, to) => code.slice(code.indexOf(from), code.indexOf(to, code.indexOf(from)));
export const fields = [...between(text("src/kinds.js"), "definitionKeys", "]").matchAll(/"(\w+)"/g)].map(([, name]) => name);

if (import.meta.main) {
  const { ui, gp, instruments } = toolkit;
  const element = Object.getPrototypeOf(gp.div()), own = proto => Object.getOwnPropertyNames(proto).filter(name => name !== "constructor" && name !== "build");
  console.log("core", Object.keys(core).join(" "));
  console.log("ui", Object.keys(ui).join(" "));
  console.log("gp", Object.keys(gp).join(" "));
  console.log("element", own(element).join(" "));
  console.log("instruments", Object.keys(instruments).join(" "));
  console.log("fields", fields.join(" "));
}
