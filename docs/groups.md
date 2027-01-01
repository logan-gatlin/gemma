# Groups

A group contains its own graph and exposes selected inputs and outputs to its parent.
By default the nodes inside and outside a group run in the same tick, in cable order.

```json
{
  "nodes": {
    "source": {
      "kind": "@gemma/basics#number",
      "values": { "value": 75 }
    },
    "percent": {
      "name": "Percent",
      "inputs": { "Amount": "source.value" },
      "outputs": { "Share": "normalize.progress" },
      "ends": [[0, 0], [900, 0]],
      "nodes": {
        "normalize": {
          "kind": "@gemma/math#normalize",
          "inputs": { "value": "in.Amount" }
        }
      }
    },
    "limit": {
      "kind": "@gemma/math#clamp",
      "inputs": { "value": "percent.Share" }
    }
  }
}
```

## Group ports

A group has a `nodes` object in place of `kind`.
Its internal [node ids](workspace.md#node-entries) share the workspace’s naming rules and must be unique across the file.
The `ends` field gives the positions of the input and output ends inside the group.

| Connection | Meaning |
| --- | --- |
| `"Amount": "source.value"` | The group receives 75 from Number on its Amount input. |
| `"value": "in.Amount"` | Inside the group, the special id `in` exposes Amount to Normalize. |
| `"Share": "normalize.progress"` | The group exposes the Progress output of Normalize as Share. |
| `"value": "percent.Share"` | Outside the group, Clamp receives Share. |

With Normalize’s default limits of 0 and 100, an Amount of 75 produces a Share of 0.75.
A [package](packages.md#ready-made-groups) can make a saved group available in other projects.

## Independent groups

An independent group can [wait for an async call](time.md#while-the-node-waits) while the rest of the graph advances.
For example, a drawing can use the last complete hand positions while a tracking node processes another camera frame.

Independence changes which groups wait.
Synchronous `execute` still runs on the main thread and can block the whole graph.
An `async execute` runs in a worker.

### independent

The group’s `"independent": true` field corresponds to “Run independently” in the card’s context menu.
A small clock marks the card.
To restore the default, right-click Percent and choose “Runs here”, then “Run with parent”.

An independent group has no separate rate setting.
Its [live clock](time.md#live-playback) tracks the time between its own ticks.
At the start of a tick each group reads the latest complete values from the others.

- Outputs are `undefined` until the first result is ready.
- All outputs from the group belong to the same completed tick.
  Two hand positions, for example, refer to the same frame.
- A brief pulse can fall between receiving ticks.
  A [running count](execute.md) preserves the number of presses.
- [Sound](sound.md#between-independent-groups) crosses in order.
  A receiving tick can take part of a block or combine several blocks.

[Step](time.md#step) uses the same exchange rule.
With Percent independent and the project at the start, Normalize has no value from Number on the first step.
On the second it receives 75 and produces 0.75.
Clamp receives 0.75 on the third step.

During [film export](time.md#exact-runs), every group runs in cable order from the first tick.
