# Workspace

A Gemma project takes its name from its folder.
The only required file is `workspace.json`, which stores the graph, saved values, and layout.

```plan files
Evening/
  workspace.json             | Nodes, cables, and layout
  nodes/
    minutes.ts               | [Local node definition](node_intro.md)
    shots.json               | [States to check](shots_and_demos.md)
  modules/colors.ts          | Code shared by nodes
  assets/ferry.jpg           | [A file to read](io.md#files)
  package.json               | [Project dependencies](packages.md)
  tsconfig.json              | [Editor types](#editor-configuration)
  libraries/warm-colors/     | A local package
```

Gemma saves changes within a second and watches for edits made outside the app.
A script that writes an older copy can overwrite intervening edits.

An unreadable `workspace.json` stops automatic saving.
Gemma reports the offending line.
Unknown fields and duplicate keys in an object are errors.
Gemma opens files that match its version.

Gemma finds local nodes in the project’s `nodes/` folder.
The file `nodes/minutes.ts` corresponds to `"kind": "minutes"`.
Nodes of the same kind share code.
Each instance has its own [fields](execute.md#memory) and connections.
Opening the project runs the constructors and starts the simulation at time zero.
Starting at a later time requires running the intervening ticks.
Editing the code or moving a node to another computer creates a fresh instance with the saved arguments and field values.

## Connections in workspace.json

Each node has an id and a definition.
In this workspace, `amount` is a Number from a package and `timer` is an instance of the local [Minutes definition](properties.md).
The `minutes` input gets 12 from the `value` output of `amount`.

```plan json
{
  "nodes": {
    "amount": {                              | Node id
      "kind": "@gemma/basics#number",        | Package node
      "values": { "value": 12 },
      "at": [0, 80]
    },
    "timer": {
      "kind": "minutes",                     | Local definition
      "inputs": { "minutes": "amount.value" }, | Cable source
      "at": [420, 0]
    }
  }
}
```

## Node entries

Each key in `nodes` is a node id.
Ids are unique across the whole file, including nested groups.
An id cannot contain `.` or `/` or begin with `~`.
Gemma reserves `in` for [group inputs](groups.md#group-ports).

The last node in the file appears on top.

### kind

Identifies a script by its name under `nodes/` without the extension, or by `package#node` for a [package](packages.md).
A [group](groups.md) has its own `nodes` object in place of `kind`.

### at

The upper left corner of the node as `[x, y]` in pixels, increasing right and down.
Gemma chooses a position when `at` is absent.

## Title and saved values

In `workspace.json`, `name` overrides the class’s [`meta.name`](properties.md#meta-name) for that instance.
For example, `"name": "Tea timer"` on `timer` leaves the library title and the titles of other Minutes nodes unchanged.

`args` stores only the [constructor arguments](properties.md#constructor-arguments) set in the editor or by a [variant](variants.md).
For example, `"args": { "device": "camera:Desk" }` selects the Desk camera.
Each saved value must be valid JSON and match the type of the constructor parameter.
The editor shows **Default** for each omitted argument.
If the instance has a field of the same name and type, the control starts at that field’s value.
Resetting an argument removes its saved value and recreates the node so the constructor’s default takes effect.

`values` stores edits to fields, including [local input values](io.md#inputs).
After construction, `"values": { "factor": 6 }` on [Scale](execute.md) sets `this.factor` to 6.
A connected cable takes precedence in `given` and leaves that field intact.

The project saves edits made through the editor, including [edits returned by mouse handlers](press_and_drag.md#edits).
If the running node assigns `this.factor = 10`, reopening the project still restores 6.

A helper added by a variant has a [`brought`](variants.md#brought) field identifying the node that received the variant.

## Cables

The destination node’s `inputs` object maps input names to `"sourceId.outputName"`.
Port names come from the definition, even when the visible labels differ.

| Entry | Meaning |
| --- | --- |
| `"minutes": "amount.value"` | The `value` output of `amount` supplies the `minutes` input. |
| `"value": "~echo.value"` | A [delayed cable](time.md#loops) reads the previous tick. |
| `"term2": null` | An unconnected member of a [growing input group](io.md#input-groups). |

Changing a [mode](io.md#hiding-ports) can hide a port while keeping its saved value and cable.

## Project fields

These fields sit alongside `nodes` at the top level.

| Field | Value |
| --- | --- |
| `ticks` | Number of [ticks](time.md) per second, by default 120. This sets the fixed step for a film. |
| `view` | The visible canvas, for example `{ "zoom": 0.45, "center": [1350, 250] }`. |
| `project` | Path to the project folder containing the nodes when the workspace file lives elsewhere. |

## Imports

Nodes run in Bun and can import project files such as `../modules/colors.ts`, [packages](packages.md), and Gemma’s libraries.

| Module | Contents |
| --- | --- |
| `@gemma/core` | Node definitions, [types](types.md), [files](io.md#files), [channels](io.md#channels), and [`gp`](boxes.md) |
| `@gemma/graphics` | [Paths and drawings](drawings.md) and [shader passes](textures.md#pass) |
| `@gemma/scene` | [Objects, lights, and cameras](scenes.md) |
| `@gemma/ui` | [Controls and layout](display_and_fields.md) |

## Editor configuration

Gemma checks a node’s types before running it.
A [type error](exceptions.md#type-errors) leaves the last working version in place.

In a JavaScript file, use JSDoc to give the argument of `execute` its type.
For example, `@param {{ value: number | null }[]} given` describes one numeric input.

When Gemma opens a project with its own code, it creates a hidden `.gemma/` folder that points to the installed type definitions.
TypeScript editors use these definitions for completion and error reporting.
A `.gitignore` inside the folder excludes its contents from Git.

For TypeScript, Gemma writes this `tsconfig.json` beside `workspace.json`.

```json
{ "extends": "./.gemma/tsconfig.json" }
```

For JavaScript, `jsconfig.json` extends `./.gemma/jsconfig.json`.
If the project or a parent folder already has its own `tsconfig.json` or `jsconfig.json`, Gemma leaves it in place.
An `extends` entry in that file can reference the corresponding configuration in `.gemma/` by relative path.
