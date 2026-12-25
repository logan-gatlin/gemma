import { readFileSync } from "node:fs";
import minerals from "../src/release/minerals.json";

const { version } = Bun.TOML.parse(readFileSync("Cargo.toml", "utf8")).package;
const [, patch] = version.match(/^0\.0\.([1-9]\d*)$/) ?? [];
if (!patch) throw new Error(`${version} is not a 0.0.x version`);
const name = minerals[patch] ?? patch;
const system = "linux-x86_64", folder = `Gemma-${name}`, archive = `${folder}.tar.xz`, source = "ffmpeg-source.tar.xz";
const place = `releases/${version}/${system}`;
export { archive, folder, name, place, source, system, version };
