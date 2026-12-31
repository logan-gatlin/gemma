# Nodenomicon

This tutorial is for node authors.
If you aren't interested in programming nodes, welcome!
Gemma was designed for you. You aren't missing out.
If you want to learn more about how Gemma works so you can create nodes for yourself and others, keep reading!
This book has four chapters which can be read in any order.

### Index
* **[Node](node_intro.md)**: How nodes work under the hood.
* **[Values](values_intro.md)**: What flows over the wires.
* **[Face](face_intro.md)**: How a node looks.
* **[Project](project_intro.md)**: How Gemma stores your projects.

## Node

- [Properties](properties.md) Fields, the constructor, and the name and appearance of a node.
- [I/O](io.md) Ports, cables, files, channels, and devices.
- [Execute](execute.md) Input values, results, and instance state.
- [Slots](slots.md) Run another node and place its card on your own.
- [Time](time.md) Clocks, feedback loops, playback, film export, and async work.
- [Exceptions](exceptions.md) Thrown exceptions, error messages, and their effects.

## Values

- [Types](types.md) Numbers, text, vectors, colors, lists, records, and their TypeScript types.
- [Textures](textures.md) Pixels, color spaces, and pixel shaders in WGSL.
- [Drawings](drawings.md) Paths, layers, painting, and text as shapes.
- [Scenes](scenes.md) Meshes, points, transforms, materials, lights, cameras, and 3D shaders.
- [Sound](sound.md) Samples, mixing, playback, and recording.

## Face

- [Display and fields](display_and_fields.md) Arrange ready-made controls from @gemma/ui.
- [Canvas](canvas.md) Draw a meter, show values, and choose colors and materials.
- [Press and drag](press_and_drag.md) Change a value with the mouse or make a retry button.
- [Boxes](boxes.md) Lay out text, images, and drawings with gp.
- [Plate and ports](plate_and_ports.md) Place cable ends or build the whole card yourself.

## Project

- [Workspace](workspace.md) Put files in a project and connect nodes in workspace.json.
- [Groups](groups.md) Nest nodes or run a group independently.
- [Shots and demos](shots_and_demos.md) Check named states, expect a fault, or make a library film.
- [Variants](variants.md) Save a setup with its files and connected nodes.
- [Packages](packages.md) Install a package or share nodes across projects.
- [Web pages](web_pages.md) Choose what to export, play sound, and exchange values with a page.
