# Node file

Give each kind of node a file in `nodes/` and export its definition with `export default`.

```js drawn
import { input, node, number } from "@gemma/core";

export default node({
  name: "Minutes",
  description: "Convert minutes to seconds.",
  tags: ["time", "duration", "convert"],
  icon: '<svg viewBox="0 0 18 18" stroke="currentColor" fill="none">'
    + '<circle cx="9" cy="9" r="7"/><path d="M9 4V9L12 11"/></svg>',
  accent: "#ffb45f",
  inputs: { minutes: input(number(), 2) },
  outputs: { seconds: number({ unit: "s" }) },
  execute({ minutes }) {
    return minutes === null ? null : { seconds: minutes * 60 };
  },
});
```

Save this as `nodes/minutes.ts`. If you need a project, start with the [two files for Breath](index.md). Add `"timer": { "kind": "minutes" }` inside `nodes` in [workspace.json](workspace.md).

With 2 as the input, Seconds sends 120. The [unit](types.md#number) `"s"` makes the face show this as `2:00`. Change the input to 0. The output should show zero, a useful check that the node handles [empty inputs](execute.md#empty-inputs) separately.

### node(definition)

Wrap the object in `node(…)` to let TypeScript infer the types of the values in your node.

In JavaScript you can export the object directly with `export default { … }`. Both forms use the same fields. All fields are optional. In function signatures throughout these pages, `?` after a parameter means you can leave it out.

## Title and search

### name

The title on the card, by default the file name.

To follow a setting, use a function such as `name: ({ city }) => city ?? "Station"` with a text setting named `city`.

### description

One sentence in the library describing what the node does.

### tags

A list of search words, best matches first.

## Icon and accent

Set `icon` to an 18 × 18 SVG supplied as text. Use `currentColor` for a stroke that takes the accent color.

### accent

The color of the icon, such as `"#ffb45f"`.

## Values and work

| Field | When to use it |
| --- | --- |
| [`settings`](ports.md#settings) | The user can change a value that stays with the node. |
| [`inputs`](ports.md#inputs) | A cable can supply a value. |
| [`outputs`](ports.md#outputs) | Other nodes can use a result. |
| [`execute`](execute.md) | Calculate outputs, report a problem or remember a value. |
| [`display`](display.md) | Choose what the user sees and can change on the card. |

## Imports

Import the Node API from `@gemma/core` unless a page names another library. Use `@gemma/graphics` for [paths and drawings](drawings.md) and [shader passes](shaders.md#pass), `@gemma/scene` for [objects, lights and cameras](scenes.md), and `@gemma/ui` for [face parts](display.md).

You can use Bun, import a file of the project such as `../modules/colors.js` from a node, or import a [package](packages.md).
