---
after: execute, types
---

# Shapes in space

After this page you can write nodes that make a mesh, thousands of dots, places, lights and cameras for the node Render.

Space is counted in the same units as a picture. x goes to the right, y goes up, and z comes toward you.

## A mesh

```graph
pyramid: nodes/pyramid width=200 height=160
render: Render
pyramid.mesh -> render.object0
```

A mesh is a surface made of triangles. Every triangle has three corners, and every corner has a place.

```js nodes/pyramid#triangles
```

This function gives six triangles: four sides and two for the ground. Seen from outside, the three corners go around against the clock. Gemma sees by this which side is the outside.

```js nodes/pyramid#execute
```

`position` and `normal` are long lists of numbers, three for every corner. The normal is the direction that points out of the surface. The light needs it: a side that faces a lamp is bright.

All three corners of a side have the same normal here, so the side looks flat. On a ball every corner has its own, and so it looks round.

### createMesh(attributes, columns, vertices, { faces, box, closed })

Makes a mesh that can go on a cable of the kind `mesh(attributes)`.

- `attributes` says what every corner has, the same way as in [`mesh`](types.md#mesh-attributes).
- `columns` has one list of numbers for each attribute.

The nodes that come with Gemma know these attributes.

| Attribute | Kind | What it is |
| --- | --- | --- |
| `position` | `vector(3)` | where the corner is |
| `normal` | `vector(3)` | the direction out of the surface |
| `uv` | `vector(2)` | the place on a picture that is wrapped around, from 0 to 1 |
| `color` | `vector(3)` or `vector(4)` | the color of the corner |
| `face` | `number()` | the number of the side it belongs to |

`vertices` is the number of corners. The columns say it already, so it can be left out. When it is there, it has to agree with them.

What comes last says more about the mesh, and all of it can be left out.

- `box` is how far the mesh reaches, such as `[[-100, 100], [0, 160], [-100, 100]]`: from left to right, from bottom to top and from back to front.
- `closed` is `true` for a surface without holes, and `false` for one with an edge.
- `faces` are the numbered sides, as the node Mesh has them. Attach to Surface and Wrap Drawing need them.

Without `box` and `closed`, the nodes that need them go through all corners to find out.

A finished mesh says how many corners it has: `mesh.vertices`. [`readBuffer(mesh, "position")`](pictures.md#readbuffer-value-name) gives its numbers.

### vectors

Functions that calculate with directions and places, written as lists of numbers.

- `vectors.plus(a, b)` adds. `vectors.plus(a, b, 0.5)` adds half of `b`.
- `vectors.minus(a, b)` gives the way from `b` to `a`.
- `vectors.times(a, 2)` makes it twice as long.
- `vectors.mix(a, b, 0.5)` gives the point halfway between.
- `vectors.dot(a, b)` says how much two directions agree.
- `vectors.cross(a, b)` gives the direction that stands upright on both.
- `vectors.unit(a)` makes it as long as 1, or gives `null` when it has no length.

## Many dots

```graph
spiral: nodes/spiral count=400 turns=5
render: Render
spiral.places -> render.object0
```

```js nodes/spiral#execute
```

Dots, copies and particles come as one very long list. A list with an object for each dot would be slow, so it is stored in columns: all positions, all colors, all sizes.

The list still counts as a list. `places.length` says how many dots there are, and a node that takes a list of places takes this one.

### createPoints(attributes, columns, length)

Makes a long list that can go on a cable of the kind `points(attributes)`.

`attributes` and `columns` go together as in `createMesh`. The column of a `vector(3)` has three numbers for every dot. `length` can be left out, because the columns say how many there are.

These columns are known to Render, Instance, Connect and the other nodes for many things.

| Column | Kind | What it is |
| --- | --- | --- |
| `position` | `number()` or a vector | where it is |
| `rotation` | `number()` or `vector(3)` | how it is turned, in degrees |
| `scale` | `number()`, `vector(2)` or `vector(3)` | how large it is |
| `color` | `color()` | its color |
| `opacity` | `number()` | how solid it is, from 0 to 1 |

Only `position` has to be there. An ordinary list of such records works too: `[{ position: [0, 0, 0], scale: 2 }]`.

## Places and turns

```node nodes/orbit day=75
```

```js nodes/orbit#execute
```

A transform says where a thing stands, how it is turned and how large it is. The node gives out two of them. They go into Transform of the node Object.

`from` makes a transform from a position, a rotation and a size. `join` puts one into another: the moon goes around the planet, and the planet goes around the sun.

```graph
clock: Clock
orbit: nodes/orbit
pyramid: nodes/pyramid
planet: Object
render: Render
clock.elapsed -> orbit.day
orbit.planet -> planet.transform
pyramid.mesh -> planet.geometry
planet.object -> render.object0
```

### transforms

Functions that make transforms and calculate with them.

- `transforms.from({ position, rotation, scale, pivot })` makes one. All four can be left out. With two numbers for a position it is flat, with three it is in space. `rotation` is one angle, or three for x, y and z. `pivot` is the point that stays where it is while the rest turns and grows.
- `transforms.join(parent, child)` puts the child into the parent.
- `transforms.inverse(t)` gives the way back, or `null` when there is none.
- `transforms.point(t, p)` moves a point.
- `transforms.direction(t, v)` turns a direction, but doesn't move it.
- `transforms.normal(t, n)` turns a normal, so that it still stands upright on the surface.
- `transforms.rotation(t)` keeps only the turn.
- `transforms.solid(t)` makes a flat one into one in space.
- `transforms.identity(3)` is the one that changes nothing.
- `transforms.matrix(t)` gives the sixteen numbers that a graphics card wants.
- `transforms.axes(x, y, z)` gives nine numbers for three angles: the directions in which x, y and z point after the turn.

## Lights

```graph
pyramid: nodes/pyramid
candle: nodes/candle
render: Render
pyramid.mesh -> render.object0
candle.light -> render.light0
```

```js nodes/candle#light
```

```js nodes/candle#execute
```

A light is an ordinary object. Records [fit by their fields](types.md#struct-fields-name), so a node of your own can make one that Render takes. The same goes for everything else in a scene.

| Value | Field | What it is |
| --- | --- | --- |
| light | `color` | its color |
| | `intensity` | how strong it is, 1 is 100 % |
| | `toward` | the direction to the light. Without it the light comes from everywhere |
| | `position` | where the lamp is. Without it the light is as far away as the sun |
| | `cone` | how wide the lamp shines, in degrees |
| | `size` | how large the light is: a length for a lamp, degrees for a sun. A larger one makes softer shadows |
| | `shadows` | whether it throws shadows |
| | `detail` | how finely its shadows are drawn, from 0 to 1. Without it they are as fine as can be |
| | `corners` | whether less of a light from everywhere gets into corners and gaps |
| | `image` | a panorama of the surroundings, for a light from everywhere. Its bright parts light the scene, and smooth objects mirror it |
| object | `geometry` | a mesh, dots or lines |
| | `placement` | a transform |
| | `material` | a material |
| material | `tint` | the color, with opacity. An object throws a shadow as dark as it is opaque |
| | `image` | the picture that is wrapped around |
| | `roughness` | from 0 for a mirror to 1 for dull, or a picture where white is dull |
| | `metal` | from 0 to 1, or a picture where white is metal |
| | `normalMap` | a picture that says which way each spot faces, for fine bumps in the light. Green points up |
| | `heightMap` | a gray picture of bumps in the light, where white stands out |
| | `height` | how far white stands out, in scene units. Below 0 it goes inward |
| | `alpha` | `"Cutout"` or `"Blend"` |
| | `repeat` | how often the pictures repeat, across and up |
| | `shader` | the code of a [Surface Shader](shaders.md#shaders-for-shapes) |
| lines | `points` | the ends of the lines, a list of places |
| | `links` | which ends belong together, as points with `from` and `to` |
| | `width` | how thick the lines are |
| scene | `camera` | the camera it was drawn through |
| | `objects` | a list of everything that was drawn |
| | `depthMap` | how far each pixel is from the camera |
| | `objectMap` | which object each pixel shows, counted from 1 |

A light has to have `color` and `intensity`, an object `geometry`, a material `tint`, and lines and a scene everything. The rest can be missing.

Render gives out a scene for the node Motion Map.

## Cameras

A camera has many fields that have to go together, among them the sixteen numbers of its matrix. A function in the package `@gemma/scene` calculates them.

```bench nodes/fly-around angle=30
```

```js nodes/fly-around#execute
```

### createCamera({ position, target, up, lens, angle, height, frame, clip })

Makes a camera for the node Render.

It is imported from `@gemma/scene`, and so is `cameraShape`, the kind for the output.

Each field can be left out. Then it has the value in the last column.

| Field | What it is | Without it |
| --- | --- | --- |
| `position` | where the camera stands | `[500, 400, 700]` |
| `target` | what it looks at | `[0, 0, 0]` |
| `up` | the direction that is up in the picture | `[0, 1, 0]` |
| `lens` | `"Perspective"` or `"Orthographic"`. The second makes far things as large as near ones | `"Perspective"` |
| `angle` | how wide a perspective camera looks, in degrees | `40` |
| `height` | how much an orthographic camera sees from the bottom to the top | `600` |
| `frame` | the size of the picture | `[1920, 1080]` |
| `clip` | the nearest and the farthest distance that can be seen | `[10, 100000]` |
