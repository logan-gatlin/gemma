import { ready, simpler } from "./simplify.js";

const beside = !Bun.isMainThread;
let last = ready;

async function made(surface) {
  const steps = simpler(surface, beside ? Infinity : 60_000);
  for (;;) {
    const { done, value } = steps.next();
    if (done) return value;
    if (!beside) await Bun.sleep(16);
  }
}

function listen(port) {
  port.onmessage = ({ data: { port: more, id, surface, cells, answer } }) => {
    if (more) return listen(more);
    last = last.then(async () => {
      (answer ?? port).postMessage({ id, made: await made(surface) });
      if (!cells) return;
      Atomics.store(cells, 0, 1);
      Atomics.notify(cells, 0);
    });
  };
}
listen(self);
