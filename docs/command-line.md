---
after: project, shots
---

# The command line

After this page you can show a project without the editor, make a program of it, save films and pictures with a script, and see where the time of a slow project goes.

Gemma is one program. Without a word after its name it opens the editor. With a word it does one job and ends.

| Command | What it does |
| --- | --- |
| `gemma` | opens the editor |
| `gemma play` | shows a project without the editor |
| `gemma pack` | makes a program of a project, which runs without Gemma |
| `gemma export` | saves a picture or a film |
| `gemma page` | makes the files with which a project runs in a web page |
| `gemma shot` | draws [nodes as pictures](shots.md) |
| `gemma demos` | makes the [small films](shots.md#small-films-for-the-library) of a package |
| `gemma profile` | measures what a running Gemma spends its time on |
| `gemma version` | says which version it is |
| `gemma install` | puts Gemma into the menu |
| `gemma remove` | takes Gemma off the computer |

An installed Gemma is in `~/.local/bin`. If your shell does not know the word `gemma`, write `~/.local/bin/gemma`.

## Show a project

```terminal
$ gemma play ~/Documents/Gemma/Projects/Evening
```

This runs a project, named by its folder or by its `workspace.json`. There is no canvas.

When the project has a [control panel](order.md#the-control-panel), the panel gets a window of its own. The Screens of the project open as well, and a key in the window of the panel closes and opens them. When the panel is closed, the command ends.

Without a panel, only the Screens and the Virtual Webcams of the project are there. The command ends with the last window.

A project that has none of them has nothing to show. Then the command says "There is no panel, no Screen and no Virtual Webcam in this project."

## Make a program of a project

```terminal
$ gemma pack Lantern lantern
About 118.3 MB
lantern 115.4 MB
$ ./lantern
```

`gemma pack` writes one file that can be started. It has the project in it, the nodes that the project uses, and Gemma itself. So it also runs on a Linux computer that has no Gemma. It shows the same as `gemma play`.

In the editor, "Program" does the same. Click the empty canvas with the right mouse button, then "Project" and "Export". It is there for a project with a control panel, a Screen or a Virtual Webcam. Any other project has nothing to show, and `gemma pack` says so, like `gemma play`.

Two things come after `gemma pack`: the project and the new file. A file that is there already stays as it is. `--force` writes over it.

The files in the folder of the project go along, and so do pictures, films and sounds from elsewhere that its nodes use. The command names each of them with its size. When one can't be found, it says which node needs it, and packs the rest.

Some nodes download something large once, such as Track Hands. What is on this computer already goes along. The program loads the rest at its first start.

The program unpacks itself into `~/.cache/gemma/shows`, where it takes about two and a half times its size. When nobody has started it for 30 days, the next such program that starts deletes this copy. The file itself stays, and it unpacks itself again when you start it.

## Save a picture

```project projects/first
```

When this project lies in the folder `First`, a picture of its ring is saved like this:

```terminal
$ gemma export First picture image ring.png
Saved ring.png.
```

Four things come after `gemma export`: the project, the `id` of a node, one of its outputs, and the file. The `id` is the one in [`workspace.json`](project.md#nodes). It is not the name that the node shows.

The ending of the file decides what is saved. `.png` is a picture and `.mp4` is a film.

A file that is there already stays as it is:

```terminal
$ gemma export First picture image ring.png
gemma export: ring.png exists already. Use --force.
```

## Save a film

```terminal
$ gemma export First picture image ring.mp4 --frames 300 --size 500x500
Saved ring.mp4.
```

A film has 60 pictures a second. So 300 pictures are five seconds.

| Option | What it does |
| --- | --- |
| `--frames` | how many pictures are saved. Without it there is one. |
| `--start` | how many pictures are left out at the beginning |
| `--fps` | how many pictures a second has, from 1 to 1000. Without it there are 60. |
| `--size` | the width and the height in pixels, such as `500x500`. Without it the picture keeps its own size. |
| `--set` | another value for a setting, only for this film |
| `--force` | writes over a file that is there already |

[Exported films](films.md) says what is in the file.

## Make a web page

```terminal
$ gemma page First site
    0.3 MB  engine-1f0c93a2be.js
      6 KB  gemma.js
    0.2 MB  nodes-77b20c4d19.js
     21 KB  First.json
     14 KB  First.svg

<script type="module" src="gemma.js"></script>
<gemma-scene src="First.json"></gemma-scene>
```

The last word is the folder for the files. Before it stands one project or several, which then share one engine. `First#picture.image` names the node and the output whose picture is shown. The last two lines go into your page. [Scenes in web pages](web-pages.md) says what the files are.

`--at` takes a number of seconds, and says which moment the still picture shows. `--set` and `--force` do the same as for a film.

## Pictures in a row

```terminal
$ gemma export First picture image "ring-%04d.png" --frames 3 --set pace.value=60
Saved ring-%04d.png.
$ ls
ring-0000.png  ring-0001.png  ring-0002.png
```

With `%04d` in its name, a `.png` becomes one file for every picture. The number takes that place.

`--set` names a node and a setting, and gives the value as it would stand in `workspace.json`. So a text needs its own quotation marks: `--set 'breath.way="Steady"'`.

## Find what is slow

`gemma profile` looks at a Gemma that is open. Do the slow thing in the editor while it measures.

```terminal
$ gemma profile --seconds 2
Gemma 41207 in /home/ada/Documents/Gemma/Projects/Lantern, 2.0 s
Simulation running: 240 ticks, 1.00× of 1× at 120 Hz
Window: 19.0 frames/s, 4.3 ms each, 95% within 10.6 ms, longest 13.9 ms
```

The second line says whether the project keeps up. `1.00× of 1×` means that one second in the project takes one second, as it should. The third line says how often the window was drawn and how long that took.

Then come the twenty nodes that need the most time. For each one it says how much of one processor core it needs, and in which of its functions. In brackets stands the longest single run in milliseconds. At 120 ticks a second there are 8 milliseconds for all nodes together.

A last list has the stages of Gemma itself.

| Option | What it does |
| --- | --- |
| `--seconds` | how long to measure, from 0.1 to 60. Without it that is 5. |
| `--json` | prints everything that was measured as JSON |
| `--list` | names every Gemma that is open, and measures nothing |
| `--pid` | which of them to measure |

When several are open, the one is measured in whose project folder you are. If there is none, Gemma lists them all, and you choose one with `--pid`.

## Install and remove

```terminal
$ gemma version
Gemma Barium 0.0.1
$ gemma install
Gemma Barium 0.0.1 is installed. It is in the menu.

To remove it, right-click it in the menu, or run ~/.local/bin/gemma remove
```

`gemma install` copies the program to `~/.local/share/gemma` and makes an entry in the menu. An unpacked Gemma does the same by itself when you open it for the first time. If your computer lacks something, such as the driver of the graphics card, it says what to install.

`gemma remove` takes away the program, its entry in the menu and everything that it has kept for itself. Your projects stay. In a terminal it does this without asking first.

[Versions](versions.md) says how Gemma finds a new one by itself.

## For scripts

The number with which a command ends says how it went. 0 means that everything worked.

| Command | Another number |
| --- | --- |
| `gemma play` | 2 when the project can't be opened, 1 when it ended with an error |
| `gemma pack` | 1 when no file was made, 2 when the project or the file is missing in the command |
| `gemma export` | 1 when nothing was saved |
| `gemma shot` | 1 when something is wrong with a node, 2 when nothing was drawn |
| `gemma demos` | 1 when a film could not be made, 2 when it could not begin, as with the name of an unknown node |
| `gemma profile` | 2 when nothing was measured |
| `gemma install`, `gemma remove` | 1 when it did not happen |
