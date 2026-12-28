import { dirname } from "node:path";
import { fileURLToPath } from "node:url";

interface Ears<Said> { readonly signal?: AbortSignal; heard(said: Said): void; ended(error: string, clean: boolean): void }
const programOf: (file: string) => string[] = Reflect.get(globalThis, Symbol.for("gemma.program"));
const crowded = /out of (device |host )?memory|OUT_OF_\w*MEMORY|allocat|insufficient|Invalid Buffer/i;
const exhausted = "There is not enough free memory for this picture. Close other programs and try again.";

export const faultOf = (error: string, what: string) => crowded.test(error) ? exhausted : `${what} failed: ${error.split("\n")[0]}`;

export function helper<Said>(module: URL, { signal, heard, ended }: Ears<Said>) {
  const file = fileURLToPath(module);
  return Bun.spawn(programOf(file), {
    cwd: dirname(file), env: process.env, stdio: ["ignore", "ignore", "ignore"], serialization: "advanced", signal, killSignal: "SIGKILL", windowsHide: true, ipc: heard,
    onExit: (_, code, killed) => ended(String(killed) === "SIGKILL" ? "out of memory" : `The process ended with ${killed ?? code}`, code === 0),
  });
}
