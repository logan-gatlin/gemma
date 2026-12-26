import { number, output, ui, setting } from "@gemma/core";

export default {
  name: "Doorbell",
  description: "Count how often somebody opens a page on this computer",
  settings: { port: setting(number({ min: 1024, max: 65535, step: 1 }), 4000) },
  outputs: { rings: output(number(), "How often it rang.") },
  connect({ config, emit, signal }) {
    let rings = 0;
    const server = Bun.serve({
      hostname: "127.0.0.1",
      port: config.port,
      routes: {
        "/": () => {
          rings += 1;
          emit({ rings });
          return new Response("Ding dong");
        },
      },
    });
    signal.addEventListener("abort", () => server.stop());
    emit({ rings });
  },
  display: () => [
    ui.number("port", { min: 1024, max: 65535 }),
    ui.ports(ui.readout({ output: "rings" }), { output: "rings" }),
  ],
};
