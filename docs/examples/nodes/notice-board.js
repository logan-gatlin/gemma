import { input, number, ui, setting } from "@gemma/core";

export default {
  name: "Notice Board",
  description: "Show a number on a page that this computer serves",
  settings: { port: setting(number({ min: 1024, max: 65535, step: 1 }), 4001) },
  inputs: { value: input(number(), null, "The number to show.") },
  outputs: {},
  connect({ config, signal }) {
    let shown = "nothing yet";
    const server = Bun.serve({
      hostname: "127.0.0.1",
      port: config.port,
      routes: { "/": () => new Response(shown) },
    });
    signal.addEventListener("abort", () => server.stop());
    return ({ inputs }) => {
      shown = String(inputs.value);
    };
  },
  display: () => [
    ui.number("port", { min: 1024, max: 65535 }),
    ui.ports(ui.readout({ input: "value" }), { input: "value" }),
  ],
};
