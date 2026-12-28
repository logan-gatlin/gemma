import { software } from "./pass.ts";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";

interface Ears<Said> { readonly signal?: AbortSignal; heard(said: Said): void; ended(error: string, clean: boolean): void }
const programOf: (file: string) => string[] = Reflect.get(globalThis, Symbol.for("gemma.program"));
const crowded = /out of (device |host )?memory|OUT_OF_\w*MEMORY|allocat|insufficient|Invalid Buffer/i;
const exhausted = "There is not enough free memory. Close other programs and try again.";

export const faultOf = (error: string, what: string) => crowded.test(error) ? exhausted : `${what} failed: ${error.split("\n")[0]}`;

export function helper<Said>(module: URL, { signal, heard, ended }: Ears<Said>) {
  const file = fileURLToPath(module);
  return Bun.spawn(programOf(file), {
    cwd: dirname(file), env: process.env, stdio: ["ignore", "ignore", "ignore"], serialization: "advanced", signal, killSignal: "SIGKILL", windowsHide: true, ipc: heard,
    onExit: (_, code, killed) => ended(String(killed) === "SIGKILL" ? "out of memory" : `The process ended with ${killed ?? code}`, code === 0),
  });
}

interface Waiting<Order, Result> {
  readonly order: Order; readonly model: string; readonly gpu: boolean;
  resolve(value: Result): void; reject(error: unknown): void;
}

export function service<Order extends object, Result>(program: URL, unsupported?: string) {
  type Request = Waiting<Order, Result>;
  let hired: ReturnType<typeof hire> | undefined;
  function send(request: Request) {
    (hired ??= hire()).send(request);
  }
  function hire() {
    const waits: Request[] = [];
    let cpu: string | undefined;
    function failed(request: Request, error: string) {
      if (request.gpu) send({ ...request, gpu: false });
      else request.reject(unsupported && !crowded.test(error) ? unsupported : faultOf(error, "The model"));
    }
    const child = helper<import("./onnx-job.ts").Reply<Result>>(program, {
      heard({ result, error = "", retry }) {
        const one = waits.shift();
        if (!one) return;
        if (result !== undefined) {
          cpu = one.gpu ? undefined : one.model;
          one.resolve(result);
        } else if (retry) failed(one, error);
        else one.reject(error);
      },
      ended(error, clean) {
        if (hired === own) hired = undefined;
        const left = waits.splice(0);
        if (clean) left.forEach(send);
        else for (const request of left) failed(request, error);
      },
    });
    const own = { cancel() {
      hired = undefined;
      for (const request of waits.splice(0)) request.reject("Cancelled");
      child.kill("SIGKILL");
    }, send(request: Request) {
      const gpu = request.gpu && cpu !== request.model;
      waits.push({ ...request, gpu });
      child.send({ ...request.order, gpu });
    } };
    return own;
  }
  const request = (order: Order, model = "", gpu = !software()) => new Promise<Result>((resolve, reject) => send({ order, model, gpu, resolve, reject }));
  return Object.assign(request, { cancel: () => hired?.cancel() });
}
