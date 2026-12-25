---
after: pictures
---

# Shaders

After this page you can write a small program that the graphics card runs for every pixel of a picture, and give it ports and controls of its own.

## A program for one pixel

```shader shaders/blue
```

A shader is a function for one pixel. The graphics card calls it for all pixels of the picture, thousands of them at the same time. This is why a shader can draw a large picture anew in every frame.

The language is called WGSL. It is the language of all shaders in Gemma, and of web pages that use WebGPU.

You write a shader into the node Shader. Every shader there has a function `draw`. It gets the place of its pixel and gives back a color: red, green, blue and opacity. This one gives the same color everywhere.

The numbers are [light](light.md#light-in-pictures), not those of a screen. `0.1, 0.4, 1.0` is a light blue.

## A color for every place

```shader shaders/across
```

`at` is the place of the pixel, counted from the top left corner. `size` is the width and height of the picture. So `at.x / size.x` runs from 0 on the left to 1 on the right.

```shader shaders/disc
```

`fromMiddle(at)` is the same place, counted from the middle and with up as plus. `length` measures how far that is.

`saturate` keeps a number between 0 and 1. A pixel more than one step inside the edge gets 1, one outside gets 0, and one on the edge gets something in between. This makes the edge smooth.

The whole color is multiplied, also its opacity. So the picture is clear outside of the disc.

## Give it ports

```shader shaders/disc-ports radius=300
```

The lines at the top are not WGSL. Gemma reads them and makes the ports and the face from them.

- `name Disc;` is the title of the node.
- `input radius: f32 = 400, 0 to 900 px, "…";` is a port and a control. It begins at 400, goes from 0 to 900, and `px` stands behind the number.
- In the code, `radius` and `ink` can be used like any other value.

Every part after the type can be left out: the first value, the limits, the unit and the words. A line always ends with a semicolon.

```wgsl
input radius: f32;
input radius: f32 = 400;
input radius: f32 = 400, 0 to 900;
input radius: f32 = 400, 0 to 900 px;
input radius: f32 = 400, 0 to 900 px, "How far the disc reaches.";
```

Without a first value the port begins at 0, or at the nearest number within the limits. A color begins white.

These are the types of an input.

| Type | On the cable | First value | In the code |
| --- | --- | --- | --- |
| `f32` | a number | `= 1` | a number |
| `i32` | a number | `= 4` | a whole number |
| `bool` | true or false | `= true` | true or false |
| `vec2f` | two numbers | `= 0, 0` | `offset.x`, `offset.y` |
| `vec3f` | three numbers | `= 0, 0, 0` | `offset.x`, `offset.y`, `offset.z` |
| `vec4f` | four numbers | `= 0, 0, 0, 0` | `.x`, `.y`, `.z`, `.w` |
| `color` | a color | `= #ff8800` | light, times opacity |
| `picture` | a picture | | read it with `look` |
| `gray` | a picture | `= 1` | how bright it is, in `look(depth, at).r` |
| `map` | a picture | `= 1` | its numbers as painted or stored, in `look(depth, at).r` |
| `array<f32>` | a list of numbers | | `numbers[i]`, `numbersCount` |
| `array<vec2f>` | a list of points | | `points[i]`, `pointsCount` |
| `array<vec3f>` | a list of points in space | | `points[i]`, `pointsCount` |
| `array<color>` | a list of colors | | `colors[i]`, `colorsCount` |

The unit is `%`, `°` or up to four letters. With `%` the control shows 0.5 as 50 %, and the code still gets 0.5.

A Shader can take 16 pictures and 8 lists.

## Change a picture

```graph
stripes: nodes/stripes
clock: Clock
wobble: Shader source=@shaders/wobble.wgsl
stripes.image -> wobble.image
clock.elapsed -> wobble.time
```

```wgsl shaders/wobble
```

`look(image, at)` gives the color of a picture at a place. This shader doesn't look at its own place but a little to the side. How far to the side changes with the height and the time, and so the picture wobbles.

A shader has no clock. A time comes in through a port like everything else.

The new picture is as large as the first picture that comes in. The port Size decides instead when there is no picture, when a cable is plugged into Size, or when the key "Own size" is pressed.

These functions are there in every Shader.

| Function | What it gives |
| --- | --- |
| `look(image, at)` | the color of a picture at a pixel |
| `fromMiddle(at)` | the place counted from the middle, up is plus |
| `toPixel(position)` | the other way around |
| `toScreen(color)` | the numbers of a screen for a light, without the opacity in them |
| `toLight(color)` | the other way around |
| `brightnessOf(color)` | how bright a light looks |

## Lists

```graph
list: List in0=0.3 in1=0.9 in2=0.55 in3=0.7 in4=0.15
bars: Shader source=@shaders/bars.wgsl
list.value -> bars.numbers
```

```wgsl shaders/bars
```

A list has a second name with `Count` at the end, which says how many things are in it. The list can be empty, and then the count is 0.

## More than one picture

```graph
ripples: nodes/ripples
edges: Shader source=@shaders/two-pictures.wgsl
ripples.image -> edges.image
```

```wgsl shaders/two-pictures
```

An `output` line makes one more picture. The code puts a value into its name, and that is the pixel of this picture. What `draw` gives back still goes to Image.

| Type | What the code puts in |
| --- | --- |
| `picture` | a color, `vec4f` |
| `gray` | one number |
| `vec2f` | two numbers |

## When the code is wrong

The editor on the node checks the code while you type and marks the place of the fault. A line of Gemma that is wrong gets a sentence that says how to write it.

```wgsl
input size: f32 = 1;
```

> The name size is taken. Choose another one.

The names of the functions above are taken, and so are those of the usual functions of WGSL.

## Shaders for shapes

Three more nodes speak the same language. The function has another name, because it does something else. There are no `output` lines, and `look(image, uv)` counts the place on a picture from 0 to 1.

They also take fewer pictures and lists.

| Node | Pictures | Lists |
| --- | --- | --- |
| Shader | 16 | 8 |
| Deform | 14 | 2 |
| Surface Shader | 11 | 3 |
| Force | 12 | 4 |

**Deform** moves the points of a mesh. `place` gets one point and says where it goes.

```graph
clock: Clock
mesh: Mesh shape="Plane" width=300 height=200 divisions=24
sway: Deform source=@shaders/sway.wgsl
mesh.mesh -> sway.mesh
clock.elapsed -> sway.time
```

```wgsl shaders/sway
```

**Surface Shader** colors the surface of an object. `shade` gets one spot of the surface and says which light comes from it.

```wgsl shaders/rim
```

**Force** pushes particles. `push` gets one particle and says how quickly its speed changes.

```wgsl shaders/breeze
```

| Deform: `v` | Surface Shader: `s` | Force: `p` |
| --- | --- | --- |
| `position`, a point of the mesh | `lit`, the color with the lamps on | `position`, where it is |
| `normal`, the way out of the surface | `color`, the color without light | `velocity`, its way in one second |
| `out`, one way for all faces that meet there | `normal`, the way out of the surface | `age`, 0 at its start and 1 at its end |
| `uv`, its place on a picture, 0 to 1 | `toEye`, the way to the camera | |
| `face`, the number of its face | `facing`, the normal as seen, x and y | |
| | `position`, its place in the scene | |
| | `depth`, how far away it is | |
| | `uv`, its place on a picture, 0 to 1 | |
| | `at`, this pixel, from the top left | |
| | `face` and `objectID`, which face and which object | |

A Force can also have a function `meet(p: Particle, other: Particle)`. It gives the push from every particle that is nearer than an input with the name `reach`. Such a Force can take 3 lists.

## A shader in your own node

```bench nodes/ripples speed=1
```

```js nodes/ripples
```

A node of your own can draw with the graphics card too. The function for it is in the package `@gemma/graphics`, which comes with Gemma.

The code is the same as in the node Shader, with a function `draw` for one pixel. Only the `input` lines are missing. The node has its ports already, and it hands their values over in `inputs`. There, `time` and `ink` are names in the shader too.

### pass({ size, inputs, code })

Draws a picture with a shader and gives it back like [`createTexture`](pictures.md#createtexture-size-samples).

It is imported from `@gemma/graphics`.

- `size` is `[width, height]`, or a picture. With a picture the new one gets the same size. When it is `null`, the node stops and says "pass needs a size, which is a picture or [width, height]".
- `inputs` are the values for the shader, each under the name that it has in the code. They can be left out.
- `code` has a function `fn draw(at: vec2f) -> vec4f`, with `at` from the top left corner.

What a name is in the code follows from the value.

| Value | In the code |
| --- | --- |
| a number | `f32` |
| `true` or `false` | `bool` |
| a list of 2, 3 or 4 numbers | `vec2f`, `vec3f` or `vec4f` |
| a picture, or `null` for a clear one | read it with `look` |
| a list of such short lists | `points[i]`, `pointsCount` |
| `Float32Array.from(numbers)`, for any other list of numbers | `numbers[i]`, `numbersCount` |

A list can be empty. Then its count is 0.

All [functions of the node Shader](#change-a-picture) are there, and `size` as well. Their names are taken, so an input can't have one of them.

### rgba(color)

Gives a color four numbers, so that a shader can take it.

A color on a cable has three numbers, or four with an opacity. In a shader these would be two different things. `rgba` comes from `@gemma/graphics` as well, and adds an opacity of 1 where there is none. In the code, `toLight(ink)` makes light of such a color.

## Change a picture in your own node

```graph
ripples: nodes/ripples
dim: nodes/dim
ripples.image -> dim.image
```

```js nodes/dim#code
```

```js nodes/dim#execute
```

The picture that comes in is one of the inputs, and it also gives the size. A picture of another size than the new one is stretched over it by `look`.

An empty port gives `null`. A `null` instead of a picture is fine for `pass`, and a `null` instead of a number is not. This node gives nothing as long as one of the two is missing.
