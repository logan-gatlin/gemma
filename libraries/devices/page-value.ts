import { any, input, instruments, node, number, output, ui, setting, string, union, array, typeOf } from "@gemma/core";
import { arrived } from "@gemma/core/internal.ts";
import { middle, plate, valueOf, width } from "./spoken.ts";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.4 4.2 1.6 9l3.8 4.8M8 9h8.2m-3.2-3.2L16.2 9 13 12.2"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Page Value", description: "Take a value that the script of a web page sets",
  tags: ["web", "website", "html", "browser", "javascript", "js", "script", "attribute", "parameter", "variable", "receive", "from page", "input"],
  settings: { name: setting(string(), "value") },
  inputs: { otherwise: input(union(any(), array(any())), 0, "What comes out until the page sets a value of the same kind.") },
  outputs: () => ({ value: output(typeOf("otherwise") ?? number(), "The value that the page set last.") }),
  connect({ config, watch, emit }) {
    watch(valueOf(config.name), ([value]: readonly [unknown]) => emit({ value }));
  },
  inFilm: true,
  execute: ({ otherwise }) => ({ value: arrived()?.value ?? otherwise }),
  display({ config, ports: { otherwise }, outputs }) {
    return [
      ui.ports(plate(outputs.value, otherwise.connected ? otherwise.shape : number(), config.name, "in"), { output: "value" }),
      ui.textLine("name"),
      otherwise.connected ? instruments.mount(ui.fixed(width, 2 * middle - 20, instruments.face(width, 2 * middle - 20, p => {
        p.well(0, 0, width, 2 * middle - 20);
        p.value(otherwise.value, { x: 12, y: middle - 10, width: width - 24, size: 18, shape: otherwise.shape });
      })), { otherwise: middle - 10 }) : ui.number("otherwise"),
    ];
  },
});
