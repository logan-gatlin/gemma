# Properties

Each node has its own instance of the exported class.
An ordinary field can hold [memory](execute.md#memory), give a [control](display_and_fields.md#field) a value, or supply the local value of an [input with the same name](io.md#inputs).
A field on its own has no port.
Use [`field("shape")`](io.md#hiding-ports) in `display` to show a control for a setting called `shape`.

### meta

The name and appearance of a node.
Gemma reads `static meta` from the exported class before it creates an instance.
The same metadata applies to every instance of that class.

| Field | Meaning |
| --- | --- |
| `name` | The title that appears on the node's face. |
| `description` | A sentence describing the node in the library. |
| `tags` | Used in search, ordered by relevance. |
| `icon` | SVG markup. The `currentColor` is `accent`. |
| `accent` | The icon color in `#RRGGBB` format. |

| Member | Role |
| --- | --- |
| [`constructor`](#constructor-arguments) | Values needed when the node is created. |
| [`execute`](execute.md#execute)`(given: readonly Row[]): Result[]` | What a node does. |
| [`display`](display_and_fields.md#display)`(given: Row): Box` | How a node looks in the editor. |

Gemma reads the [ports](io.md#ports) from the types of `execute` before creating the node.
[Async methods](time.md#async-work) return a promise or an async generator.

## Example

This node converts minutes to seconds.

```ts drawn [{},{"inputs":{"minutes":2}}]
import type { Seconds } from "@gemma/core";

type Row = { minutes: number | null };
type Result = { seconds: Seconds | null };

export default class Minutes {
  static meta = {
    name: "Minutes",
    description: "Convert minutes to seconds.",
    tags: ["time", "duration", "convert"],
    icon: '<svg viewBox="0 0 18 18" stroke="currentColor" fill="none">'
      + '<circle cx="9" cy="9" r="7"/><path d="M9 4V9L12 11"/></svg>',
    accent: "#ffb45f",
  };

  execute(given: readonly Row[]): Result[] {
    return given.map(({ minutes }) => ({
      seconds: minutes === null ? null : minutes * 60,
    }));
  }
}
```

`Minutes.meta.name` supplies the default title for every Minutes node.
A subclass inherits the metadata unless it declares its own `static meta`.
If the class omits `meta.name`, Gemma uses the file name.
A [workspace title](workspace.md#title-and-saved-values) applies to a single instance.

The `minutes` input gets its value from a cable, so it needs no field on the class.
With no cable, `execute` receives `[{ minutes: null }]`.
A cable carrying `[2]` supplies `[{ minutes: 2 }]` and the Seconds output carries `[120]`.
The [unit](types.md#seconds) `Seconds` makes 120 appear as `2:00` on the card.

## Constructor arguments

Most nodes need no constructor arguments.
Use a parameter when the node needs a value during construction.
For example, this Camera starts fresh each time you switch devices.

```ts
import { read, type Address, type Picture } from "@gemma/core";

type Result = { image: Picture | null };

export default class Camera {
  constructor(public device: Address<"camera:"> = "") {}

  execute(): Result[] {
    return [{ image: this.device ? read<Picture>(this.device) : null }];
  }
}
```

Gemma reads the parameter name and type from the constructor.
[`Address<"camera:">`](io.md#address) gives Device a camera picker.
With no [saved argument](workspace.md#title-and-saved-values), `new Camera()` uses the empty string.
Choosing the Desk camera gives `new Camera("camera:Desk")`.
The word `public` makes the parameter available as `this.device`.

Each parameter needs a default or a `?`.
Constructor arguments have no ports.
An argument and an input cannot share a name.
Gemma applies saved field values after the constructor returns.

Editing a field updates the existing instance.
Changing or resetting a constructor argument creates a fresh instance of that node immediately when paused, or after the current tick when playing.
The project clock and the other instances keep their state.
