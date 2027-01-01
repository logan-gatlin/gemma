import { keyboard, shades } from "../libraries/core/internal.ts";
import type { Given } from "../src/types.ts";

export default ({ toolkit }: Pick<Given, "toolkit">) => ({
  installUi() { Reflect.set(globalThis, Symbol.for("gemma.ui"), toolkit?.(() => ({ keyboard, shades }))); },
  locate: (stack: string) => stack,
  grabbedStarts: () => [],
  drew: () => undefined,
  forgetRows() {},
  nodeError: () => null,
  nodeWaits: () => null,
  mediaError() { throw Error("Only a display can go on without a picture"); },
});
