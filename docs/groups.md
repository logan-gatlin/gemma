# Groups and panel

Put nodes inside a group to organize the graph, or collect controls from several nodes on one panel.

```json
{
  "nodes": {
    "speed": {
      "kind": "@gemma/basics#number",
      "settings": { "value": 12 }
    },
    "pulse": {
      "name": "Pulse",
      "inputs": { "Rate": "speed.value" },
      "outputs": { "Level": "wave.level" },
      "ends": [[0, 0], [900, 0]],
      "nodes": {
        "wave": {
          "kind": "breath",
          "inputs": { "pace": "in.Rate" }
        }
      }
    },
    "echo": {
      "kind": "breath",
      "inputs": { "pace": "pulse.Level" }
    }
  }
}
```

## Cross the group boundary

Use this [workspace](workspace.md) with [Breath](index.md). A group has its own `nodes` instead of a `kind`. Ordinary groups leave the calculation unchanged. Check the [node ids](workspace.md#node-entries) when you copy a group.

1. On the outside, `pulse.inputs` connects Rate to `speed.value`.
2. Inside, `in` supplies the group’s inputs as outputs. Wave reads `in.Rate`.
3. In `pulse.outputs`, expose `wave.level` under the name Level.
4. An outside node can now read `pulse.Level`. In this example the Pace field on Echo should follow Wave’s Level.

Use `ends` for the positions of the two ends inside the group. To share the group across projects, [include it in a package](packages.md#ready-made-groups).

## Run independently

Ordinary groups advance together. Make a group independent to keep the rest of the graph running while that group [waits](async.md#while-the-node-waits).

Suppose an [async node](async.md) takes 50 milliseconds to find the hands in a camera picture. Put it in an independent group. While it works on the next picture, a node outside can keep drawing with the last hand positions.

The mark changes which groups wait. It leaves every node on its usual thread. A plain `execute` runs on the main thread and holds up the whole graph while it calculates. Use `async execute` to run the calculation in a worker.

### independent

Right-click Pulse and choose “Run independently”. A small clock appears on the group’s card. To switch back, right-click Pulse and choose “Run with parent”.

In `workspace.json`, put `"independent": true` beside `"name": "Pulse"`. Remove `independent` to run Pulse with its parent again.

The group has no separate rate setting. During [live playback](time.md#live-playback), its clock follows the time that passes between its own ticks.

- Until the first result is ready, the group’s outputs give `null`.
- A node outside gets the newest complete result. All the outputs come from the same tick, so the left and right hand positions always belong to the same picture.
- A short pulse can come and go between two ticks of the receiving node. To catch every press, [count the presses](execute.md) inside the group and send the total.
- For [sound](sound.md#between-independent-groups), Gemma keeps the frames in order and can split one block across several ticks.

[Step](time.md#live-playback) follows the same rule as Play. Each group reads the latest complete values from the others at the start of its tick.

Try stepping from the start with Pulse marked. On the first step, Wave has no value from Speed yet. On the second, Wave gets 12 and gives its first number. Echo gets that number on the third step. When you [save a film](time.md#exact-runs), Gemma ignores the mark. Speed, Wave and Echo run in cable order from the first picture.

## Control panel

A zone is a group of controls with a title. This workspace puts the Pace field from Breath under “Lamp” and labels it “Calm”.

```json
{
  "nodes": { "breath": { "kind": "breath" } },
  "panel": [
    {
      "name": "Lamp",
      "title": [2, 0, 2, 1],
      "controls": { "breath.pace": [2, 1, 2, 3] },
      "labels": { "breath.pace": "Calm" }
    }
  ]
}
```

Start each control key with the node id and a period. Use the same keys in `labels` for names chosen by the user.

| Key | Part of the face |
| --- | --- |
| `breath.pace` | The field that shows or sets `pace`. |
| `breath.>level` | The output `level` when an input has the same name. |
| `breath.scope` | A [box](boxes.md#id) marked with `.id("scope")`. |
| `breath.1` | The second drawing. Count only parts that show or set no named value, from top to bottom starting at 0. |

Both `title` and the entries in `controls` use `[left, top, width, height]` in half columns horizontally and rows vertically. Here the control begins one row below the title and occupies one column and three rows. A control can be 1, 2 or 4 half columns wide. The panel can span 16 half columns, or 8 full columns.
