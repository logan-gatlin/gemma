import { array, boolean, input, node, number, setting, string, union, write } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { script, valueOf } from "./spoken.ts";

const one = union(number(), boolean(), string());

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M12.6 4.2 16.4 9l-3.8 4.8M1.8 9H10M6.8 5.8 10 9l-3.2 3.2"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Page Out", description: "Give a value to the script of a web page",
  tags: ["web", "website", "html", "browser", "javascript", "js", "script", "event", "callback", "send", "to page", "output"],
  settings: { name: setting(string(), "value") },
  inputs: { value: input(union(one, array(union(one, array(one)))), null, "What to give to the page.") },
  outputs: {},
  execute({ value, name }, last) {
    if (last.name && last.name !== name) write(valueOf(last.name), null);
    if (name.trim()) write(valueOf(name), value);
    return {};
  },
  display: ({ value, name }) => plate(script(value, name, "out"), field("name")),
});
