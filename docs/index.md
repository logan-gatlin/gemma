# Write a node for Gemma

A node is a JavaScript or TypeScript file that takes values in, does some work and sends values out along cables.

Create a [project folder](workspace.md) and a `nodes` folder inside it, or use an existing project. Save this node as `nodes/breath.js`. It gives a number that rises and falls twelve times a minute.

```plan js drawn {"at":2.5}
import { input, number, setting } from "@gemma/core";

export default {
  name: "Breath",                     | [The node file](fields.md)
  settings: { high: setting(number(), 1) }, | [A saved value](ports.md#setting)
  inputs: {                           | [A port for a cable](ports.md)
    pace: input(
      number({ min: 0, max: 60 }), 12, "Breaths per minute."
    ),
  },
  outputs: { level: number() },        | [What the cable carries](types.md)
  execute({ pace, high }) {           | [When the node runs](execute.md)
    if (pace === null || high === null) return null;
    const ms = performance.now();     | [Project time](time.md)
    const turn = ms * pace / 60000;
    return { level: high * Math.sin(Math.PI * turn) ** 2 };
  },
};
```

For a new project, save this as `workspace.json` beside the `nodes` folder. In an existing project, add just the `breath` entry to `nodes`.

```json
{
  "nodes": {
    "breath": { "kind": "breath" }
  }
}
```

Open the project and let it play. The card you see is the node’s [face](display.md). Level rises from 0 to 1 in 2.5 seconds and returns to 0 in another 2.5. Set High to 2 to double the peak. Set Pace to 0 to hold Level at 0.

The connected nodes form a graph. Gemma works through it in steps called [ticks](time.md). Breath reads the clock, so it runs every tick. [Connect a second node](workspace.md#connect-two-nodes) to set Pace with a cable.

## Node

- [Node file](fields.md) Start a file, add a title and icon, or use TypeScript.
- [Ports and settings](ports.md) Choose what takes a cable, set defaults and check edits.
- [Types](types.md) Describe a value and choose its controls and units.
- [Changing ports](dynamic.md) Add an input per cable, hide ports or follow a cable’s type.
- [Execute](execute.md) Read inputs, remember values and decide what changes.
- [Lists](lists.md) Run once per item or take a whole list, including gaps.
- [Time](time.md) Run on each tick, stop when a value settles or save a film.
- [Async work](async.md) Wait for a reply, cancel a request on an edit or give a result on each tick.
- [Find a fault](faults.md) Trace an empty, stale or wrong result and check the fix.

## Values

- [Files and channels](files.md) Choose an address, read data, record a file or pass values between nodes.
- [Devices](devices.md) Follow the mouse and keyboard, read a camera, show a texture or send a message.
- [Textures](textures.md) Make and read pixels, convert colors and defer work.
- [Shaders](shaders.md) Write WGSL for pixels, surfaces and particles or call it from a node.
- [Drawings](drawings.md) Build paths, paint layers and lay out text.
- [Scenes](scenes.md) Give Render a mesh, points, lights and a camera.
- [Sound](sound.md) Make a continuous tone, play it or record it in a film.

## Face

- [Display and fields](display.md) Arrange ready-made controls from @gemma/ui.
- [Canvas](canvas.md) Draw a meter, show values and choose colors and materials.
- [Press and drag](actions.md) Change a value with the mouse or make a retry button.
- [Boxes](boxes.md) Lay out text, images and drawings with gp.
- [Plate and ports](plate.md) Place cable ends or build the whole card yourself.

## Project

- [Workspace](workspace.md) Put files in a project and connect nodes in workspace.json.
- [Groups and panel](groups.md) Nest nodes, run a group independently or arrange controls from several faces.
- [Shots and demos](shots.md) Check named states, expect a fault or make a library film.
- [Variants](variants.md) Save a setup with its files and connected nodes.
- [Packages](packages.md) Install a package or share nodes across projects.
- [Web pages](web.md) Choose what to export, play sound and exchange values with a page.
