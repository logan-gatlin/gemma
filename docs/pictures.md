---
after: execute, light
---

# Pictures

After this page you can write nodes that make a picture, read one, change one, and look at a small copy while the face is drawn.

## Make a picture

```bench nodes/stripes count=6
```

```js nodes/stripes#paint
```

A picture is a long list of numbers. It begins in the top left corner and goes to the right, line after line. Every point of the picture, called a pixel, has four numbers: red, green, blue and opacity.

The list is new, so it is full of zeros. A pixel with four zeros is clear. This is why the gaps between the stripes are clear.

```js nodes/stripes#execute
```

`createTexture` turns the list into a picture. It gets the function that draws, not the list itself. Gemma calls the function when somebody needs the picture: a face that shows it, a node that reads it, or a film that is saved. A picture that nobody needs costs no time.

### createTexture(size, samples)

Makes a picture that can go on a cable of the kind `texture()`.

- `size` is `{ width, height }`, in pixels, and it can also have a `format`.
- `samples` is the list of numbers, or a function that gives it.

The format says what the numbers are. Without one it is `"rgba8"`.

| Format | List | Numbers for a pixel | What they mean |
| --- | --- | --- | --- |
| `"rgba8"` | `Uint8Array` | 4 | colors of a screen, from 0 to 255 |
| `"rgba16f"` | `Float16Array` | 4 | light, where 1 is white |
| `"r8"` | `Uint8Array` | 1 | one level, from 0 to 255 |
| `"r32f"` | `Float32Array` | 1 | any number |
| `"rg32f"` | `Float32Array` | 2 | two numbers, such as a direction |

A list that a function gives has to be of the kind in the table. When you give the list itself, an ordinary list will do: `createTexture({ width: 1, height: 1 }, [255, 0, 0, 255])` is one red pixel.

## Light instead of bytes

```bench nodes/glow strength=8
```

```js nodes/glow#paint
```

With `"rgba16f"` the numbers are light. They can be more than 1, and then the picture is brighter than white paper. You can't see that on the face, but a blur or a lens uses it.

Red, green and blue are multiplied with the opacity. So a pixel that is half clear holds half the light. [Light and units](light.md#light-in-pictures) says more about it.

## Read a picture

```node nodes/mirror
```

```js nodes/mirror#flip
```

```js nodes/mirror#execute
```

A picture that comes in has no numbers in it yet. It only says what it is: `image.texture` holds its `width`, `height` and `format`.

`readBuffer` gets the numbers. It stands in the function that draws, so the mirror reads its picture only when somebody looks at the mirror.

### readBuffer(value, name)

Gives a copy of the numbers of a picture, a mesh or points.

For a picture, `name` is the format you would like to have. Without it you get `"rgba8"`, whatever the picture itself has. For a [mesh or points](scene.md) it is the name of the attribute, such as `"position"`. A list of names gives a list of copies of a picture or a mesh, and the graphics card sends all of them at once.

The copy is yours. You can change it without harm to the picture.

It works in `execute` and in the function that draws. In `display` there is [`glance`](#glance-picture-format).

## Read a color

```graph
glow: nodes/glow
middle: nodes/middle-color
glow.image -> middle.image
```

```js nodes/middle-color#execute
```

The numbers of a picture are light, and a color on a cable has the numbers of a screen. So a color is divided by the opacity first and then [turns into a screen number](light.md#light-in-pictures).

## Many pixels take time

A picture of 1920 × 1080 has two million pixels. A loop over all of them takes longer than a tick, and everything else waits for it.

- A [shader](shaders.md) does the same work on the graphics card, for all pixels at once. It is the right tool for a picture that moves.
- An `async execute` does it [in the background](background.md). It is the right tool for a picture that is made once.

## Look at a picture on the face

```graph
stripes: nodes/stripes
shades: nodes/shades
stripes.image -> shades.image
```

```js nodes/shades#display
```

This node counts how many pixels are dark and how many are bright. It doesn't need the whole picture for that.

To only show a picture there is a ready part, [`instruments.picturePanel`](instruments.md).

### glance(picture, format)

Gives a small copy of a picture to `display`.

The copy is `{ width, height, format, data }`. It is at most 512 pixels wide and 300 high, and `data` is the list of numbers. `format` is one of the table above, and without it `"rgba8"`.

The copy can come a moment later than the picture. Until then the face stays as it was.

### mediaError(picture)

Gives the sentence that says why a picture could not be made, or `null` when it is fine.

A picture can fail late, when somebody looks at it. `glance` then stops the whole face. A `display` that asks `mediaError` first can draw the rest. The sentence still appears on the node.

## Films and cameras

The nodes Video and Video Input play a film and show a camera. A node of your own can do both.

```bench nodes/film-facts file="assets/rings.mp4"
```

```js nodes/film-facts#execute
```

### openFilm(path)

Opens a film, and gives `null` until it is known.

Then it gives `seconds`, and `width` and `height` in pixels, as the film is shown. A film from a phone that was held upright is higher than wide.

```js nodes/film-still#execute
```

`film.show(seconds)` gives the picture at that time, as [light](light.md#light-in-pictures) like every other picture. It gives `null` until the first one is there. A film is read beside everything else. So on the canvas the picture can come a moment later, and until then the last one stays. A film that Gemma saves waits for each of them.

### openLive(device)

Opens a camera, a screen or a window, and gives `null` until the first picture is there.

It gives `width`, `height` and `picture`, the newest one. The node Video Input is made with it.

A live picture can't be [saved in a film](films.md#what-stops-a-film).
