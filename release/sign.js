import { $ } from "bun";
import { createHash, createPrivateKey, createPublicKey, sign } from "node:crypto";
import { readFileSync } from "node:fs";
import known from "../src/release/key.json";
import { archive, name, place, system, version } from "./version.js";

const bytes = readFileSync(`target/shipped/${archive}`), size = bytes.length;
const sha256 = createHash("sha256").update(bytes).digest("hex");
const secret = process.env.GEMMA_KEY ?? await $`${process.env.HOME}/.local/bin/op-cached read ${"op://Agents/Gemma release key/credential"}`.quiet().text();
const key = createPrivateKey({ key: Buffer.from(secret.trim(), "base64"), format: "der", type: "pkcs8" });
const own = createPublicKey(key).export({ format: "der", type: "spki" }).subarray(-32).toString("hex");
if (own !== known) throw new Error("This key does not belong to src/release/key.json");
const signature = sign(null, Buffer.from(`${version} ${name} ${system} ${size} ${sha256}`), key).toString("hex");
const files = { [system]: { file: `/${place}/${archive}`, size, sha256, signature } };
await Bun.write("target/shipped/latest.json", JSON.stringify({ version, name, files }, null, 2) + "\n");
console.log(`Signed Gemma ${name} ${version}: target/shipped`);
