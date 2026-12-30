# Introduction

A cable carries a [list of values](execute.md#results) from an output to an input.
The [type](types.md) describes each value.
For example, `Vector2` describes a pair of numbers such as `[3, 4]`.
A cable carrying that one vector holds `[[3, 4]]`.

A [drawing](drawings.md) can describe a circle by its path and fill.
A [texture](textures.md) represents the same circle as a grid of pixels.
[Render](scenes.md) produces a texture from a camera’s view of a 3D scene.

Each [sound](sound.md) value holds a block of stereo samples for the tick.
