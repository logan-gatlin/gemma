import type { ColumnReader } from "@gemma/graphics/pass.ts";

export const { columnOf }: ColumnReader = Reflect.get(globalThis, Symbol.for("gemma.media"));
