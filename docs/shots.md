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
  "full": { "at": 2.5 },
  "steady": { "at": 1.5, "config": { "way": "Steady" } },
  "driven": { "at": 1.5, "inputs": { "pace": 20 } }
}
```

States that you want to see again have names. For the nodes of a project they stand in `nodes/shots.json`, for those of a package in `shots.json` beside its `package.json`. The file has one object like this for every node.

Now `gemma shot breath` draws four pictures: `breath.png`, which nobody has to write down, `breath.full.png`, `breath.steady.png` and `breath.driven.png`. All of them together are in `sheet.png`.

| Field | What it does |
|---|---|
| `config` | settings |
| `inputs` | values on the inputs |
| `at` | the second at which the picture is taken, from 0 to 3600 |
| `error` | a part of the sentence with which the node has to stop. If it does not stop with it, that is a fault. |
| `item` | which item of a [list](lists.md) the node shows, counted from 0 |
| `busy` | `true` takes the picture while a [slow node](background.md) is still working |
| `lit` | `true` lights the lamps of the node, as when it has just sent something |
| `open` | the name of the [panel](hands.md#open-a-panel) that stands open |
| `monitors` | screens that a node can find, for nodes with a [window](files.md) |
| `module` | another script to draw instead of the node |

## Values on the inputs

An input takes `true` and `false`, a number, a text, or a list of three numbers. The three numbers are a color.

Everything else comes from a node:

```json
{
  "numbers": {
    "node": "@gemma/basics#list",
    "inputs": { "in0": 2, "in1": 4, "in2": 9 }
  }
}
```

Such an object can have `node`, `port`, `config` and `inputs`. `port` is the output that is used, and without it that is `value`. `inputs` can hold further nodes, as deep as you like.

What is needed more than once gets a name in `parts`. With an `@` before it, the name stands in place of a node:

```json
{
  "parts": {
    "grass": { "node": "@gemma/graphics#color", "port": "color", "config": { "hue": 120 } }
  },
  "warmer": {
    "grass": { "inputs": { "color": { "node": "@grass" } } },
    "whole-way": { "inputs": { "color": { "node": "@grass" }, "share": 1 } }
  },
  "colder": {
    "grass": { "inputs": { "color": { "node": "@grass" } } }
  }
}
```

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
  "show": {
    "node": "@gemma/graphics#cel",
    "port": "image",
    "config": { "size": [1020, 680] },
    "inputs": { "drawing0": { "node": "@ring" } }
  },
  "parts": {
    "ring": {
      "node": "@gemma/graphics#paint",
      "port": "drawing",
      "config": { "thickness": 120 },
      "inputs": { "path": { "node": "@circle" }, "stroke": { "node": "@color" } }
    },
    "circle": {
      "node": "@gemma/graphics#shape",
      "port": "path",
      "config": { "shape": "Ellipse", "width": 400, "height": 400 }
    },
    "color": {
      "node": "warm-colors#warmer",
      "port": "color",
      "inputs": { "color": [0.1, 0.5, 0.15], "share": { "node": "@swing" } }
    },
    "swing": {
      "node": "@gemma/motion#oscillator",
      "config": { "rate": 0.5 }
    }
  },
  "seconds": 2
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
| `show` | the picture. It has to be 1020 wide and 680 high. The first picture of the film is also `demos/warmer.webp`. |
| `parts` | nodes with a name, as in `shots.json` |
| `seconds` | how long the film lasts. Without it there is only a picture. |
| `from` | the second at which the film begins |
| `opens` | the second of the film with which it opens. What comes before is moved to the end, so a film that goes round stays whole. |

The nodes run as in every other project, with 30 pictures a second. The program FFmpeg has to be installed.

A [variant](order.md#variants) of a package has the same files in its own folder. There they are called `demo.json`, `demo.webp` and `demo.webm`.
