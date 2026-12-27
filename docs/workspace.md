# Workspace

A project takes its name from its folder and needs only one file, `workspace.json`.

```plan files
Evening/
  workspace.json             | Nodes, cables and layout
  nodes/
    breath.js                | [A local node](index.md)
    shots.json               | [States to check](shots.md)
  modules/colors.js          | Code shared by nodes
  assets/ferry.jpg           | [A file to read](files.md)
  package.json               | [Project dependencies](packages.md)
  libraries/warm-colors/     | A local package
```

Gemma saves changes within a second. It also follows files edited outside the app. If you change the project with a script, read the current file before writing to keep edits made in the meantime.

If Gemma cannot read `workspace.json`, it stops saving and reports the line to fix. Unknown fields and duplicate keys in the same object are errors. Gemma only opens files that match its version.

## Connect two nodes

With [`nodes/breath.js`](index.md) in place, put this in `workspace.json`. A cable from Number now sets the pace of Breath.

```plan json
{
  "nodes": {
    "speed": {                              | The id of this Number
      "kind": "@gemma/basics#number",       | A node from a package
      "settings": { "value": 12 },
      "at": [0, 80]
    },
    "breath": {
      "kind": "breath",                     | The local script
      "inputs": { "pace": "speed.value" },  | From output to input
      "at": [420, 0]
    }
  }
}
```

Change Number to 6. Breath should now take ten seconds for a cycle. If you want to set Pace directly instead, remove the cable entry and put `"settings": { "pace": 6 }` on Breath.

## Node entries

Each key in `nodes` is a node id. Give every node a different id across the whole file, including nodes inside groups. An id cannot contain `.` or `/` or start with `~`. Gemma reserves `in` for [group inputs](groups.md#cross-the-group-boundary).

The last node in the file lies on top.

### kind

Choose the script by its name inside `nodes/` without the extension, or by `package#node` for a [package](packages.md). A [group](groups.md) has `nodes` in place of `kind`. To let other nodes keep running while the group waits, set [`independent`](groups.md#independent) on the group.

### at

Place the upper left corner at `[x, y]` in pixels, right and down. Omit it to let Gemma find a place.

### closed

List the ports the user has closed. Put `>` before each output name. For example, `"closed": ["pace", ">level"]` closes the input Pace and the output Level.

## Title and saved values

Use `name` for a title specific to this copy. Put changes to [settings](ports.md#settings) and values typed at inputs together in `settings`. Leave untouched values out so they follow the script. For nodes that came with a variant, see [`brought`](variants.md#brought).

## Cables

In each destination’s `inputs`, use the input name as the key and `"sourceId.outputName"` as the value. Use the names in code, even when the visible labels differ.

| Entry | Meaning |
| --- | --- |
| `"pace": "speed.value"` | Connect the output Value of Speed to Pace. |
| `"value": "~echo.value"` | Close a [loop](ports.md#loops) with a cable that reads the previous tick. |
| `"term2": null` | Keep an open member of a [growing input group](dynamic.md#one-more-input). |

If a code edit removes an input or output, preserve its entries in `inputs`, `settings` and `closed` when editing the file by hand. See [what happens to its cables](dynamic.md#follow-a-setting).

## Beside nodes

| Field | Value |
| --- | --- |
| `ticks` | Number of [ticks](time.md) per second, by default 120. This sets the fixed step for a film. |
| `view` | The visible canvas, for example `{ "zoom": 0.45, "center": [1350, 250] }`. |
| `panel` | [Zones of controls](groups.md#control-panel) from different faces. |
| `project` | Path to the project folder containing the nodes when the workspace file lives elsewhere. |
