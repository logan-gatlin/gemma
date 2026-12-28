import { createHash } from "node:crypto";
import { chmodSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, symlinkSync } from "node:fs";
import { basename, resolve } from "node:path";
import parts from "./parts.json";
import { deb, untar } from "./unpack.js";

const [, , date, system = "linux"] = process.argv;
const { apple, archive, lists, newer, packages, sources, tools } = parts;
const mac = system === "macos";
if (mac !== (process.platform === "darwin")) throw new Error(`Gemma for ${system} is not built on ${process.platform}`);
const place = mac ? "/private/var/tmp/gemma-shipping" : "target/shipping", root = `${place}/root`, fresh = `${root}.new`;
const digest = bytes => createHash("sha256").update(bytes).digest("hex");
const mark = digest(readFileSync("release/parts.json"));

async function get(url, sha256) {
  for (let tries = 0; ; tries++) {
    try {
      const answer = await fetch(url);
      if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
      const bytes = new Uint8Array(await answer.arrayBuffer());
      if (digest(bytes) !== sha256) throw new Error(`${url}: wrong checksum`);
      return bytes;
    } catch (error) {
      if (tries === 4) throw error;
      await Bun.sleep(1000 << tries);
    }
  }
}

function run(words, options) {
  const { exitCode } = Bun.spawnSync(words, { stdio: ["ignore", "inherit", "inherit"], ...options });
  if (exitCode) throw new Error(`${words.at(-1)} failed`);
}

const program = (root, name) => {
  const libraries = `${root}/usr/lib/x86_64-linux-gnu`;
  return [`${libraries}/ld-linux-x86-64.so.2`, "--library-path", libraries, `${root}/usr/bin/${name}`];
};

const settings = {
  CARGO_HOME: `${mac ? "" : "/build/"}${place}/cargo`, HOME: "/tmp", LANG: mac ? "en_US.UTF-8" : "C.UTF-8", SOURCE_DATE_EPOCH: date,
  ...mac && { MACOSX_DEPLOYMENT_TARGET: "13.0", ZERO_AR_DATE: "1" },
};

const within = (root, online, ...words) => run(mac ? [
  "env", "-i", ...Object.entries(settings).map(pair => pair.join("=")), `PATH=${root}/rust/bin:${root}/bin:/usr/bin:/bin:/usr/sbin:/sbin`,
  ...online ? [] : ["sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"], ...words,
] : [
  ...program(root, "bwrap"), "--die-with-parent", "--unshare-pid", "--bind", root, "/", "--bind", process.cwd(), "/build",
  ...online ? ["--ro-bind", "/etc/resolv.conf", "/etc/resolv.conf"] : ["--unshare-net"],
  "--ro-bind", process.execPath, "/usr/bin/bun", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--chdir", "/build", "--clearenv",
  ...Object.entries({ ...settings, PATH: "/rust/bin:/usr/bin:/mingw/bin" }).flatMap(pair => ["--setenv", ...pair]), ...words,
]);

async function chosen() {
  const known = new Map(), givers = new Map(), wanted = new Set();
  for (const [list, sha256] of Object.entries(lists)) {
    const [suite, part] = list.split("/");
    const packed = await get(`${archive}/dists/${suite}/${part}/binary-amd64/Packages.gz`, sha256);
    for (const entry of Buffer.from(Bun.gunzipSync(packed)).toString().split("\n\n")) {
      const field = name => entry.match(new RegExp(`^${name}: (.*)$`, "m"))?.[1];
      const name = field("Package");
      if (!name) continue;
      known.set(name, { needs: [field("Pre-Depends"), field("Depends")].filter(Boolean).join(", "), file: field("Filename"), sha256: field("SHA256") });
      for (const given of field("Provides")?.split(", ") ?? []) givers.set(given.split(" ")[0], name);
    }
  }
  function want(name) {
    if (wanted.has(name)) return;
    wanted.add(name);
    for (const need of known.get(name).needs.split(", ").filter(Boolean)) {
      const ways = need.split(" | ").map(way => way.split(/[ :]/)[0]);
      const way = ways.find(way => known.has(way)) ?? ways.map(way => givers.get(way)).find(Boolean);
      if (!way) throw new Error(`${name} needs ${need}`);
      want(way);
    }
  }
  packages.forEach(want);
  for (const [file, sha256] of Object.entries(newer)) Object.assign(known.get(basename(file).split("_")[0]), { file, sha256 });
  return [...wanted].map(name => known.get(name));
}

async function bring(tools) {
  for (const old of ["build", "sources", "tools", "root.new"]) rmSync(`${place}/${old}`, { recursive: true, force: true });
  for (const [folder, list] of Object.entries({ sources, tools })) {
    await Promise.all(Object.values(list).map(async ({ url, sha256 }) => Bun.write(`${place}/${folder}/${basename(url)}`, await get(url, sha256))));
  }
}

