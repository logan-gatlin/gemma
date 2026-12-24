export default (ends) => {
  "use strict";
  const { program, mute, over } = ends;
  const { closeSync, readSync, writeSync } = process.getBuiltinModule("node:fs");
  const nap = new Int32Array(new SharedArrayBuffer(4)), letter = new Uint8Array(65536);
  let pipe, rest, greeted, text;

  const pause = () => Atomics.wait(nap, 0, 0, 1);

  function start() {
    if (pipe !== undefined) return;
    const child = Bun.spawn([program], { stdio: ["ignore", "ignore", "ignore", "pipe"] });
    child.unref();
    [pipe, rest, greeted, text] = [child.stdio[3], "", false, new TextDecoder()];
  }

  function tell(order) {
    if (pipe === undefined) return;
    const bytes = Buffer.from(JSON.stringify(order) + "\n");
    for (let at = 0; at < bytes.length;) {
      try {
        at += writeSync(pipe, bytes, at);
      } catch (error) {
        if (error.code !== "EAGAIN") return;
        pause();
      }
    }
  }

  function hear() {
    if (pipe === undefined) return [];
    for (;;) {
      let count = 0;
      try {
        count = readSync(pipe, letter);
      } catch (error) {
        if (error.code === "EAGAIN") break;
      }
      if (!count) {
        closeSync(pipe);
        pipe = undefined;
        return greeted ? over() : mute();
      }
      greeted = true;
      rest += text.decode(letter.subarray(0, count), { stream: true });
    }
    const lines = rest.split("\n");
    rest = lines.pop();
    return lines.map(line => JSON.parse(line));
  }

  return { start, tell, hear, pause };
};
