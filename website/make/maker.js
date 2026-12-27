import { build } from "./build.js";

let turn = Promise.resolve();
process.on("message", ({ whole }) => {
  turn = turn.then(async () => {
    try {
      const { wrong } = await build({ whole, tell: path => process.send({ path }) });
      process.send({ wrong });
    } catch (error) { process.send({ fault: String(error?.stack ?? error) }); }
  });
});
process.on("disconnect", () => process.exit());
