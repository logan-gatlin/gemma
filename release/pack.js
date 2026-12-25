import { $ } from "bun";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { archive, folder, name, place, source, version } from "./version.js";

const [, , date] = process.argv;
const work = "target/shipping", built = `${work}/build/release`, media = `${work}/media`, out = "target/shipped";
const whole = `${work}/${folder}`, program = `${whole}/program`, licenses = `${program}/licenses`;
const engine = `${process.cwd()}/${built}/gemma-engine`;
const read = path => readFileSync(path, "utf8").trim();

rmSync(whole, { recursive: true, force: true });
rmSync(out, { recursive: true, force: true });
mkdirSync(licenses, { recursive: true });
mkdirSync(out, { recursive: true });
for (const file of ["gemma", "gemma-engine", "gemma-film", "gemma-live", "gemma-start"]) cpSync(`${built}/${file}`, `${program}/${file}`);
cpSync(`${media}/ffmpeg`, `${program}/ffmpeg`);
cpSync(`${media}/lib`, `${program}/lib`, { recursive: true });
await $`patchelf --set-rpath ${"$ORIGIN/lib"} ${program}/gemma-film`;
await $`ln -s program/gemma ${`${whole}/Install Gemma`}`;

cpSync("libraries", `${program}/libraries`, { recursive: true, filter: path => !["node_modules", "shots.json", "tsconfig.json"].includes(basename(path)) });
for (const file of ["package.json", "bun.lock"]) cpSync(file, `${program}/${file}`);
await $`${engine} install --production --frozen-lockfile --ignore-scripts --no-progress --linker=hoisted`.cwd(program).quiet();
for (const file of ["package.json", "bun.lock"]) rmSync(`${program}/${file}`);
const modules = `${program}/node_modules`, unused = /\.(d\.[cm]?ts|map|md|markdown)$|^(\.bin|\.cache|@types|@webgpu)$/;
for (const path of readdirSync(modules, { recursive: true })) {
  if (unused.test(basename(path))) rmSync(`${modules}/${path}`, { recursive: true, force: true });
}
for (const system of readdirSync(`${modules}/webgpu/dist`)) {
  if (system !== "linux-x64") rmSync(`${modules}/webgpu/dist/${system}`, { recursive: true });
}

const shelf = (title, text) => writeFileSync(`${licenses}/${title}.txt`, `${text}\n`);
const texts = place => readdirSync(place)
  .filter(file => /^(licen[sc]e|copying|notice|copyright|unlicense)/i.test(file) && !/\.(rs|js|json|toml)$/.test(file))
  .sort().flatMap(file => existsSync(`${place}/${file}/.`) ? readdirSync(`${place}/${file}`).map(inner => `${place}/${file}/${inner}`) : [`${place}/${file}`])
  .map(read);
const rule = "\n\n" + "-".repeat(80) + "\n\n";

shelf("Gemma", read("LICENSE"));
shelf("Bun", read("bundle/BUN-LICENSE.txt"));
for (const file of ["assets/fonts/AdwaitaSans", "assets/fonts/CascadiaMono", "libraries/graphics/fonts/NotoSans"]) shelf(basename(file), read(`${file}-LICENSE.txt`));
shelf("Cable sounds", read("assets/cables/LICENSE.txt"));
shelf("Remove Background", read("libraries/graphics/matte-LICENSE.txt"));

const part = name => `${work}/media-work/${readdirSync(`${work}/media-work`).find(file => new RegExp(`^${name}-[0-9a-f]`).test(file))}`;
const nvidia = read(`${part("nv-codec-headers")}/include/ffnvcodec/nvEncodeAPI.h`).split("*/")[0].replace(/^\/?[ *]+/gm, "");
const found = `The complete source, with the script that builds it: https://gemma.logan.md/${place}/${source}`;
shelf("FFmpeg libraries", [`The files in lib are FFmpeg under the LGPL. You may replace them with your own.\n${found}`, read(`${part("ffmpeg")}/COPYING.LGPLv2.1`), "dav1d", read(`${part("dav1d")}/COPYING`), "libvpx", ...texts(part("libvpx")), read(`${part("libvpx")}/PATENTS`), "nv-codec-headers", nvidia].join(rule));
shelf("ffmpeg program", [`The program ffmpeg is FFmpeg with x264 under the GPL. Gemma starts it as a program of its own.\n${found}`, read(`${part("ffmpeg")}/COPYING.GPLv2`), "dav1d", read(`${part("dav1d")}/COPYING`), "nv-codec-headers", nvidia].join(rule));

