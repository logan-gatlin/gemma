import { internal } from "@gemma/core/internal.ts";
import { write } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { script, valueOf } from "./spoken.ts";

type Item = number | boolean | string;

type Row = {
  /** What to give to the page. */
  value: Item | readonly (Item | readonly Item[])[];
};

export default class PageOut {
  static [internal] = { access: "network" };
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12.6 4.2 16.4 9l-3.8 4.8M1.8 9H10M6.8 5.8 10 9l-3.2 3.2"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Page Out",
    description: "Give a value to the script of a web page",
    tags: ["web", "website", "html", "browser", "javascript", "js", "script", "event", "callback", "send", "to page", "output"],
  };
  name = "value";

  wire = "";

  execute({ value }: Row) {
    const wire = this.name.trim() ? valueOf(this.name) : "";
    if (this.wire && this.wire !== wire) write(this.wire, null);
    this.wire = wire;
    if (wire) write(wire, value);
  }

  display({ value }: Partial<Row>) {
    return plate(script(value, this.name, "out"), field("name"));
  }
}
