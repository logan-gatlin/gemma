import type clock from "../src/clock.ts";
import type telling from "../src/telling.ts";
import type { Core, Makes } from "../src/types.ts";
import type ui from "../src/ui.ts";
import type { Parts } from "./stand.ts";
import type { Grounds } from "./world.ts";

export const names: readonly (keyof Makes)[];
export const words: readonly (keyof Core)[];
export const shared: (...given: Grounds) => { readonly clock: typeof clock; readonly telling: typeof telling };
export const engine: (...given: Grounds) => Parts & { readonly core: Core; readonly ui: typeof ui };
