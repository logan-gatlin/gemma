# Shots and demos

A shot records a named state of a node so you can check its face and expected faults after an edit.

```json
{
  "root": {
    "nine": { "settings": { "value": 9 } },
    "zero": { "settings": { "value": 0 } },
    "negative": {
      "settings": { "value": -1 },
      "error": "0 or more"
    }
  }
}
```

Save [Root](faults.md) as `nodes/root.js` and the JSON as `nodes/shots.json`. Run `gemma shot root`. Gemma draws the named states and reports problems. Check that Nine shows 3, Zero shows 0 and Negative fails with the expected words. In a [package](packages.md#node-names-in-package-files), put `shots.json` beside `package.json`.

## Drive an input

```json
{
  "breath": {
    "peak": {
      "after": 2.5,
      "inputs": { "pace": "speed.value" },
      "nodes": {
        "speed": {
          "kind": "@gemma/basics#number",
          "settings": { "value": 12 }
        }
      }
    }
  }
}
```

For [Breath](index.md), `gemma shot breath` should show Level at 1 in Peak. A state uses [node fields](workspace.md#node-entries). Put a local value in `settings` and a cable in `inputs`.

| Extra field | Purpose |
| --- | --- |
| `after` | Wait this many seconds of project time before taking the picture. |
| `nodes` | Supply helper nodes for one state. Put `nodes` beside the states to share helpers across them. |
| `error` | Require the node to stop with a message containing this text. |
| `item` | Choose the [list item](lists.md#memory-and-the-face) shown on the face. |

## Library demos

A demo is a short film of a node for the library. Use a small [workspace](workspace.md) with two extra fields, `main` and `film`. For a [package node](packages.md#node-names-in-package-files) called `warmer`, put it in `demos/warmer.json` and run `gemma demos warmer`. A [variant](variants.md) keeps `demo.json` in its own folder.

### main

Choose a 1020 × 680 texture for the demo. A node id such as `"halves"` takes its first picture. To choose one of several pictures, name the output as you would in a [cable](workspace.md#cables), for example `"halves.image"`.

In a [variant setup](variants.md#set-up-the-variant), use the id of the node or group that receives the setup.

### film

Choose the start time, length and opening moment in seconds.

With `{ "from": 2, "seconds": 6, "opens": 3 }` the clip begins two seconds into the project, lasts six seconds and opens at second three of the clip.
