import { $ } from "bun";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { basename, join, relative } from "node:path";
import { archive, folder, name, place, source, version } from "./version.js";

const [, , date, system, work, target] = process.argv;
const windows = system === "windows", mac = system === "macos", exe = windows ? ".exe" : "";
const built = `${work}/build/${target}/release`, media = `${work}/${system}/media`, out = "target/shipped";
const whole = `${work}/${folder}`, app = `${whole}/Gemma.app/Contents`, program = mac ? `${app}/Resources` : `${whole}/program`;
const programs = mac ? `${app}/MacOS` : program, libraries = mac ? `${app}/Frameworks` : windows ? program : `${program}/lib`, licenses = `${program}/licenses`;
const read = path => readFileSync(path, "utf8").trim();

rmSync(whole, { recursive: true, force: true });
rmSync(out, { recursive: true, force: true });
cpSync(`${work}/modules`, program, { recursive: true, verbatimSymlinks: true });
mkdirSync(licenses);
mkdirSync(out, { recursive: true });
mkdirSync(programs, { recursive: true });
for (const file of ["gemma", "gemma-engine", "gemma-film", "gemma-live", "gemma-start"]) cpSync(`${built}/${file}${exe}`, `${programs}/${file}${exe}`);
cpSync(`${media}/ffmpeg${exe}`, `${programs}/ffmpeg${exe}`);
cpSync(`${media}/lib`, libraries, { recursive: true });
if (windows) cpSync(`${built}/gemma-start.exe`, `${whole}/Gemma.exe`);
else if (mac) {
  cpSync(`${work}/Gemma.icns`, `${program}/Gemma.icns`);
  for (const [name, to] of Object.entries({ lib: "Frameworks", libraries: "Resources/libraries", licenses: "Resources/licenses" })) symlinkSync(`../${to}`, `${programs}/${name}`);
  const facts = {
    CFBundleDevelopmentRegion: "en", CFBundleExecutable: "gemma", CFBundleIdentifier: "md.logan.gemma", CFBundleInfoDictionaryVersion: "6.0", CFBundleName: "Gemma",
    CFBundleIconFile: "Gemma.icns", CFBundlePackageType: "APPL", CFBundleShortVersionString: version, CFBundleVersion: version, LSMinimumSystemVersion: "13.0",
    NSMicrophoneUsageDescription: "A node in your project listens to this microphone.",
  };
  const lines = Object.entries(facts).map(([key, value]) => `<key>${key}</key><string>${value}</string>\n`).join("");
  writeFileSync(`${app}/Info.plist`, `<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict>\n${lines}<key>NSHighResolutionCapable</key><true/>\n</dict></plist>\n`);
} else {
  await $`patchelf --set-rpath ${"$ORIGIN/lib"} ${program}/gemma-film`;
  await $`ln -s program/gemma ${`${whole}/Install Gemma`}`;
}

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

const shelf = (title, text) => writeFileSync(`${licenses}/${title}.txt`, `${text}\n`);
const texts = place => readdirSync(place)
  .filter(file => /^(licen[sc]e|copying|notice|copyright|unlicense)/i.test(file) && !/\.(rs|js|json|toml)$/.test(file))
  .sort().flatMap(file => existsSync(`${place}/${file}/.`) ? readdirSync(`${place}/${file}`).map(inner => `${place}/${file}/${inner}`) : [`${place}/${file}`])
  .map(read);
const rule = "\n\n" + "-".repeat(80) + "\n\n";

shelf("Gemma", read("LICENSE"));
shelf("Bun", read("bundle/BUN-LICENSE.txt"));
for (const file of ["assets/fonts/AdwaitaSans", "assets/fonts/CascadiaMono", "assets/fonts/Besley", "libraries/graphics/fonts/NotoSans"]) shelf(basename(file), read(`${file}-LICENSE.txt`));
shelf("Cable sounds", read("assets/cables/LICENSE.txt"));
shelf("Remove Background", read("libraries/graphics/matte-LICENSE.txt"));

