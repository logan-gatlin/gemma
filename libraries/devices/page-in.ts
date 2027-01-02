import { read, type Kind } from "@gemma/core";
import { internal, received, typeOf } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { script, valueOf } from "./spoken.ts";

type Row<T> = {
  /** What comes out until the page sets a value of the same kind. */
  otherwise: T;
};

type Result<T> = {
  /** The value that the page set last. */
  value: T;
};

export default class PageIn<T = number> {
  static [internal] = { access: "network" };
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.4 4.2 1.6 9l3.8 4.8M8 9h8.2m-3.2-3.2L16.2 9 13 12.2"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Page In",
    description: "Take a value that the script of a web page sets",
    tags: ["web", "website", "html", "browser", "javascript", "js", "script", "attribute", "parameter", "variable", "receive", "from page", "input"],
  };
  otherwise: unknown = 0;
  name = "value";

  execute({ otherwise }: Row<T>): Result<T> {
    const value = this.name.trim() ? read<T>(valueOf(this.name)) : undefined;
    return { value: value == null ? otherwise : received("value", value) };
  }

  display(_: Partial<Row<T>>, result?: Result<T>) {
    const type = typeOf<Kind>("otherwise");
    return plate(script(result?.value, this.name, "in", type), field("name"), field("otherwise"));
  }
}
