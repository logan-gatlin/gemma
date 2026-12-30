# Shots and demos

A shot records a named state of a node for rendering and fault checks.
A demo is a short film that represents a node or variant in the library.

```json
{
  "root": {
    "nine": { "values": { "value": 9 } },
    "zero": { "values": { "value": 0 } },
    "negative": {
      "values": { "value": -1 },
      "error": "0 or more"
    }
  }
}
```

Local states live in `nodes/shots.json`.
In a [package](packages.md#node-names-in-package-files), `shots.json` sits beside `package.json`.
The outer keys identify nodes and the inner keys name states.

For [Root](exceptions.md), `gemma shot root` draws four states and reports problems.
Gemma adds a `default` state if you leave it out.
The values 9 and 0 produce 3 and 0.
The Negative state requires a fault containing “0 or more”.
A missing expected fault counts as a problem.

## Shot fields

A state accepts the fields of a [workspace node](workspace.md#node-entries).
The `values` object sets the class fields and `inputs` specifies cables.
Additional fields control what Gemma captures and checks.

| Field | Meaning |
| --- | --- |
| `after` | Project time in seconds at capture, from 0 to 3600. The default is 0. |
| `nodes` | Helper nodes for this state. A `nodes` entry alongside the states shares helpers across them. |
| `error` | Text that the expected fault must contain. |
| `item` | The [list item](execute.md#lists-on-the-face) displayed on the face. |

```json
{
  "root": {
    "timed": {
      "after": 4,
      "inputs": { "value": "clock.elapsed" },
      "nodes": {
        "clock": { "kind": "@gemma/motion#clock" }
      }
    }
  }
}
```

In the Timed state, Clock supplies elapsed project time to Root.
At four seconds the input is 4 and the result is 2.

## Library demos

A demo file is a small [workspace](workspace.md) with two extra fields, `main` and `film`.
For a package node with the key `warmer`, `gemma demos warmer` reads `demos/warmer.json`.
A [variant](variants.md) stores `demo.json` in its own folder.

### main

Identifies the 1020 × 680 texture for the demo.
A node id such as `"halves"` selects its first picture.
A qualified name such as `"halves.image"` selects a specific output.

In a [variant setup](variants.md#variant-setup), `main` identifies the node or group that receives the setup.

### film

Describes the start time, duration, and opening moment in seconds.

With `{ "from": 2, "seconds": 6, "opens": 3 }`, the clip starts two seconds into the project, lasts six seconds, and opens at second three of the clip.
