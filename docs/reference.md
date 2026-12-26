# Every name

After this page you can find every name that a node imports. Each one has its sentence here and leads to the page where it is explained.

They all come from one place:

```js
import { number, now, ui } from "@gemma/core";
```

Names that a node gets without importing them stand on pages of their own: the [fields of a node](definition.md#all-fields), what [`execute` gets](execute.md#what-it-gets) and what [`display` gets](faces.md#what-it-gets).

## Kinds of values

```exports types
```

## Ports

```exports
node input output variadic integer
```

## Time

```exports
now momentOf wrapped
```

## Numbers and lists

```exports
clamp rangeOf atMost equalValues withGaps filled keysOf memo
```

## Sentences for faults

```exports
mustMatch plural mediaError fileFault
```

## Pictures and sounds

```exports
createTexture readBuffer glance light createSound describeSound
```

## Shapes in space

```exports
createMesh createPoints vectors transforms
```

## Files

```exports
cacheFolder endings
```

## Parts of a face

### ui

Holds the [ready parts](parts.md) of a face, and what [happens when somebody presses them](hands.md).

```exports ui
```

### gp

Holds [boxes and canvases](drawing.md) for a drawing of your own.

```exports gp
```

A box has these methods.

```exports methods
```

A canvas is painted with these.

```exports draw
```

### instruments

Holds what the nodes of Gemma are built from: [screens, knobs, faders and meters](instruments.md).

```exports instruments
```

A screen is painted with these.

```exports p
```

## From other packages

Some packages of Gemma hand out functions too. `createCamera` comes from `@gemma/scene`, and all others here come from `@gemma/graphics`.

```exports
createCamera pass rgba
polyline through rectangle ellipse polygon line together knot
markup bounds transformed layersOf measure flatten outline dash
```