const part = name => `${work}/${system}/media-work/${readdirSync(`${work}/${system}/media-work`).find(file => new RegExp(`^${name}-[0-9a-f]`).test(file))}`;
const nvidia = read(`${part("nv-codec-headers")}/include/ffnvcodec/nvEncodeAPI.h`).split("*/")[0].replace(/^\/?[ *]+/gm, "");
const found = `The complete source, with the script that builds it: https://gemma.logan.md/${place}/${source}`;
shelf("FFmpeg libraries", [`The files in ${mac ? "Frameworks" : "lib"} are FFmpeg under the LGPL. You may replace them with your own.\n${found}`, read(`${part("ffmpeg")}/COPYING.LGPLv2.1`), "dav1d", read(`${part("dav1d")}/COPYING`), "libvpx", ...texts(part("libvpx")), read(`${part("libvpx")}/PATENTS`), "nv-codec-headers", nvidia].join(rule));
shelf("ffmpeg program", [`The program ffmpeg is FFmpeg with x264 under the GPL. Gemma starts it as a program of its own.\n${found}`, read(`${part("ffmpeg")}/COPYING.GPLv2`), "dav1d", read(`${part("dav1d")}/COPYING`), "nv-codec-headers", nvidia].join(rule));

const packages = [modules, `${types}/node_modules`].flatMap(modules => readdirSync(modules)
  .flatMap(name => name.startsWith("@") ? readdirSync(`${modules}/${name}`).map(inner => `${name}/${inner}`) : [name])
  .map(name => [name, `${modules}/${name}`]));
shelf("JavaScript packages", packages.sort().map(([name, folder]) => {
  const manifest = JSON.parse(read(`${folder}/package.json`)), said = texts(folder);
  return [`${name} ${manifest.version} (${manifest.license})\nhttps://www.npmjs.com/package/${name}`, ...said].join("\n\n");
}).join(rule));

const known = JSON.parse(await $`cargo metadata --format-version 1 --locked --offline --filter-platform ${target} --features gemma/shipped`.quiet().text());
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
const rust = `${mac ? `${work}/root` : ""}/rust/share/doc/rust`;
cpSync(`${rust}/COPYRIGHT-library.html`, `${licenses}/Rust.html`);
shelf("Rust", ["Rust.html lists the parts of the standard library of Rust. These are the licenses it names.", ...["Apache-2.0", "MIT", "Unicode-3.0", "BSD-2-Clause", "LLVM-exception"].map(name => read(`${rust}/licenses/${name}.txt`))].join(rule));

if (windows) shelf("Windows runtime", ["LLVM", read("/mingw/LICENSE.TXT")].join(rule));

if (mac) {
  const stamp = new Date(date * 1000).toISOString().replace(/[-T]|:(?=..:)/g, "").replace(":", ".").slice(0, 15), zip = `${process.cwd()}/${out}/${archive.replace(".tar.xz", ".zip")}`;
  const told = await $`grep -rlF ${process.cwd()} ${whole}`.nothrow().text();
  if (told) throw new Error(`These files name the folder of the build:\n${told}`);
  const parts = [`${modules}/webgpu/dist/${graphics}/dawn.node`, ...readdirSync(libraries).map(file => `${libraries}/${file}`), ...["gemma-film", "gemma-live", "gemma-start", "ffmpeg"].map(file => `${programs}/${file}`)];
  await $`codesign --force --sign - ${parts}`;
  await $`codesign --force --sign - ${whole}/Gemma.app`;
  await $`codesign --verify --deep --strict ${whole}/Gemma.app`;
  await $`find Gemma.app -exec touch -h -t ${stamp} {} + && find Gemma.app | sort | zip -q -9 -X -y -@ ${zip}`.cwd(whole).env({ ...process.env, TZ: "UTC", LC_ALL: "C" });
  console.log(`Gemma ${name} ${version} for ${target}`);
  process.exit();
}

const alike = ["--sort=name", `--mtime=@${date}`, "--owner=0", "--group=0", "--numeric-owner", "--mode=u+rw,go+r,go-w"];
const pack = (from, what, to) => $`tar ${alike} -C ${from} -cf - ${what} | xz -T4 -9 > ${to}`;
if (windows) await $`find ${folder} -exec touch -d @${date} {} + && find ${folder} | sort | zip -q -9 -X -@ ${`${process.cwd()}/${out}/${archive.replace(".tar.xz", ".zip")}`}`.cwd(work).env({ ...process.env, TZ: "UTC", LC_ALL: "C" });
else await pack(work, folder, `${out}/${archive}`);
const recipe = `${work}/ffmpeg-source`;
rmSync(recipe, { recursive: true, force: true });
mkdirSync(recipe);
cpSync(`${work}/sources`, `${recipe}/sources`, { recursive: true });
for (const file of ["media.sh", "va.c"]) cpSync(`release/${file}`, `${recipe}/${file}`);
await pack(work, "ffmpeg-source", `${out}/${source}`);
console.log(`Gemma ${name} ${version} for ${target}`);
