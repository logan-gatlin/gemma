---
after: execute, live
---

# Files and devices

After this page you can write nodes that read a file and follow it, write one, turn the knobs of a device, and show a picture on a monitor or to other programs.

## Read a file

```bench nodes/line-count file="assets/ferry.txt"
```

```js nodes/line-count#execute
```

A node is ordinary JavaScript, and Bun runs it. So it can import the modules that come with Bun and Node, such as `node:fs/promises`.

This `execute` is `async`, because reading takes time. It runs [in the background](background.md), and the nodes go on meanwhile.

A path begins in the folder of the project. `assets/ferry.txt` is the file `ferry.txt` in the folder `assets` next to `workspace.json`. A path that begins with `/` is a place on the whole computer.

### watchFile(path)

Runs the node again whenever this file changes, and gives back the full path.

Without it the node keeps its first result. Gemma can't see that the code reads a file.

It works for a folder too. Then the node runs again when a file in the folder comes or goes.

It is there only in an `async execute`.

### read(address)

What is there now, or `null` until it is known. The node runs again when it changes.

`read("assets/ferry.txt")` gives the bytes of a file, and `.toString()` is their text. `read("assets/")` gives the names in a folder.

It throws when nothing is there: "There is no such file: lost.txt".

### write(address, value)

Puts a text or bytes into a file. A file that is there is written over. It returns whether the value was passed on.

With `?append` behind the address, every call adds its value after the ones before: `write("log.txt?append", line + "\n")`.

### download(address)

Loads a file, and gives the path where it stays. It asks before it loads a large file. `download` is `async`.

### Values that stay

| Call | What it does |
| --- | --- |
| `keep(name, value)` | keeps a value on this computer for any later run or project, and `keep(name)` gives it back or `null` |

It is for what took long to load or to work out. The name counts everywhere, so put into it what the value depends on. The oldest goes when there is no room.

### downloads

Names the large files that a node downloads once and keeps.

```js
downloads: () => [{ file: "/var/cache/maps/europe.bin", size: 12_000_000 }],
```

It is a function that gives a list with every file and its size in bytes, whether the file is there yet or not. Gemma reads it when a project [becomes a program](command-line.md#make-a-program-of-a-project). The files that are there go along.

## Write a file

```node nodes/notebook
```

```js nodes/notebook#execute
```

A node with `saves: true` gets a `saver`. It writes files beside everything else, so that no tick has to wait for the disk.

`saver` is used in three steps: `start` with a path, then what goes into the file, then `finish`. The ending of the path says what kind of file it is.

| Ending | What goes in | How long |
| --- | --- | --- |
| `.mp4` | `picture` and `sound` | until `finish` |
| `.wav` | `sound` | until `finish` |
| `.exr` | `picture`, with all its light | one picture |
| anything else | `text`, or `picture` for a PNG or a JPG | at once |

A file that is there already is never written over. When there is a `note.txt`, the next one is called `note 2.txt`.

### saver

Writes files, and says how far it is.

- `saver.start(path)` begins a file. With the name of a setting after the path, the setting gets the path of the finished file.
- `saver.picture(image)` puts a picture in. For a film it is called in every run, with the picture of that moment.
- `saver.sound(sound)` puts a sound in, in every run too.
- `saver.text(words)` adds a text to the file. A second text can be given, which is written at the very end of the file.
- `saver.finish()` closes the file.
- `saver.turned(name, value)` gives `value` when it is another one than in the last run, and else `null`. So a key that is held down writes only once.
- `saver.complain(words)` puts a sentence on the node, and `saver.complain(null)` takes it away.

And these say how it stands.

- `saver.playing` is `true` while the project plays.
- `saver.seconds` is how long the film or the sound is by now, or `null` when none is being made.
- `saver.busy` is `true` as long as a file is not finished.
- `saver.name` is the name of the last file.
- `saver.saved` is the full path of the last finished file.
- `saver.refused` is `true` after `complain`.

The node Save is made with it.

## Turn a device

```node nodes/turn-knob device="Synth" value=0.4
```

```js nodes/turn-knob#execute
```

A node with `drives: true` gets the function `drive`. This one turns a knob of a synthesizer.

### drive(control, value)

Sets a control of a device to a value.

It is called in every run, with the value that the control has now. Gemma sends it only when it is another one, and only while the project plays. The name of the control begins like the names for [`watch`](live.md#watch-control-callback), but has "to" instead of "on".

| Control | Value |
| --- | --- |
| `Knob 21 to Synthesizer` | from 0 to 1 |
| `Pitch bend to Synthesizer` | from -1 to 1 |
| `Key pressure to Synthesizer` | from 0 to 1 |
| `Notes to Synthesizer` | a list of the keys that are down, `[[60, 0.8], [64, 0.8]]`: which key, and how hard |
| `Line at 9600 to /dev/ttyUSB0` | a text, sent as one line |

For another MIDI channel than the first, the channel comes after the control: `Knob 21 (channel 2) to Synthesizer`.

## Show a picture on a monitor

```graph
stripes: nodes/stripes
wall: nodes/wall
stripes.image -> wall.image
```

```js nodes/wall
```

This node shows the picture at its input `image` on a whole monitor, or on a projector. It has a key for every monitor of the computer.

### window

Names the setting that holds the monitor: `window: { monitor: "monitor" }`.

With it the node gets a window of its own, and `display` gets `windows`. `windows.monitors` is the list of all monitors. `windows.open` is the `id` of the one on which the window is, or `null`.

| Field of a monitor | What it is |
| --- | --- |
| `id` | the name of the plug, such as `"HDMI-A-1"` |
| `name` | the model, or the `id` when two are alike |
| `place` | where it stands beside the others: x, y, width and height |
| `width`, `height` | its pixels |
| `gone` | `true` when it was unplugged while the window was on it |

[`ui.window("monitor", id)`](hands.md#ui-window-name-monitor) opens the window, or closes it when it is open. Escape closes it too, and so do two right clicks in one place. The picture has to come in at an input called `image`.

The window shows the whole picture, as large as it can be, and black around it. A function `fit` can do something else. It gets the picture and the size of the monitor, and gives back the picture that is shown. This one fills the monitor and stretches the picture:

```js
window: {
  monitor: "monitor",
  fit: (image, size) => pass(stretched, { image, size }).image,
},
```

`stretched` is a [shader](shaders.md#pass-code-inputs) with `return look(image, at);`.

## Be a camera for other programs

```graph
stripes: nodes/stripes
air: nodes/on-air name="Stripes"
stripes.image -> air.image
```

```js nodes/on-air
```

While this node is on, other programs find a camera called "Stripes" in their list, for example in a video call. It shows the picture at the input `image`.

### camera

Names the inputs with the name and the switch: `camera: { name: "name", on: "on" }`.

The camera is as large as the picture. When the name is empty, the title of the node is taken.

`camera` can have a `fit` too. It works as in `window`.

The lamp of [`instruments.sendLamp`](instruments.md#instruments-sendlamp-control) lights up while somebody watches.
