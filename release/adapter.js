import { appendFileSync } from "node:fs";

const windows = process.platform === "win32";
const { create } = await import(Bun.resolveSync("webgpu", `${process.cwd()}/libraries/graphics`));
const gpu = create([]);
const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
if (!adapter) {
  if (windows) throw new Error("No WARP adapter");
  console.log("This Mac offers no Metal device");
  appendFileSync(process.env.GITHUB_ENV, "GEMMA_NO_GRAPHICS=1\n");
} else {
  const { vendor, architecture, device, description, isFallbackAdapter } = adapter.info;
  console.log({ vendor, architecture, device, description, isFallbackAdapter });
  if (windows && architecture !== "warp") throw new Error("Expected the WARP software adapter");
  console.log([...adapter.features]);
  const opened = await adapter.requestDevice({ requiredFeatures: ["float32-filterable", "texture-component-swizzle"] });
  opened.destroy();
}
