import { $ } from "bun";
import { archive, name, place, source, system, version } from "./version.js";

const site = "https://logan.md/gemma", made = "target/shipped", bucket = "gemma-releases";
const put = (from, to) => $`wrangler r2 object put ${`${bucket}/${to}`} --file ${`${made}/${from}`} --remote`;
const next = await Bun.file(`${made}/latest.json`).json(), commit = (await Bun.file(`${made}/commit`).text()).trim();
if (next.version !== version) throw new Error(`${made} holds ${next.version}. Run just release first.`);
const passed = await Bun.file("target/installed/passed").text().catch(() => "");
if (passed.trim() !== next.files[system].sha256) throw new Error(`${archive} has not passed the check of an installed Gemma. Run just installed first.`);
const answer = await fetch(`${site}/latest.json`);
if (!answer.ok && answer.status !== 404) throw new Error(`${site} answers ${answer.status}`);
const known = answer.ok ? (await answer.json()).version : "0.0.0";
if (Bun.semver.order(version, known) <= 0) throw new Error(`${known} is out already. Raise the version in Cargo.toml.`);
for (const file of [archive, source]) {
  const there = await fetch(`${site}/${place}/${file}`, { method: "HEAD" });
  if (!there.ok) await put(file, `${place}/${file}`);
  else if (+there.headers.get("Content-Length") !== Bun.file(`${made}/${file}`).size) throw new Error(`${version} has another ${file} already. Raise the version in Cargo.toml.`);
}
const { file, sha256 } = next.files[system], given = await fetch(site + file);
const print = new Bun.CryptoHasher("sha256").update(await given.arrayBuffer()).digest("hex");
if (print !== sha256) throw new Error(`${site}${file} is not the archive that was signed. Raise the version in Cargo.toml.`);
await put("latest.json", "latest.json");
await $`git tag ${version} ${commit}`;
console.log(`Gemma ${name} ${version} is out`);
