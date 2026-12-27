# Scenes

Connect objects and lights to Render to turn a 3D scene into a texture. Add a camera to choose the view.

```js
import {
  camera, cameras, light, lights, materials, object, objects
} from "@gemma/scene";

export default {
  name: "Triangle",
  outputs: { shape: object(), light: light(), eye: camera() },
  execute() {
    const geometry = {
      position: [-120, -80, 0, 120, -80, 0, 0, 120, 0],
      normal: [0, 0, 1, 0, 0, 1, 0, 0, 1],
    };
    const material = materials.from({ tint: [1, 0.5, 0, 1] });
    return {
      shape: objects.from({ geometry, material }),
      light: lights.from({ color: [1, 1, 1, 1], intensity: 1 }),
      eye: cameras.from({
        position: [0, 0, 600], target: [0, 0, 0],
        lens: "Orthographic", height: 320, frame: [512, 512],
      }),
    };
  },
};
```

Connect Shape to an object input, Light to a light input and Eye to the camera input. The orange triangle should point up. The camera looks along negative z, so the front of the triangle faces positive z.

Use the singular name for a port type and the plural name with `.from` to make the value. For example, Eye declares `camera()` and returns the record from `cameras.from(…)`. Each maker fills in the usual values before the record goes onto the cable.

## Mesh columns

A mesh is a surface built from triangles. Use `mesh({ position: vector(3), normal: vector(3) })` from `@gemma/core` for a mesh port like the geometry in Triangle. The `uv`, `color` and `face` columns can be absent.

