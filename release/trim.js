import { existsSync, readdirSync, rmSync } from "node:fs";

const { platform, arch } = process, dist = new URL("../libraries/graphics/node_modules/webgpu/dist/", import.meta.url);
const own = [`${platform}-${arch}`, `${platform}-universal`];
for (const system of existsSync(dist) ? readdirSync(dist) : [])
  if (!own.includes(system)) rmSync(new URL(system, dist), { recursive: true });
