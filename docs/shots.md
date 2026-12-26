---
after: packages, execute
---

# Saved nodes

After this page you can have Gemma draw your nodes without opening it, keep the states that you want to look at again, and give your nodes small films for the library.

## Draw a node

```terminal
$ cd ~/Documents/Gemma/Projects/Evening
$ gemma shot breath
shots/breath.png  780x688
```

`gemma shot` draws a node with the real editor and saves the picture. It takes the project in whose folder you call it. The variable `GEMMA_PROJECT` can name another folder.

You can write the name of the file, the full name such as `warm-colors#warmer`, or the title. The nodes that come with Gemma can be drawn too, as with `gemma shot blur`. When one of your own nodes has the same name, it is yours that is drawn.

This works on Linux only. It needs Xvfb and the software driver for Vulkan. If one of them is missing, the sentence that you get names the package to install.

A setting or a value can be given at once:

```terminal
$ gemma shot breath --set way=Steady --input pace=20 --at 1.5
shots/breath.custom.png  868x688
```

`--set` changes a setting, `--input` puts a value on a cable, and `--at` says at which second the picture is taken. Without `--at` it is the very first moment.

## Keep the states

```json
{
  "full": { "after": 2.5 },
  "steady": { "settings": { "way": "Steady" }, "after": 1.5 },
  "driven": {
    "inputs": { "pace": "pace.value" },
    "after": 1.5,
    "nodes": { "pace": { "kind": "@gemma/basics#number", "settings": { "value": 20 } } }
  }
}
```

States that you want to see again have names. For the nodes of a project they stand in `nodes/shots.json`, for those of a package in `shots.json` beside its `package.json`. The file has one object like this for every node.

Now `gemma shot breath` draws four pictures: `breath.png`, which nobody has to write down, `breath.full.png`, `breath.steady.png` and `breath.driven.png`. All of them together are in `sheet.png`.

A state is written like a [node in the file of a project](project.md#nodes), and can also have these.

| Field | What it does |
|---|---|
| `after` | the second at which the picture is taken, from 0 to 3600 |
| `nodes` | the nodes that it needs |
| `error` | a part of the sentence with which the node has to stop. If it does not stop with it, that is a fault. |
| `item` | which item of a [list](lists.md) the node shows, counted from 0 |

Nodes that several states need can stand once as `nodes` beside the states.

## Find faults with it

Under each picture stands what went wrong while it was made:

```terminal
$ gemma shot root --set value=-4
shots/root.custom.png  780x338
  Root: A number below 0 has no root
1 of 1 have problems: root.custom
```

Then the command ends with the number 1, otherwise with 0. So a script can use it as a test.

`gemma shot` without a name draws every state of every node of your own: those of the project, and those of the packages in its folder `libraries`. It keeps `sheet.png` and the pictures that something is wrong with.

## Choose what is drawn

| Option | What it does |
|---|---|
| `--state` | draws only the state with this name. It can be given several times, and `default` is the one that nobody has to write down. |
| `--list` | prints the nodes of your own with their states, and draws nothing |
| `--out` | the folder for the pictures. Without it that is `shots`. |
| `--zoom` | how large a node is drawn, from 0.25 to 4. Without it that is 2. |
| `--jobs` | how many pictures are drawn at the same time |

`--set`, `--input` and `--at` stand [at the top](#draw-a-node). `--set` and `--input` make a state of their own, so they don't go together with `--state`.

## Small films for the library

The library shows a picture for every node. When the pointer rests on it, it begins to move. For a node of a package both come from the folder `demos` beside `package.json`:

- `demos/warmer.webp` is the picture of the node `warmer`,
- `demos/warmer.webm` is the film. It may be missing.

Without them the library shows the node itself.

You can make the two files with any program. Or you let Gemma make them out of nodes. This is `demos/warmer.json`:

```json
{
  "main": "cel",
  "film": { "seconds": 2 },
  "nodes": {
    "cel": {
      "kind": "@gemma/graphics#cel",
      "inputs": { "drawing0": "ring.drawing" },
      "settings": { "size": [1020, 680] }
    },
    "ring": {
      "kind": "@gemma/graphics#paint",
      "inputs": { "path": "circle.path", "stroke": "color.color" },
      "settings": { "thickness": 120 }
    },
    "circle": {
      "kind": "@gemma/graphics#shape",
      "settings": { "shape": "Ellipse", "width": 400, "height": 400 }
    },
    "color": { "kind": "warmer", "inputs": { "color": "color-2.color", "share": "swing.value" } },
    "color-2": {
      "kind": "@gemma/graphics#color",
      "settings": { "hue": 127.5, "saturation": 0.8, "brightness": 0.5 }
    },
    "swing": { "kind": "@gemma/motion#oscillator", "settings": { "rate": 0.5 } }
  }
}
```

```terminal
$ gemma demos warmer
libraries/warm-colors/demos/warmer.json  60 frames  54 KB  1.8 s
```

The film shows a ring whose color goes to the fire and back.

`gemma demos` without a name makes the films of all nodes of the project that have such a file. `--jobs` says how many are made at the same time.

| Field | What it is |
|---|---|
| `main` | the node that gives the picture. It has to be 1020 wide and 680 high. The first picture of the film is also `demos/warmer.webp`. |
| `film` | `seconds` is how long the film lasts. Without it there is only a picture. `from` is the second at which the film begins, and `opens` the second of the film with which it opens. What comes before is moved to the end, so a film that goes round stays whole. |

The other fields are those of every [project](project.md). In a package, `warmer` alone is a node of the same package.

The nodes run as in every other project, with 30 pictures a second. The program FFmpeg has to be installed.

A [variant](order.md#variants) of a package has the same files in its own folder. There they are called `demo.json`, `demo.webp` and `demo.webm`.