const packages = readdirSync(modules).filter(name => name !== "@gemma").flatMap(name => name.startsWith("@") ? readdirSync(`${modules}/${name}`).map(inner => `${name}/${inner}`) : [name]);
shelf("JavaScript packages", packages.sort().map(name => {
  const manifest = JSON.parse(read(`${modules}/${name}/package.json`)), said = texts(`${modules}/${name}`);
  return [`${name} ${manifest.version} (${manifest.license})\nhttps://www.npmjs.com/package/${name}`, ...said].join("\n\n");
}).join(rule));

const known = JSON.parse(await $`cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-unknown-linux-gnu --features gemma/shipped`.quiet().text());
const nodes = new Map(known.resolve.nodes.map(node => [node.id, node])), used = new Set();
const own = known.packages.filter(({ name }) => ["gemma", "gemma-film", "gemma-live", "gemma-start"].includes(name)).map(({ id }) => id);
function use(id) {
  if (used.has(id)) return;
  used.add(id);
  for (const dep of nodes.get(id).deps) if (dep.dep_kinds.some(({ kind }) => !kind)) use(dep.pkg);
}
own.forEach(use);
const crates = known.packages.filter(({ id, manifest_path }) => used.has(id) && !known.workspace_members.includes(id) && manifest_path);
const said = new Map(), silent = [];
for (const crate of crates.sort((a, b) => a.name < b.name ? -1 : 1)) {
  const place = join(crate.manifest_path, ".."), file = crate.license_file && relative(".", join(place, crate.license_file));
  const all = [...new Set([...texts(place), ...(file && existsSync(file) ? [read(file)] : [])])];
  if (!all.length) silent.push(crate);
  for (const text of all) said.set(text, [...said.get(text) ?? [], crate]);
}
const title = ({ name, version, license, repository }) => `${name} ${version} (${license ?? "see below"}) ${repository ?? `https://crates.io/crates/${name}`}`;
const groups = [...said].map(([text, crates]) => `${crates.map(title).join("\n")}\n\n${text}`);
if (silent.length) groups.push(`These crates name their license without a text of their own. The texts are above.\n\n${silent.map(crate => `${title(crate)} ${crate.authors.map(author => author.replace(/ *<.*/, "")).join(", ")}`).join("\n")}`);
shelf("Rust crates", [`${crates.length} crates are part of Gemma. The source of each lies at https://crates.io/crates/ under its name.`, ...groups].join(rule));
const rust = "/rust/share/doc/rust";
cpSync(`${rust}/COPYRIGHT-library.html`, `${licenses}/Rust.html`);
shelf("Rust", ["Rust.html lists the parts of the standard library of Rust. These are the licenses it names.", ...["Apache-2.0", "MIT", "Unicode-3.0", "BSD-2-Clause", "LLVM-exception"].map(name => read(`${rust}/licenses/${name}.txt`))].join(rule));

const alike = ["--sort=name", `--mtime=@${date}`, "--owner=0", "--group=0", "--numeric-owner", "--mode=u+rw,go+r,go-w"];
const pack = (from, what, to) => $`tar ${alike} -C ${from} -cf - ${what} | xz -T0 -9 > ${to}`;
await pack(work, folder, `${out}/${archive}`);
const recipe = `${work}/ffmpeg-source`;
rmSync(recipe, { recursive: true, force: true });
mkdirSync(recipe);
cpSync(`${work}/sources`, `${recipe}/sources`, { recursive: true });
for (const file of ["media.sh", "va.c"]) cpSync(`release/${file}`, `${recipe}/${file}`);
await pack(work, "ffmpeg-source", `${out}/${source}`);
console.log(`Gemma ${name} ${version}: ${(Bun.file(`${out}/${archive}`).size / 1e6).toFixed(1)} MB`);
