import { any, array, input, node, number, output, read, setting, string, typeOf, union } from "@gemma/core";
import { received } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { script, valueOf } from "./spoken.ts";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.4 4.2 1.6 9l3.8 4.8M8 9h8.2m-3.2-3.2L16.2 9 13 12.2"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Page In", description: "Take a value that the script of a web page sets",
  tags: ["web", "website", "html", "browser", "javascript", "js", "script", "attribute", "parameter", "variable", "receive", "from page", "input"],
  settings: { name: setting(string(), "value") },
  inputs: { otherwise: input(union(any(), array(any())), 0, "What comes out until the page sets a value of the same kind.") },
  outputs: () => ({ value: output(typeOf("otherwise") ?? number(), "The value that the page set last.") }),
  execute: ({ otherwise, name }) => ({ value: name && name.trim() ? received("value", read(valueOf(name))) ?? otherwise : otherwise }),
  display({ name }, { value }) {
    return plate(script(value, name, "in"), field("name"), field("otherwise"));
  },
});
