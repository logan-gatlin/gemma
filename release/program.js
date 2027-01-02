import { $ } from "bun";
import { cpSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { basename, resolve } from "node:path";
import parts from "./parts.json";

const platforms = { linux: "linux-x64", windows: "win32-x64", macos: "darwin-arm64" };
const native = system => platforms[system] === `${process.platform}-${process.arch}`;

export function install(work, system) {
  const folders = [["modules", ["--production"]], ["typing", []]];
  if (!native(system)) {
    const [os, cpu] = platforms[system].split("-");
    folders.push(["checking", [`--os=${os}`, `--cpu=${cpu}`]]);
  }
  for (const [folder, more] of folders) {
    const modules = `${work}/${folder}`;
    rmSync(modules, { recursive: true, force: true });
    for (const file of ["package.json", "bun.lock", ...new Bun.Glob("libraries/*/package.json").scanSync()]) cpSync(file, `${modules}/${file}`);
    const { exitCode } = Bun.spawnSync([process.execPath, "install", ...more, "--frozen-lockfile", "--ignore-scripts", "--no-progress", "--linker=hoisted", `--cache-dir=${resolve(work)}/npm`], { cwd: modules, stdio: ["ignore", "inherit", "inherit"] });
    if (exitCode) throw new Error(`Cannot install ${folder}`);
  }
}

async function checker(work, program, system) {
  const from = `${work}/${native(system) ? "typing" : "checking"}/node_modules/@typescript/typescript-${platforms[system]}`;
  const typescript = `${work}/typing/node_modules/typescript`;
  const to = `${program}/checker`;
  cpSync(`${from}/lib`, to, { recursive: true, filter: path => !path.endsWith(".sig") });
  const files = [typescript, from].flatMap(dir => ["LICENSE", "NOTICE.txt"].map(file => readFileSync(`${dir}/${file}`, "utf8")));
  await Bun.write(`${program}/licenses/TypeScript.txt`, [...new Set(files)].join("\n\n"));
  const result = await Bun.build({
    entrypoints: [`${work}/typing/reader/helper.ts`], outdir: to, target: "bun", minify: true,
  });
  if (!result.success) throw new AggregateError(result.logs);
}

export async function stage(work, program, system) {
  cpSync(`${work}/modules`, program, { recursive: true, verbatimSymlinks: true });
  cpSync("libraries", `${program}/libraries`, { recursive: true, filter: path => !path.endsWith(".test.ts") && !["node_modules", "shots.json", "tsconfig.json"].includes(basename(path)) });
  for (const file of ["package.json", "bun.lock"]) rmSync(`${program}/${file}`);
  const modules = `${program}/node_modules`, graphics = { linux: "linux-x64", macos: "darwin-universal", windows: "win32-x64" }[system];
  rmSync(`${modules}/@gemma`, { recursive: true });
  const unused = /\.(d\.[cm]?ts|map|md|markdown)$|^(\.bin|\.cache|@types|@webgpu)$/;
  for (const path of readdirSync(modules, { recursive: true })) {
    if (unused.test(basename(path)) && !/^(licen[sc]e|copying|notice|copyright|unlicense)/i.test(basename(path))) rmSync(`${modules}/${path}`, { recursive: true, force: true });
  }
  for (const other of readdirSync(`${modules}/webgpu/dist`)) {
    if (other !== graphics) rmSync(`${modules}/webgpu/dist/${other}`, { recursive: true });
  }
  const typing = `${work}/typing`, types = `${program}/types`;
  cpSync("libraries", `${typing}/libraries`, { recursive: true, filter: path => basename(path) !== "node_modules" });
  await $`${process.execPath} release/types.js ${typing} ${types}`;
  cpSync("reader", `${typing}/reader`, { recursive: true });
  cpSync("src/signatures.ts", `${typing}/src/signatures.ts`);
  await $`${process.execPath} --no-install reader/prepare.ts . ${resolve(program, "libraries/signatures.json")}`.cwd(typing);
  await checker(work, program, system);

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
