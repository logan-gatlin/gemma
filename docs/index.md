# The docs of Gemma

After these pages you can write nodes for Gemma, draw their faces, and read and write every file that Gemma saves.

Gemma is a program in which you connect nodes with cables. A node is a small JavaScript file that takes values in and gives values out. The pages here say how such a file is made, what Gemma does with it, and how everything around it is stored.

You need to know some JavaScript. You need to know nothing about Gemma.

This flower is a project of seven nodes, and it runs. The node Number says how many petals there are: turn its knob.

```graph projects/petals
```

## Begin

- [Make a node](make-a-node.md) From an empty file to a node with a port, a setting, a screen and a knob.

## How Gemma thinks

- [Time](time.md) What a tick is, when a node runs, and why the clock of a node is not the clock on the wall.
- [Ports and cables](ports.md) What fits into what, and what Gemma says when it does not fit.
- [Kinds of values](types.md) Every kind of value a port can carry, and how to write it down.
- [Nothing](nothing.md) What it means when a port is empty, and what a node does then.
- [Lists](lists.md) How a node for one value works through a whole list.
- [Faults](faults.md) What happens when a node goes wrong, and what one sees then.
- [Light and units](light.md) How colors, angles, times and sizes are counted.
- [What is saved](saved.md) What a project keeps when you close it, and what it forgets.

## Write a node

- [The parts of a node](definition.md) Every field that a node file can have.
- [Execute](execute.md) What the function gets, what it gives back, and how often it runs.
- [Memory](memory.md) How a node knows what was before, and how it runs on every tick.
- [Ports in any number](many-ports.md) Ports that come and go with a setting, a cable or a click.
- [Settings](settings.md) Values that belong to the node, and how they are checked.
- [Slow work](background.md) How a node calculates for a long time without holding up the others.
- [Live connections](live.md) How a node stays connected to a device or a server, and answers when news come.
- [Sound](sound.md) How a node makes, changes and measures sound.
- [Pictures](pictures.md) How a node makes a picture, reads it and changes it.
- [Paths and drawings](paths.md) How a node makes lines and shapes, paints them and passes them on.
- [Shaders](shaders.md) How a node draws with the graphics card.
- [Shapes in space](scene.md) How meshes, lights, cameras and materials are described.
- [Files and devices](files.md) How a node reads, writes and watches a file, and opens a window or a camera.

## Draw the face

- [The face of a node](faces.md) How `display` works, and what a node looks like without it.
- [Parts](parts.md) The ready parts: numbers, texts, choices, buttons, rows and columns.
- [Drawing](drawing.md) Boxes, lines, pictures and text, placed as you like.
- [Instruments](instruments.md) Knobs, faders, screens, meters and color wheels.
- [Hands](hands.md) How a node answers when somebody clicks, pulls, turns or types.

## Files and formats

- [The project](project.md) The folder of a project and every line of its `workspace.json`.
- [Order on the canvas](order.md) How groups, variants, channels and the control panel are stored.
- [Packages](packages.md) How nodes travel from one project to another.
- [Saved nodes](shots.md) How to keep states of a node and draw them as pictures and small films.
- [The command line](command-line.md) Every command of `gemma`.
- [Exported films](films.md) What an exported file contains, frame by frame.
- [Scenes in web pages](web-pages.md) How a project runs live in a web page, and how both talk with each other.
- [Versions](versions.md) Where Gemma lies on the disk, and the letter in which it finds a new version.

## Look something up

- [Every name](reference.md) Everything that `@gemma/core` gives you, with one sentence each.
- [Write in these docs](writing.md) The blocks that these pages are made of.
