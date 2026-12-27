import { steer, type Places } from "./resolution.ts";

export default (places: Places) => Bun.plugin({ name: "gemma", setup: build => steer(build, () => places) });
