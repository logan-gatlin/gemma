const hook: ((codes: readonly string[]) => void) | undefined = Reflect.get(globalThis, Symbol.for("gemma.foresee"));
export const foresee = (codes: () => readonly string[]) => hook?.(codes());
