import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, resolve } from "node:path";

const [, , base, out] = process.argv;
const fresh = `${out}.${process.pid}`, modules = `${fresh}/node_modules`, scope = `${fresh}/@gemma`;
const read = path => JSON.parse(readFileSync(path, "utf8")), write = (path, value) => writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
const manifestOf = (name, from) => realpathSync(Bun.resolveSync(`${name}/package.json`, from));

const development = resolve(base) === resolve(import.meta.dir, "..");
function digest() {
  const hash = new Bun.CryptoHasher("sha256");
  const sources = new Bun.Glob("libraries/**/*.{ts,tsx,mts,cts,js,json}");
  const files = [...sources.scanSync({ cwd: base })].filter(path => !path.split(/[\\/]/).includes("node_modules")).sort();
  for (const path of ["release/types.js", "bun.lock", "package.json", ...files]) {
    const bytes = readFileSync(resolve(base, path));
    hash.update(JSON.stringify([path, bytes.length])).update(bytes);
  }
  return hash.digest("hex");
}
const key = development && digest();
if (key && ["tsconfig.json", "jsconfig.json", "globals.d.ts", "@gemma/core/index.d.ts", "digest"].every(path => existsSync(`${out}/${path}`))
  && readFileSync(`${out}/digest`, "utf8") === key) process.exit(0);

rmSync(fresh, { recursive: true, force: true });
const { exitCode } = Bun.spawnSync([
  process.execPath, `${dirname(manifestOf("typescript", realpathSync(base)))}/bin/tsc`, "-p", `${base}/libraries`,
  "--noEmit", "false", "--declaration", "--emitDeclarationOnly", "--outDir", scope,
], { stdio: ["ignore", "inherit", "inherit"] });
if (exitCode) process.exit(exitCode);

write(`${scope}/package.json`, { type: "module" });
const whole = readdirSync(scope).sort().filter(library => existsSync(`${scope}/${library}/index.d.ts`));
const index = library => `./@gemma/${library}/index.d.ts`;
const options = {
  strict: true, noEmit: true, skipLibCheck: true, allowJs: true, allowImportingTsExtensions: true,
  target: "esnext", lib: ["esnext"], module: "preserve", types: [],
  typeRoots: ["./node_modules/@types", "./node_modules"],
  paths: { ...Object.fromEntries(whole.map(library => [`@gemma/${library}`, [index(library)]])), "@gemma/*": ["./@gemma/*"] },
};
const files = ["./globals.d.ts", ...whole.map(index)], every = kinds => kinds.map(kind => `\${configDir}/**/*.${kind}`);
write(`${fresh}/tsconfig.json`, { compilerOptions: options, files, include: every(["ts", "tsx", "mts", "cts"]) });
write(`${fresh}/jsconfig.json`, { compilerOptions: { ...options, checkJs: true, noImplicitAny: false }, files, include: every(["js", "jsx", "mjs", "cjs"]) });

appendFileSync(`${scope}/core/types.d.ts`, `declare global {
  interface Buffer<TArrayBuffer extends ArrayBufferLike = ArrayBufferLike> extends Uint8Array<TArrayBuffer> {}
  interface AbortSignal {}
}
`);

const globals = ["@types/bun", "@webgpu/types"], placed = new Set();
writeFileSync(`${fresh}/globals.d.ts`, globals.map(name => `/// <reference types="${name.replace("@types/", "")}" />\n`).join(""));
const wanted = path => statSync(path).isDirectory() ? !["node_modules", "docs"].includes(basename(path)) : /\.d\.[cm]?ts$|^package\.json$|^licen[sc]e/i.test(basename(path));
function place(name, from) {
  if (placed.has(name)) return;
  placed.add(name);
  const manifest = manifestOf(name, from), folder = dirname(manifest);
  mkdirSync(dirname(`${modules}/${name}`), { recursive: true });
  cpSync(folder, `${modules}/${name}`, { recursive: true, filter: wanted });
  for (const need in read(manifest).dependencies) place(need, folder);
}
for (const name of globals) place(name, realpathSync(base));
place("@types/draco3dgltf", realpathSync(base));
place("webgpu", realpathSync(`${base}/libraries/graphics`));
place("meshoptimizer", realpathSync(`${base}/libraries/scene`));
const mesh = `${modules}/meshoptimizer`;
for (const [name, entry] of Object.entries(read(`${mesh}/package.json`).exports)) {
  if (name.startsWith("./") && entry.types) cpSync(`${mesh}/${entry.types}`, `${mesh}/${name}.d.ts`);
}
if (key) writeFileSync(`${fresh}/digest`, key);
rmSync(out, { recursive: true, force: true });
renameSync(fresh, out);
