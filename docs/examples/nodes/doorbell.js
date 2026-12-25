import { integer, number, output, ui } from "@gemma/core";

export default {
  name: "Doorbell",
  description: "Count how often somebody opens a page on this computer",
  config: { port: 4000 },
  validate: { port: integer({ min: 1024, max: 65535 }) },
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
  display: [
    ui.number("port", { format: "integer", min: 1024, max: 65535 }),
    ui.ports(ui.readout({ output: "rings" }), { output: "rings" }),
  ],
};
