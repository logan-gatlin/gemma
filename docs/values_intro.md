# Introduction

A cable carries [one value](execute.md#results) from an output to an input, or `undefined` when there is no value.
The [type](types.md) describes each value.
For example, `Vector2` describes a pair of numbers such as `[3, 4]`.
A [list](execute.md#lists) of two such vectors has type `Vector2[]` and can hold `[[3, 4], [5, 6]]`.

A [drawing](drawings.md) can describe a circle by its path and fill.
A [texture](textures.md) represents the same circle as a grid of pixels.
[Render](scenes.md) produces a texture from a camera’s view of a 3D scene.

Each [sound](sound.md) value holds a block of stereo samples for the tick.
