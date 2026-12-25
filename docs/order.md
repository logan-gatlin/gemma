---
after: project
---

# Order on the canvas

After this page you can read how a project keeps its groups, its channels and its control panel, write them with a script, and make variants of a node as files.

Most pieces on this page come from one small project. The node Breath sends a number on a channel. A group with the name Lantern hears it and draws a ring that breathes.

```graph projects/lantern
```

## Groups

A group is a canvas inside a node. You select some nodes and press Ctrl+G, and they vanish into one node with the name "Group". Enter opens it and Esc leaves it.

The card of a group shows a small map of its nodes. Below it, every input has a row with the control of the node inside that it feeds. What you set there is set in that node. An input with a cable shows what arrives.

```json
{
  "id": "lantern",
  "name": "Lantern",
  "members": ["hear", "size", "circle", "light"],
  "inputs": ["Color"],
  "outputs": ["Drawing"]
}
```

`graph.groups` is a list of such objects.

| Field | What it is |
|---|---|
| `id` | the name of this group in the file. Nodes, groups and channels share one set of names. |
| `name` | the title that one reads on it |
| `members` | the nodes and the groups that lie in it |
| `inputs`, `outputs` | the names of its ports, from the top to the bottom |

The nodes themselves stand in `graph.nodes` with all the others. A node lies in one group at most. A group can lie in a group.

A group brings order and nothing else. Its nodes run as if they lay outside.

### Cables at the edge of a group

Inside a group there are two ends, one at each edge. One has the inputs of the group, the other its outputs. In the file they are called like the group, with `/in` and `/out` after it.

So a cable into a group is two cables. The first runs to the group, and the second begins inside, at `lantern/in`:

```json
{
  "from": { "node": "color", "port": "color" },
  "to": { "node": "lantern", "port": "Color" }
}
```

```json
{
  "from": { "node": "lantern/in", "port": "Color" },
  "to": { "node": "light", "port": "stroke" }
}
```

It is the same on the way out:

```json
{
  "from": { "node": "light", "port": "drawing" },
  "to": { "node": "lantern/out", "port": "Drawing" }
}
```

```json
{
  "from": { "node": "lantern", "port": "Drawing" },
  "to": { "node": "picture", "port": "drawing0" }
}
```

A cable can't run through the edge. Both of its ends lie on the same canvas.

The file does not say which [kind](types.md) a port of a group has. Gemma finds it out from what is connected inside.

### Places in a group

`layout.positions` has the places of all nodes, no matter how deep they lie. The group and its two ends have places as well.

`layout.placed` remembers where the group stood when it was made. When you ungroup it, its nodes go back to their old places, moved by as much as the group was moved.

## Channels

A channel carries a value without a cable, to any place of the project. The node Transmitter sends on it, and any number of Receivers hear it.

```json
{
  "id": "calm",
  "name": "Breath",
  "description": "Rises and falls between 0 and 1",
  "icon": "breath",
  "category": "Movement",
  "sender": "send"
}
```

`graph.channels` is a list of such objects. Only `id` and `name` have to be there.

| Field | What it is |
|---|---|
| `description` | a sentence for the list of channels |
| `icon` | a node, written as in `kind`. The channel gets the sign of this node. |
| `category` | the heading under which it stands in the list |
| `sender` | the `id` of the transmitter that is on the air |

The setting `transmits` or `receives` of a node holds the `id` of its channel:

```json
{ "id": "send", "kind": "@gemma/signals#transmitter", "config": { "transmits": "calm" } }
```

```json
{ "id": "hear", "kind": "@gemma/signals#receiver", "config": { "receives": "calm" } }
```

A channel has one sender. When a second transmitter chooses the same channel, it takes over, and the first one is off the air.

### A node of your own on a channel

Every node can listen to a channel or send on one.

```js nodes/lamp
```

### channel

Says that a node sends on a channel, `"transmits"`, or listens to one, `"receives"`.

- A node with `channel: "transmits"` sends what arrives at its input `value`.
- A node with `channel: "receives"` gets what is sent at its input `value`. This input has no port on the node.

The node gets a setting of the same name, which holds the `id` of the channel. It is `null` as long as no channel is chosen. Gemma adds it by itself and refuses a file that writes it into `config`.

