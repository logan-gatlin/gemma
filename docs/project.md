---
after: make-a-node, saved
---

# The project

After this page you can read the file of a project line by line, change it in a text editor, and write one with a script.

```project projects/first
```

Gemma is young. Its versions are called 0.0.1, 0.0.2 and so on, and each of them may change the files that are described here. There is no way back or forward between them: Gemma opens a file that fits and says what does not fit in any other.

## The folder

```files
Evening/
  workspace.json  the nodes, the cables and the places
  nodes/  one file for every node of your own
    breath.js
  modules/  code that several nodes share
    colors.js
  assets/  pictures, sounds and other files
    ferry.txt
  package.json  other packages that the nodes need
```

Only `workspace.json` is necessary. Gemma makes the other folders when they are needed. New projects lie in `Documents/Gemma/Projects`, but a project can lie anywhere.

The name of the folder is the name of the project.

- `nodes` holds one script per node. The [name of the file](make-a-node.md#where-the-file-lies) is what the project calls the node. The script can be JavaScript or TypeScript. A file that begins with a dot is left out.
- `modules` holds code for more than one node. A node in `nodes` takes it with `import { warm } from "../modules/colors.js"`. When such a file changes, all nodes that import it are loaded again.
- `assets` is where Gemma puts files that come along when nodes are copied from another project.
- `package.json` is described on the page about [packages](packages.md).

## The smallest file

```json
{ "nodes": {} }
```

This is an empty project. Everything else in the file may be missing.

A word that Gemma does not know is an error. So a slip of the pen is noticed at once and not passed over.

## Nodes

```json
"pace": { "kind": "@gemma/basics#number", "at": [0, 80], "settings": { "value": 12 } }
```

`nodes` holds every node under its `id`, the name of this one node. The last one lies on top.

| Field | What it is |
|---|---|
| `kind` | which node it is |
| `name` | what stands at the top of the node instead of its title |
| `at` | the place `[x, y]` of its upper left corner. x grows to the right and y grows down, both in pixels at normal size. |
| `inputs` | its cables. An input with `null` was added with the plus and has no cable yet. |
| `settings` | the settings that are not at their first value, and the values that were set on open inputs |
| `closed` | the ports that somebody closed with the right mouse button, with a `>` before an output |
| `brought` | see [variants](order.md#brought) |

Gemma makes an `id` out of the `kind` and a number, such as `breath-3`. Any other text without a point or a slash will do. It stays in the file, and nobody sees it on the canvas.

A `name` is only there when it differs from the title. In Gemma you change it with F2, or in the menu of the node: "Settings", then "Rename".

The `kind` has one of two forms:

- `breath` is the file `nodes/breath.js` of this project.
- `@gemma/basics#number` is the node `number` out of the package `@gemma/basics`.

## Cables

```json
"inputs": { "pace": "pace.value" }
```

A cable stands at the input where it ends, with the node and the output where it begins. An input takes one cable, an output as many as you like.

When a port vanishes, because the code of a node was changed, the cable stays in the file, and it holds again when the port comes back.

## Ticks

`ticks` is how many [ticks](time.md#ticks) a second has. Without it there are 120. It can be any whole number from 1 to 1000000. In Gemma you change it under "Playback", "Rate".

## Places

```json
{
  "zoom": 0.45,
  "center": [1350, 250]
}
```

This is the `view` of the project from the beginning of this page, the part of the canvas that you looked at last: `zoom` from 0.25 to 4, and the place in the middle of the window as `center`.

A node without a place gets one: Gemma puts such nodes in rows of three. So a script can write only the nodes and the cables.

## Things that belong to the order

Groups and `panel` are described on the page about the [order on the canvas](order.md).

## A file outside its project

A project file can lie elsewhere than its nodes. Then it has the field `project` next to `nodes`. It holds the path of the folder with the nodes, seen from the file.

## Files that a node uses

A setting that holds the path of a file is written from the folder of the project, such as `assets/ferry.txt`. A file outside of the project keeps its whole path. So a project can be moved or sent as long as everything lies in its folder. For somebody who has no Gemma, you can [make a program of it](command-line.md#make-a-program-of-a-project).

## Write it while Gemma is open

You can change `workspace.json` in a text editor while the project is open in Gemma. The canvas follows as soon as you save, and Ctrl+Z in Gemma takes the change back.

Gemma itself writes the file within a second after every change. So let an editor or a script read the file again before it writes.

When the file can't be read, the canvas stays as it is, and Gemma stops saving until the file is right again. It says where to look:

> It does not fit this version of Gemma: unknown field \`nose\` in line 3.

A node whose file is gone does not harm the project. It still stands on the canvas with all its cables. Its title is "Missing · breath", and a sentence says what helps: "Put nodes/breath.js back to resume this node." Until then the project cannot be exported.
