import { $ } from "bun";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, symlinkSync } from "node:fs";
import parts from "./parts.json";

const [, , place] = process.argv;
const { archive, lists, newer, packages, sources } = parts;
const goal = `${place}/root`, work = `${goal}.new`;
const digest = text => createHash("sha256").update(text).digest("hex");
const mark = digest(JSON.stringify(parts));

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

if (existsSync(`${goal}/${mark}`)) process.exit();
for (const old of ["build", "media", "sources"]) rmSync(`${place}/${old}`, { recursive: true, force: true });
for (const { url, sha256 } of Object.values(sources)) {
  const file = `${place}/sources/${url.split("/").at(-1)}`;
  await Bun.write(file, await get(url, sha256));
}

const known = new Map(), givers = new Map();
for (const [list, sha256] of Object.entries(lists)) {
  const [suite, part] = list.split("/");
  const packed = await get(`${archive}/dists/${suite}/${part}/binary-amd64/Packages.xz`, sha256);
  for (const entry of (await $`xz -dc < ${packed}`.quiet().text()).split("\n\n")) {
    const field = name => entry.match(new RegExp(`^${name}: (.*)$`, "m"))?.[1];
    const name = field("Package");
    if (!name) continue;
    known.set(name, { needs: [field("Pre-Depends"), field("Depends")].filter(Boolean).join(", "), file: field("Filename"), sha256: field("SHA256") });
    for (const given of field("Provides")?.split(", ") ?? []) givers.set(given.split(" ")[0], name);
  }
}

const wanted = new Set();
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

rmSync(work, { recursive: true, force: true });
for (const folder of ["bin", "sbin", "lib", "lib64"]) {
  mkdirSync(`${work}/usr/${folder}`, { recursive: true });
  symlinkSync(`usr/${folder}`, `${work}/${folder}`);
}
for (const folder of ["dev", "proc", "tmp", "build"]) mkdirSync(`${work}/${folder}`);
const debs = [...[...wanted].map(name => known.get(name)), ...Object.entries(newer).map(([file, sha256]) => ({ file, sha256 }))];
const kept = sha256 => `${work}/tmp/${sha256}.deb`, queue = [...debs];
await Promise.all(Array.from({ length: 12 }, async () => {
  while (queue.length) {
    const { file, sha256 } = queue.pop();
    await Bun.write(kept(sha256), await get(`${archive}/${file}`, sha256));
  }
}));
for (const file of debs.map(({ sha256 }) => kept(sha256))) {
  const part = (await $`ar t ${file}`.text()).split("\n").find(name => name.startsWith("data.tar"));
  const packing = { zst: "zstd", xz: "xz", gz: "gzip" }[part.split(".").at(-1)];
  await $`ar p ${file} ${part} | ${packing} -dc | tar -x --keep-directory-symlink --no-same-owner -C ${work}`;
  rmSync(file);
}
for (const [name, to] of Object.entries({ awk: "gawk", cc: "gcc", "c++": "g++", sh: "dash" })) {
  if (!existsSync(`${work}/usr/bin/${name}`)) symlinkSync(to, `${work}/usr/bin/${name}`);
}
await $`cat ${work}/usr/share/ca-certificates/mozilla/*.crt > ${work}/etc/ssl/certs/ca-certificates.crt`;
await Bun.write(`${work}/${mark}`, "");
rmSync(goal, { recursive: true, force: true });
renameSync(work, goal);
console.log(`Ubuntu 22.04 with ${wanted.size} packages, ${readdirSync(`${goal}/usr/bin`).length} programs`);