[`ui.sign`](hands.md#ui-sign-name-top) is the yellow sign on which one chooses the channel. The setting also decides about the ports of Lamp: as long as no channel is chosen, it has no input at all.

## Variants

A variant is a node with other settings under a name of its own. It can bring other nodes along that are connected to it.

You make one from the menu of a node: "Settings", then "Save as variant". When the node has a [name of its own](project.md#nodes), Gemma suggests it for the variant. From then on every node of this kind has the variant in the same place, and it stands in the library.

A node that gets a variant also gets its name.

The library is a folder too. It lies in `Documents/Gemma/Library` and belongs to all projects.

```files
Library/
  Variants/
    Breath/  the name of the node
      Asleep/  the name of the variant
        setup.json  what it consists of
        picture.png  how it looks
        files/  files that its nodes use
  Groups/
    Lantern/  a saved group, with the same files in it
  Nodes/  nodes of your own that all projects can use
    breath.js
```

### setup.json

```json
{
  "main": "breath",
  "node": "Breath",
  "about": "Four slow breaths a minute, with a knob to change them",
  "tags": ["calm", "sleep"],
  "workspace": {
    "graph": {
      "nodes": [
        { "id": "breath", "kind": "breath", "config": { "way": "Steady" } },
        { "id": "pace", "kind": "@gemma/basics#number", "config": { "value": 4 } }
      ],
      "connections": [
        { "from": { "node": "pace", "port": "value" }, "to": { "node": "breath", "port": "pace" } }
      ]
    },
    "layout": {
      "positions": { "breath": [0, 0], "pace": [-420, 80] }
    }
  }
}
```

| Field | What it is |
|---|---|
| `workspace` | a small project, written like [any other](project.md) |
| `main` | the `id` of the node that gets the variant. In a saved group it is the `id` of the group. |
| `node` | the title of this node. A saved group does not have it. |
| `about` | a sentence for the library |
| `tags` | words by which the library finds it |

When you put this variant on a Breath, its settings change, and a Number appears beside it with a cable to `pace`. Cables to other ports stay.

### brought

A project remembers which nodes came along with a variant. So they can leave again when the node gets another one.

`brought` is a list next to `graph` and `layout`. Every entry has `main`, the node with the variant, and `companions`, the nodes and groups that came along. `displaced` holds the cables that had to make room for them.

Only nodes that nobody has touched are taken away.

## The control panel

On the control panel, controls of many nodes lie side by side. The round key in the upper right corner of the window turns to it and back.

Click a control on a node with the right mouse button, and click "Panel" in the middle of the menu. A control is one part of a face. That can be a knob or a row of keys, and also a screen. It stays on its node as well.

### What a control is called

Gemma finds a name for every control.

- A part with a name on its node keeps it. That is the word at its port or in its field.
- A node that only gives something out often has no such word. Then its control is called after the port at the end of its cable. The cable of the node Color leads into the group Lantern and ends at the port Stroke of a Paint. So the wheel is called "Stroke" on the panel. Gemma follows a cable through groups and channels, and through nodes that only change the value on its way.
- A single letter says little, such as the B of the node Math. When no other part of the node is called by a letter, the control is called after the end of the cable too.
- Any other control has the title of its node.
- You can also put a control on the panel from the card of a group. Then it is called after the input of the group.

When two controls get the same name, the title of the node comes before it, as in "Breath Pace".

Click a name twice to write another one. Delete all of it, and the name that Gemma found is back.

### How it is saved

Which controls there are, and where they stand, is in `layout.panel`. The project from the beginning of this page has the wheel of the Color on the left, and three parts of the Breath on the right.

```panel projects/lantern
```

You can change the numbers here, and the control moves. `cell` is the place of a control, and what the four numbers in it mean stands below.

`zones` are groups of controls. Controls of the same node come into the same group by themselves.

| Field | What it is |
|---|---|
| `name` | the title of the group. It is only there when somebody gave one. |
| `titles` | the places where this title stands. A group that lies in two columns has it twice. |
| `controls` | the controls of the group |

And every control has these.

| Field | What it is |
|---|---|
| `node` | the `id` of the node |
| `key` | which part of its face it is, see below |
| `name` | the name that somebody wrote, or that of the input of the group it was put from. Without it Gemma finds one. |
| `cell` | its place: how far from the left, how far from the top, how wide and how high |

A place is counted in half columns and in rows. So `[2, 1, 2, 5]` begins at the second column and below the first row, is one column wide and five rows high. A control is half a column wide, one or two: 1, 2 or 4. The name takes a little of its height.

`key` is the input or the setting that the part changes. A part that changes several, like the wheel, is called after one of them. When it changes nothing, it is the output that it shows, with a `>` before it. A part without any of them is called `screen`. The second one with the same name has `#2` at its end.

The panel has no size of its own. It is as large as what lies on it, and at most 8 columns wide. Two controls must not lie on each other. Gemma does not open such a project, and says "Controls on the panel must fit its size and lie apart".
