const hook: { (codes: readonly string[]): void; readonly live: boolean } | undefined = Reflect.get(globalThis, Symbol.for("gemma.foresee"));
export const foresee = (codes: (live: boolean) => readonly string[]) => hook?.(codes(hook.live));
