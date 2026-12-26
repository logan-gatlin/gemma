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
"inputs": { "Color": "color.color" },
"outputs": { "Drawing": "light.drawing" }
```

In the file a group is a node with `nodes` in place of a `kind`. Its `name` is the title that one reads on it. Its nodes stand in it, and they have places from its upper left corner. A group can lie in a group.

A group brings order and nothing else. Its nodes run as if they lay outside.

### Cables at the edge of a group

Inside a group there are two ends, one at each edge. One has the inputs of the group, the other its outputs. `ends` holds their places.

`outputs` names the nodes inside that feed the outputs of the group. A cable that comes from an input of the group begins at `in`:

```json
"inputs": { "path": "circle.path", "stroke": "in.Color" }
```

A cable can't run through the edge. Both of its ends lie on the same canvas.

The file does not say which [kind](types.md) a port of a group has. Gemma finds it out from what is connected inside.

## Channels

A channel carries a value without a cable, to any place of the project. The node Transmitter sends on it, and any number of Receivers hear it.

```json
"settings": {
  "transmits": "Breath",
  "description": "Rises and falls between 0 and 1",
  "icon": "breath",
  "category": "Movement"
}
```

These are the settings of the Transmitter. `transmits` is the name of the channel, and a Receiver names it in `receives`. The others may be missing.

| Field | What it is |
|---|---|
| `description` | a sentence for the list of channels |
| `icon` | a node, written as in `kind`. The channel gets the sign of this node. |
| `category` | the heading under which it stands in the list |

A channel has one sender. When a second transmitter chooses the same channel, it takes over, and the first one is off the air.

### A node of your own on a channel

Every node can listen to a channel or send on one.

```js nodes/lamp
```

### channel

Says that a node sends on a channel, `"transmits"`, or listens to one, `"receives"`.

- A node with `channel: "transmits"` sends what arrives at its input `value`.
- A node with `channel: "receives"` gets what is sent at its input `value`. This input has no port on the node.

The node gets a setting of the same name, which holds the name of the channel. It is `null` as long as no channel is chosen. Gemma adds it by itself and refuses a file that writes it into `config`.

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
  "description": "Four slow breaths a minute, with a knob to change them",
  "tags": ["calm", "sleep"],
  "nodes": {
    "breath": {
      "kind": "breath",
      "at": [0, 0],
      "inputs": { "pace": "pace.value" },
      "settings": { "way": "Steady" }
    },
    "pace": { "kind": "@gemma/basics#number", "at": [-420, 80], "settings": { "value": 4 } }
  }
}
```

It is a small project, written like [any other](project.md), with three more words.

| Field | What it is |
|---|---|
| `main` | the `id` of the node that gets the variant. In a saved group it is the `id` of the group. |
| `description` | a sentence for the library |
| `tags` | words by which the library finds it |

When you put this variant on a Breath, its settings change, and a Number appears beside it with a cable to `pace`. Cables to other ports stay.

### brought

A project remembers which nodes came along with a variant. So they can leave again when the node gets another one.

Each node that came along has a field `brought` with the `id` of the node with the variant.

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

Which controls there are, and where they stand, is in `panel`. The project from the beginning of this page has the wheel of the Color on the left, and three parts of the Breath on the right.

```panel projects/lantern
```

You can change the numbers here, and the control moves. What the four numbers of a control mean stands below.

`panel` is a list of zones. Controls of the same node come into the same zone by themselves.

| Field | What it is |
|---|---|
| `name` | the title of the zone. It is only there when somebody gave one. |
| `title` | the place where this title stands |
| `controls` | the places of its controls: how far from the left, how far from the top, how wide and how high |
| `labels` | the names that somebody wrote, or those of the inputs of the group that they were put from. Without them Gemma finds one. |

A place is counted in half columns and in rows. So `[2, 1, 2, 5]` begins at the second column and below the first row, is one column wide and five rows high. A control is half a column wide, one or two: 1, 2 or 4. The name takes a little of its height.

A control is called after its node and the input or the setting that the part changes. A part that changes several, like the wheel, is called after one of them. When it changes nothing, it is the output that it shows, as in `breath.level`, with a `>` before it if an input has the same name: `breath.>level`. The other parts of a face are counted from the top, from 0: `breath.1` is the second one.

The panel has no size of its own. It is as large as what lies on it, and at most 8 columns wide. Two controls must not lie on each other. Gemma does not open such a project, and says "Controls on the panel must fit its size and lie apart".
