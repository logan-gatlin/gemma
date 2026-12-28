import { $ } from "bun";
import { cpSync, readdirSync, rmSync } from "node:fs";
import { basename, resolve } from "node:path";
import parts from "./parts.json";

export function install(work) {
  for (const [folder, more] of [["modules", ["--production"]], ["typing", []]]) {
    const modules = `${work}/${folder}`;
    rmSync(modules, { recursive: true, force: true });
    for (const file of ["package.json", "bun.lock", ...new Bun.Glob("libraries/*/package.json").scanSync()]) cpSync(file, `${modules}/${file}`);
    const { exitCode } = Bun.spawnSync([process.execPath, "install", ...more, "--frozen-lockfile", "--ignore-scripts", "--no-progress", "--linker=hoisted", `--cache-dir=${resolve(work)}/npm`], { cwd: modules, stdio: ["ignore", "inherit", "inherit"] });
    if (exitCode) throw new Error(`Cannot install ${folder}`);
  }
}

export async function stage(work, program, system) {
  cpSync(`${work}/modules`, program, { recursive: true, verbatimSymlinks: true });
  cpSync("libraries", `${program}/libraries`, { recursive: true, filter: path => !["node_modules", "shots.json", "tsconfig.json"].includes(basename(path)) });
  for (const file of ["package.json", "bun.lock"]) rmSync(`${program}/${file}`);
  const modules = `${program}/node_modules`, graphics = { linux: "linux-x64", macos: "darwin-universal", windows: "win32-x64" }[system];
  rmSync(`${modules}/@gemma`, { recursive: true });
  const unused = /\.(d\.[cm]?ts|map|md|markdown)$|^(\.bin|\.cache|@types|@webgpu)$/;
  for (const path of readdirSync(modules, { recursive: true })) {
    if (unused.test(basename(path))) rmSync(`${modules}/${path}`, { recursive: true, force: true });
  }
  for (const other of readdirSync(`${modules}/webgpu/dist`)) {
    if (other !== graphics) rmSync(`${modules}/webgpu/dist/${other}`, { recursive: true });
  }
  const typing = `${work}/typing`, types = `${program}/types`;
  cpSync("libraries", `${typing}/libraries`, { recursive: true, filter: path => basename(path) !== "node_modules" });
  await $`${process.execPath} release/types.js ${typing} ${types}`;

  const names = ["msvcp140.dll", "msvcp140_atomic_wait.dll", "vcruntime140.dll", "vcruntime140_1.dll"];
  if (system === "windows") {
    const files = await new Bun.Archive(Bun.file(`${work}/tools/${basename(parts.runtime.url)}`)).files();
    for (const name of names) {
      const file = files.get(`Contents/VC/Redist/MSVC/14.44.35112/x64/Microsoft.VC143.CRT/${name}`);
      if (!file) throw new Error(`The Visual C++ runtime lacks ${name}`);
      await Bun.write(`${modules}/webgpu/dist/${graphics}/${name}`, file);
    }
  }
  return { modules, graphics, types, names };
}
