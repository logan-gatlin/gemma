import { createPublicKey, verify } from "node:crypto";
import letter from "./latest.json";

const key = "4ee8cc2f8032d26ea77a3c3c08e5fd213e7f3594dec4583054378d7958b8b20a";
const system = "linux-x86_64";
const { size, sha256, signature } = letter.files[system];

const said = [letter.version, letter.name, system, size, sha256].join(" ");
const x = Buffer.from(key, "hex").toString("base64url");
const known = createPublicKey({
  format: "jwk",
  key: { kty: "OKP", crv: "Ed25519", x },
});
const good = verify(null, Buffer.from(said), known, Buffer.from(signature, "hex"));

console.log(good ? "This letter is real" : "Somebody changed this letter");
