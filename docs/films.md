---
after: command-line, time
---

# Exported films

After this page you know what is in a film or a picture that Gemma saves, and you can write nodes that say how long their film is.

## Save one in the editor

A right click on a node that gives a picture opens its menu. "Export" has these entries:

- "Save picture" saves the picture that the node gives right now.
- "Save film" asks for a name and a length, and makes a film of the project.
- "Web page" makes [a scene that runs live in a web page](web-pages.md).

The node Paint gives a [drawing](paths.md), which is not a picture yet. For such a node Gemma puts a Cel beside it, and saves the picture that the Cel makes.

You can go on working while the film is made. The node shows how far it is. The same menu then has "Stop saving". A finished film or picture leaves a tick at the top of the node. Click it to see the file in its folder.

[`gemma export`](command-line.md#save-a-film) makes the same films without the editor.

## What the film shows

A film has 60 pictures a second. Each one shows the project at its own moment:

| Picture | Second | Tick |
| --- | --- | --- |
| 0 | 0 | 0 |
| 1 | 0.017 | 2 |
| 2 | 0.033 | 4 |
| 60 | 1 | 120 |

A film always begins at second 0. It doesn't matter how long the project has been running in the editor. All nodes begin with an empty [memory](memory.md), and only the settings are those of the moment.

For a film, Gemma runs the nodes that the picture needs. It also runs all nodes that [play a sound](sound.md#speaker), with the nodes that they need. The rest of the project stands still.

It waits for every one of these nodes. So the film doesn't stutter when the project is heavy. It only takes longer to make.

## What stops a film

When a node goes wrong, there is no film. The sentence says which node it was, and at which second, such as "Root: A number below 0 has no root (at 1.25 s)".

Something that comes live can't be filmed, because it can't be asked twice. Gemma then says "Live input cannot be saved. Connect a fixed value instead". The node Tape keeps what came, and a film can use that. Control and Pointer don't stop a film. They keep the value that came last. A node of your own can do the same with [`inFilm`](live.md#infilm).

A picture has to keep its size through the whole film. Otherwise Gemma says "The picture changes its size at 0.22 s."

Moments without a picture do not stop the film. They are black. But one moment has to have a picture. Otherwise nothing is saved, and Gemma says "The node gives no picture in this time."

A single picture needs one at its own moment. `gemma export` says "There is no picture at 1.25 s." when there is none, and "Save picture" says "The node shows no picture now."

## The film file

| What | How it is stored |
| --- | --- |
| Container | MP4. It can start to play before it has arrived completely. |
| Picture | H.264, 8 bits for each color, with half the resolution for the tints (`yuv420p`) |
| Colors | BT.709, as for HD television |
| Sound | AAC, 48,000 samples a second, stereo, up to 320 kilobits a second |

The film is as wide and as high as the picture. H.264 needs even numbers. So a picture of 501 by 301 pixels loses its last column and its last row. With `--size` you choose another size, up to 16,384 pixels a side.

A film can't be transparent. What is clear in the picture is black in the film.

When no node plays a sound, or when all of it is silence, the film has no sound at all.

The program FFmpeg writes the file. It comes with Gemma.

## The picture file

A picture is a PNG with 8 bits for red, green, blue and opacity. What is clear stays clear.

With `--size` the picture is made smooth when it gets larger or smaller. Its width and height can be odd.

## How long is it

```node nodes/rise length=4
```

```js nodes/rise
```

This node is done after four seconds. A longer film of it would stand still at the end.

### lasts

Names the port that says how long a film of this node is, in seconds.

The port can be an input or an output. When you choose "Save film", Gemma asks every node that the picture needs. The longest answer stands in the field for the length, and you can change it.

When no node says anything, the length of the last film of this project stands there, and otherwise 10 seconds.

The nodes Video, Sound, Tape and Progress have such a port.

### instead

Names inputs that a film doesn't need as long as a setting has a text.

```js
instead: { file: ["value", "record"] },
```

This stands in the node Tape. With a take in `file` it plays the take, and what is connected to `value` waits for the next recording. So a film leaves these cables out, and everything that stands only behind them. The same goes for a web page.

## Record while it plays

The node Save makes files from inside the project. It records what comes along its cables, from the press on its key to the next one. So it can also keep what comes live.

| Ending | What is in the file |
| --- | --- |
| `.mp4` | a film as above. When the computer is too slow, a picture stands a little longer. |
| `.wav` | the sound with 24 bits, stereo |
| `.png` | one picture with 8 bits for each color |
| `.jpg` | one picture with 8 bits for each color in a small file. What is clear gets black. |
| `.exr` | one picture with 16 bits for each color. It keeps light that is brighter than white. |
| `.csv` or `.json` | rows and values |

A node of your own can write the same files with a [`saver`](files.md#saver).