List the three corners of each triangle counterclockwise as seen from outside. Use one flat list of numbers per column, in the same corner order in all columns. Gemma turns each column in the table that you supply into a [`Float32Array`](types.md#typed-arrays). It does the same for any other column you declare in `mesh(…)`. Other fields, such as `box` and `faces`, keep their original form.

| Column | Per corner |
| --- | --- |
| `position` | Three coordinates, x right, y up, z toward you. |
| `normal` | Three components of the direction out of the surface. |
| `uv` | Two coordinates from 0 to 1 on a wrapped texture. |
| `color` | Three or four components. |
| `face` | The number of the side this corner belongs to. |

You can also supply `box` as `[[left, right], [bottom, top], [back, front]]` and `closed` to say whether the surface has no holes.

To describe the numbered sides, add `faces`, a list of records with these fields.

| Field | Example for one side |
| --- | --- |
| `id` | The number in the `face` column, for example `0`. |
| `name` | A label such as `"Front"`. |
| `size` | Width and height, for example `[120, 80]`. |
| `corners` | Positions `[u, v]` around the side, such as `[[0, 0], [1, 0], [1, 1], [0, 1]]`. |
| `neighbors` | One entry per edge, such as `[{ face: 2, edge: 1 }, null, null, null]`. Use `null` where no other side meets this one. |

Edge 0 runs from the first corner to the second. The last edge returns to the first corner. Here edge 0 meets edge 1 of the side with id 2.

## Points in columns

Use `points` to pass a long list of records without building an object per item. The `length` counts places in the list. Supply numbers for every place in each column.

```js
import { number, points, vector } from "@gemma/core";

export default {
  name: "Pair",
  outputs: { places: points({ position: vector(3), scale: number() }) },
  execute() {
    return {
      places: {
        length: 2,
        position: [0, 0, 0, 50, 0, 0],
        scale: [1, 2],
      },
    };
  },
};
```

The second point is at `[50, 0, 0]` with scale 2. Gemma’s nodes expect `position` and also recognize `rotation` in degrees, `scale`, `color` and `opacity`. A set of points counts as a [list](lists.md).

When a list with a [gap](lists.md#gaps) reaches a `points(…)` input, Gemma puts `NaN` in each column at that place. For example, if the first point in the pair is `null`, the input gets `position: [NaN, NaN, NaN, 50, 0, 0]` and `scale: [NaN, 2]`. Gemma’s nodes skip the missing point. In a loop over these positions, skip index `i` when `Number.isNaN(position[3 * i])`.

## Transforms

A transform records where the origin and axes end up. `transform(2)` takes `{ origin, x, y }`. `transform(3)` adds `z`. The direction of each axis gives its rotation and the length gives its scale.

Import `transforms` from `@gemma/core`. To move a point by `t`, read `transforms.join(t, transforms.from({ position })).origin`.

| Function | Result |
| --- | --- |
| `transforms.from({ position, rotation, scale, pivot })` | Make a transform. All fields are optional. An empty object leaves everything in place. Use one angle in the plane or three in space. The pivot is the fixed point of the turn or scale. |
| `transforms.join(parent, child)` | Place the child in the parent’s coordinates. |
| `transforms.inverse(t)` | The transform back, or `null` if there is no inverse. |

## Records for Render

Import these functions from `@gemma/scene`. Pass a record with the fields you want to set. An absent field on the result has a meaning of its own, such as a surface without an image. If you build a record by hand and leave out a required field, the fault names the function that can fill it in.

### object()

The port type for an object. Its `geometry` is a mesh, points or lines. Its `placement` is a [transform](#transforms) and its `material` describes the surface.

### objects.from(options)

Make an object with `objects.from({ geometry, material })`. The result includes its placement.

To move the object, also pass `placement: transforms.from({ position: [100, 0, 0] })`. Import `transforms` from `@gemma/core`.

### material()

The port type for a surface. Use it to send a material separately from the geometry.

### materials.from(options)

Make a material with `materials.from({ tint: [1, 0.5, 0, 1] })` for opaque orange.

The result has `tint` with four numbers, `roughness`, `metal`, `height` and `alpha`. A texture map sets a property at each point on the surface.

| Field | Use |
| --- | --- |
| `image` | Wrap a texture around the object. Omit for a surface without an image. |
| `repeat` | Include this field to turn on tiling. Use `[3, 2]` for three repeats across and two up, or one number for both. Leave it out to keep tiling off. |
| `roughness` | Use a number from 0 for a mirror to 1 for a dull surface, or a texture where white is dull. |
| `metal` | Set how metallic the surface looks with a number from 0 to 1, or a texture where white is metal. |
| `normalMap` | An optional texture that tells Render which way each spot faces when it calculates the lighting. |
| `heightMap`, `height` | Add an optional gray texture for bumps. Set `height` in scene units to say how far white stands out from black. A negative number makes white sink in. |
| `alpha` | Use `"Cutout"` or `"Blend"` for transparency, or `"Shadow"` to show only the shadow cast on the surface. |
| `shader` | Optionally supply the result of a [Surface Shader](shaders.md#shade). |

### light()

The port type for a light. Connect it to one of Render’s light inputs.

### lights.from(options)

Make a light. Triangle supplies `color` and `intensity` and gets light from all directions.

The result also has `cone`, `size`, `shadows`, `detail` and `corners`. Direction, position and panorama can be absent.

| Field | Use |
| --- | --- |
| `toward` | Direction to the light. Omit for light from all directions. |
| `position` | Place a lamp. Omit for a distant source like the sun. |
| `cone` | Angle of the beam in degrees. |
| `size`, `shadows` | Enable shadows with `shadows` and increase `size` for softer edges. |
| `detail` | Set how finely Gemma draws this light’s shadow. |
| `corners` | Darken corners. |
| `image` | Light the scene with a panorama. |

## Lines and scene data

**Lines** have `points`, `links` and `width`. The links are points with `from` and `to` columns naming the ends.

The **scene** Render sends to Motion Map has `camera`, `objects`, `depthMap` for the distance at each pixel and `objectMap` for object numbers starting at 1.

## Camera and projection

Import these functions from `@gemma/scene`. Render can work with its camera input left free.

### camera()

Use `camera()` for the port type. A camera on a cable has all eight fields below.

### cameras.from(options)

Make a complete camera from the fields you choose.

For example, `cameras.from({ position, target })` fills in the other six fields. Returning `{ position, target }` by itself at a camera output gives a fault that points to `cameras.from()`.

| Field | Meaning |
| --- | --- |
| `position` | Where the camera stands, for example `[500, 400, 700]`. |
| `target` | What it looks at, for example `[0, 0, 0]` for the origin. |
| `up` | Which direction appears upright. |
| `lens` | `"Perspective"` or `"Orthographic"`. In the latter, distance leaves object size unchanged. |
| `angle`, `height` | Perspective field of view in degrees, initially 40, or the height visible through an orthographic lens, initially 600. |
| `frame` | Texture dimensions, initially `[1920, 1080]`. |
| `clip` | Near and far distances, initially `[10, 100000]`. |

### project(camera, point)

Locate a 3D point in the image. The result is `{ position, depth, state }`.

`position` counts pixels from the top left. Check `state` before drawing a marker. It can be `"visible"`, `"outside"`, `"behind"`, `"near"` or `"far"`.

### unproject(camera, [x, y], depth)

Turn a pixel and its depth back into a point in space.
