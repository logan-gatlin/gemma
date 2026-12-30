import { $ } from "bun";
import { cpSync, readdirSync } from "node:fs";
import { basename, resolve } from "node:path";
import parts from "./parts.json";
import { install, stage } from "./program.js";

const work = "target/shipping", whole = `${work}/Gemma`, program = `${whole}/program`;
install(work, "windows");
cpSync(process.env.GEMMA_CRT, `${work}/tools/${basename(parts.runtime.url)}`);
const { modules, graphics, names } = await stage(work, program, "windows");
await import(Bun.resolveSync("webgpu", resolve(program)));
const inspect = `(Get-Process -Id ${process.pid}).Modules | Select-Object -ExpandProperty FileName`;
const loaded = (await $`pwsh -NoProfile -Command ${inspect}`.quiet().text()).toLowerCase().split(/\r?\n/);
for (const name of ["dawn.node", ...names]) {
  const path = resolve(modules, "webgpu", "dist", graphics, name);
  if (!loaded.includes(path.toLowerCase())) throw new Error(`WebGPU did not load ${path}`);
  console.log("Loaded", path);
}
for (const file of ["gemma", "gemma-engine", "gemma-film", "gemma-live", "gemma-start"]) cpSync(`target/release/${file}.exe`, `${program}/${file}.exe`);
cpSync(`${program}/gemma-start.exe`, `${whole}/Gemma.exe`);
const bin = `${process.env.FFMPEG_DIR}/bin`;
for (const file of readdirSync(bin)) {
  if (file.endsWith(".dll") || file === "ffmpeg.exe") cpSync(`${bin}/${file}`, `${program}/${file}`);
}
