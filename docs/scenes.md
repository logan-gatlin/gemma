# Scenes

Render turns objects and lights into a texture.
A camera determines the projection and framing.
Without a connected camera, Render supplies the view.
[3D shaders](#3d-shaders) can move vertices, change surface lighting, or accelerate particles.

```ts
import type { Mesh, Transform } from "@gemma/core";
import {
  type Camera, cameras, type Light, lights, type Material, materials, objects
} from "@gemma/scene";

type Solid = { geometry: Mesh; material: Material; placement: Transform };
type Result = { shape: Solid; light: Light; eye: Camera };

export default class Triangle {
  static meta = { name: "Triangle" };
  execute(): Result {
    const geometry = {
      position: Float32Array.of(-120, -80, 0, 120, -80, 0, 0, 120, 0),
      normal: Float32Array.of(0, 0, 1, 0, 0, 1, 0, 0, 1),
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
  }
}
```

Triangle supplies an object, a light, and a camera.
The orange triangle faces positive z.
The camera looks along negative z, so the triangle appears upright.

## Mesh columns

A mesh describes a surface as triangles.
Each triangle has three corners in counterclockwise order as seen from outside.
Each column is a flat array in the same corner order.

Triangle’s geometry is a `Mesh` with a position and a normal for each corner.
Gemma converts the supplied standard columns and any additional declared columns to [`Float32Array`](types.md#typed-arrays).
Fields such as `box` and `faces` retain their original form.

| Column | Per corner |
| --- | --- |
| `position` | Three coordinates, with x right, y up, and z toward the viewer. |
| `normal` | Three components of the outward surface normal. |
| `uv` | Optional pair of texture coordinates from 0 to 1. |
| `color` | Optional red, green, blue, and opacity. |
| `face` | Optional number identifying the side that contains this corner. |

The bounding `box` has the form `[[left, right], [bottom, top], [back, front]]`.
The flag `closed` indicates a surface without holes.
The optional `faces` list describes the numbered sides.

| Field | Example for one side |
| --- | --- |
| `id` | The number in the `face` column, for example `0`. |
| `name` | A label such as `"Front"`. |
| `size` | Width and height, for example `[120, 80]`. |
| `corners` | Positions `[u, v]` around the side, such as `[[0, 0], [1, 0], [1, 1], [0, 1]]`. |
| `neighbors` | One entry per edge, such as `[{ face: 2, edge: 1 }, null, null, null]`. A `null` entry marks an edge without a neighbor. |

Edge 0 runs from the first corner to the second.
The last edge returns to the first corner.
In the table, edge 0 meets edge 1 of the side with id 2.

## Points in columns

The `Points` type stores a [list](execute.md#lists) of records in columns.
The `length` field counts items.
Every column has space for every item, with vector components stored together.

```ts
import type { Points, Vector3 } from "@gemma/core";

type Result = { places: Points<{ position: Vector3; scale: number }> };

export default class Pair {
  static meta = { name: "Pair" };
  execute(): Result {
    return {
      places: {
        length: 2,
        position: Float64Array.of(0, 0, 0, 50, 0, 0),
        scale: Float64Array.of(1, 2),
      },
    };
  }
}
```

The second point is at `[50, 0, 0]` with scale 2.
Gemma’s scene nodes expect `position` and recognize `rotation` in degrees, `scale`, `color`, and `opacity`.
The type of such a record is `Place` from `@gemma/scene`.
The TypeScript input type is `Points`, with a `Float64Array` for each numeric column.

A `null` item in a list converted to `Points` puts `NaN` in each numeric component at that index.
A missing first point gives `position: [NaN, NaN, NaN, 50, 0, 0]` and `scale: [NaN, 2]`.
Gemma’s nodes skip that point.
For three-component positions, `Number.isNaN(position[3 * i])` identifies a gap at index `i`.

## Transforms

A transform records the new origin and axes.
Axis direction encodes rotation and axis length encodes scale.
`Transform<2>` holds `{ origin, x, y }`.
`Transform<3>` adds `z`.

The `transforms` functions come from `@gemma/core`.
The position of a point after a transform `t` is `transforms.join(t, transforms.from({ position })).origin`.

| Function | Result |
| --- | --- |
| `transforms.from({ position, rotation, scale, pivot })` | A transform with optional fields. An empty object gives the identity. Rotation takes one angle in 2D or three in 3D. The pivot is the fixed point of rotation or scaling. |
| `transforms.join(parent, child)` | The child expressed in the parent’s coordinates. |
| `transforms.inverse(t)` | The inverse transform, or `null` if none exists. |

## Records for Render

The `.from` constructors in `@gemma/scene` fill in defaults.
A record missing a required field causes a fault that identifies the constructor.

### Thing

An object combines `geometry`, a `placement` transform, and an optional `material`.
Geometry can be a mesh, points, or lines.

### objects.from(options)

Returns an object with a placement.
`objects.from({ geometry, material })` supplies the identity transform.
A placement of `transforms.from({ position: [100, 0, 0] })` translates the object 100 units along x.

### Material

Describes the surface of an object.
A material can travel separately from its geometry.

### materials.from(options)

Returns a material.
`materials.from({ tint: [1, 0.5, 0, 1] })` gives opaque orange.
The default tint is opaque white.

| Field | Meaning |
| --- | --- |
| `image` | Optional texture wrapped around the object. |
| `repeat` | Texture tiling, off when omitted. `[3, 2]` repeats three times across and twice up. One number applies to both axes. |
| `roughness` | From 0 for a mirror to 1 for a dull surface, or a texture where white is dull. Defaults to 1. |
| `metal` | Metallic fraction from 0 to 1, or a texture where white is metal. Defaults to 0. |
| `normalMap` | Texture that sets the surface direction for lighting at each point. |
| `heightMap`, `height` | Gray texture and the distance from black to white in scene units. Height defaults to 10. Negative values recess white areas. |
| `alpha` | Transparency mode, `"Cutout"` by default. `"Blend"` blends translucent surfaces. `"Shadow"` shows only the shadow cast on the surface. |
| `shader` | Optional [Surface Shader](#shade) result. |

### Light

A source of light for the scene.

### lights.from(options)

Returns a light.
With no options it supplies white light from all directions at intensity 1.

| Field | Meaning |
| --- | --- |
| `toward` | Direction toward the light. Omission gives light from all directions. |
| `position` | Lamp location. A directional light without a position is distant. |
| `cone` | Beam angle in degrees, by default 360. |
| `size`, `shadows` | Shadows default to off. With shadows on, a larger source softens their edges. |
| `detail` | Shadow resolution. |
| `corners` | Whether corners darken. |
| `image` | Panorama for lighting the scene. |

## Lines and scene data

**Lines** have `points`, `links`, and `width`.
Their type is `Lines` from `@gemma/scene`.
The links are points with `from` and `to` columns identifying the endpoints.

The **scene** output of Render supplies Motion Map with `camera`, `objects`, a `depthMap` of pixel depths, and an `objectMap` of object numbers starting at 1.

## Camera and projection

### Camera

A camera on a cable has all nine fields below.

### cameras.from(options)

Returns a complete camera.
`cameras.from({ position, target })` supplies the remaining seven fields from their defaults.

| Field | Meaning | Default |
| --- | --- | --- |
| `position` | Camera location. | `[500, 400, 700]` |
| `target` | Point at the center of the unshifted view. | `[0, 0, 0]` |
| `up` | Upright direction. | `[0, 1, 0]` |
| `lens` | `"Perspective"` or `"Orthographic"`. Orthographic size is independent of distance. | `"Perspective"` |
| `angle` | Vertical field of view in degrees for perspective projection. | `40` |
| `height` | Visible height in scene units for orthographic projection. | `600` |
| `frame` | Texture dimensions in pixels. | `[1920, 1080]` |
| `clip` | Near and far distances. | `[10, 100000]` |
| `shift` | Rightward and upward offsets as fractions of the frame, without rotating the camera. | `[0, 0]` |

A shift of `[0, 0.25]` places the target a quarter of the frame height below the center.

### project(camera, point)

Projects a 3D point into the image and returns `{ position, depth, state }`.

`position` is in pixels from the top left.
`depth` is distance along the camera’s forward axis.
`state` classifies the point as `"visible"`, `"outside"`, `"behind"`, `"near"`, or `"far"`.

### unproject(camera, [x, y], depth)

Returns the 3D point at the given pixel position and depth.

## 3D shaders

Deform, Surface Shader, and Force use the same [WGSL input declarations](textures.md#ports-in-wgsl) as pixel shaders.
Each has its own function signature and accepts no `output` declarations.
The outputs of Surface Shader and Force have the types `Shader` and `Force` from `@gemma/scene`.
In all three, `look(texture, uv)` takes coordinates from 0 to 1 with the origin at the bottom left.

| Node | Function | Textures | Lists |
| --- | --- | --- | --- |
| Deform | `fn place(v: Vertex) -> vec3f` | 14 | 2 |
| Surface Shader | `fn shade(s: Surface) -> vec3f` | 11 | 3 |
| Force | `fn push(p: Particle) -> vec3f` | 12 | 4 |
| Force with neighbors | `fn meet(p: Particle, other: Particle) -> vec3f` | 12 | 3 |

### place(v)

Returns a mesh vertex’s new position.
The shared outward direction `v.out` lets adjoining faces move together along their common edge.

`Vertex` has `position`, `normal`, and `out` of type `vec3f`, `uv` of type `vec2f`, and `face` of type `u32`.

```wgsl
fn place(v: Vertex) -> vec3f {
  return v.position + 10.0 * v.out;
}
```

This displacement moves each corner ten units outward.
For a flat, front-facing triangle, all three corners move ten units toward the viewer.

### shade(s)

Returns light from a point on a surface.
`s.lit` is the color under the scene’s lights.

| Type in Surface | Fields |
| --- | --- |
| `vec3f` | `lit`, `color`, `normal`, `toEye`, `position` |
| `vec2f` | `uv`, `at`, and `facing` (the normal as seen by the camera) |
| `f32` | `depth` |
| `u32` | `face`, `objectID` |

```wgsl
fn shade(s: Surface) -> vec3f {
  return s.lit * vec3f(1.0, 0.5, 0.0);
}
```

This shader preserves red, halves green, and removes blue.
`s.at` is the [pixel position](textures.md#draw) in the image.
Sampling with `look(image, s.uv)` requires a `uv` column on the [mesh](#mesh-columns).

### push(p)

Returns a particle’s acceleration.
A `Particle` has `position` and `velocity` of type `vec3f` and `age` of type `f32` from 0 to 1.

```wgsl
fn push(p: Particle) -> vec3f {
  return vec3f(0.0, -100.0, 0.0);
}
```

Under this acceleration alone, a particle initially at rest moves downward at 100 units per second after one second.

### meet(p, other)

Returns the contribution of one neighbor.
Force averages contributions from particles closer than the `f32` input `reach`.
An optional `push` adds its acceleration to the average.

```wgsl
input reach: f32 = 50;
fn meet(p: Particle, other: Particle) -> vec3f {
  return other.position - p.position;
}
```

This expression pulls each particle toward the center of its neighbors.
Neighbors 10 and 30 units to the right give an acceleration of 20 units per second squared to the right.
At the default reach of 50, a neighbor exactly 50 units away contributes nothing.