async function finish() {
  await Bun.write(`${fresh}/${mark}`, "");
  rmSync(root, { recursive: true, force: true });
  renameSync(fresh, root);
}

async function prepareMac() {
  await bring(apple);
  const bin = `${fresh}/bin`, shelf = `${place}/tools`;
  for (const folder of [bin, `${fresh}/rust`, `${shelf}/pkgconf`]) mkdirSync(folder, { recursive: true });
  for (const [name, { url }] of Object.entries(apple)) {
    const to = name === "pkgconf" ? `${shelf}/pkgconf` : `${fresh}/rust`;
    if (url.endsWith(".xz")) run(["tar", "xf", `${shelf}/${basename(url)}`, "-C", to, `--strip-components=${name === "pkgconf" ? 1 : 2}`]);
  }
  run(["unzip", "-q", `${shelf}/ninja-mac.zip`, "-d", bin]);
  cpSync(`${shelf}/meson.pyz`, `${bin}/meson`);
  chmodSync(`${bin}/meson`, 0o755);
  symlinkSync(process.execPath, `${bin}/bun`);
  within(fresh, false, "meson", "setup", "--default-library=static", `${shelf}/pkgconf/made`, `${shelf}/pkgconf`);
  within(fresh, false, "ninja", "-C", `${shelf}/pkgconf/made`, "pkgconf");
  cpSync(`${shelf}/pkgconf/made/pkgconf`, `${bin}/pkg-config`);
  await finish();
}

async function prepare() {
  await bring(tools);
  for (const folder of ["bin", "sbin", "lib", "lib64"]) {
    mkdirSync(`${fresh}/usr/${folder}`, { recursive: true });
    symlinkSync(`usr/${folder}`, `${fresh}/${folder}`);
  }
  for (const folder of ["dev", "proc", "tmp", "build", "rust", "mingw"]) mkdirSync(`${fresh}/${folder}`);
  const queue = await chosen(), late = [], count = queue.length;
  await Promise.all(Array.from({ length: 12 }, async () => {
    while (queue.length) {
      const { file, sha256 } = queue.pop();
      const { packing, packed } = deb(await get(`${archive}/${file}`, sha256));
      if (packing === "xz") late.push(packed);
      else untar(packing === "gz" ? Bun.gunzipSync(packed) : Bun.zstdDecompressSync(packed), fresh);
    }
  }));
  for (const packed of late) {
    const { stdout, success } = Bun.spawnSync([...program(fresh, "xz"), "-dc"], { stdin: packed, stderr: "inherit" });
    if (!success) throw new Error("xz failed");
    untar(stdout, fresh);
  }
  for (const [name, to] of Object.entries({ awk: "gawk", cc: "gcc", "c++": "g++", sh: "dash" })) {
    if (!existsSync(`${fresh}/usr/bin/${name}`)) symlinkSync(to, `${fresh}/usr/bin/${name}`);
  }
  const signers = `${fresh}/usr/share/ca-certificates/mozilla`;
  await Bun.write(`${fresh}/etc/ssl/certs/ca-certificates.crt`, readdirSync(signers).sort().map(file => readFileSync(`${signers}/${file}`)).join(""));
  for (const [name, { url }] of Object.entries(tools)) {
    const [to, depth] = name === "mingw" ? ["/mingw", 1] : ["/rust", 2];
    if (url.endsWith(".xz")) within(fresh, false, "tar", "xf", `${place}/tools/${basename(url)}`, "-C", to, `--strip-components=${depth}`, "--no-same-owner");
  }
  await finish();
  console.log(`Ubuntu 22.04 with ${count} packages, ${readdirSync(`${root}/usr/bin`).length} programs`);
}

if (!readdirSync("bundle").includes(`bun-${Bun.version}.sha256`)) throw new Error(`Bun ${Bun.version} is not the one that Gemma ships`);
if (!existsSync(`${root}/${mark}`)) await (mac ? prepareMac : prepare)();
for (const [folder, more] of [["modules", ["--production"]], ["typing", []]]) {
  const modules = `${place}/${folder}`;
  rmSync(modules, { recursive: true, force: true });
  for (const file of ["package.json", "bun.lock", ...new Bun.Glob("libraries/*/package.json").scanSync()]) cpSync(file, `${modules}/${file}`);
  run([process.execPath, "install", ...more, "--frozen-lockfile", "--ignore-scripts", "--no-progress", "--linker=hoisted", `--cache-dir=${resolve(place)}/npm`], { cwd: modules });
}
const targets = mac ? { macos: "aarch64-apple-darwin" } : { linux: "x86_64-unknown-linux-gnu", windows: "x86_64-pc-windows-gnullvm" };
within(root, true, "cargo", "fetch", "--locked", "--target", "wasm32-unknown-unknown", ...Object.values(targets).flatMap(target => ["--target", target]));
within(root, false, "bash", "release/inside.sh", date, system, place, targets[system]);
