import type { Door } from "@gemma/core";
import { ready, simpler } from "./simplify.ts";
import type { Made, Order, Plain } from "./coarse.ts";

type Desk = Door<{ readonly id: number | undefined; readonly made: Made }, Order & { readonly port?: undefined } | { readonly port: Desk }>;
declare const self: Desk;
const beside = !Bun.isMainThread;
let last = ready;

async function made(surface: Plain) {
  const steps = simpler(surface, beside ? Infinity : 60_000);
  for (;;) {
    const { done, value } = steps.next();
    if (done) return value;
    if (!beside) await Bun.sleep(16);
  }
}

function listen(port: Desk) {
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    const { id, surface, cells, answer } = data;
    last = last.then(async () => {
      (answer ?? port).postMessage({ id, made: await made(surface) });
      if (!cells) return;
      Atomics.store(cells, 0, 1);
      Atomics.notify(cells, 0);
    });
  };
}
listen(self);
