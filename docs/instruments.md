---
after: drawing, parts
---

# Instruments

After this page you know the ready instruments: screens, knobs, faders, keys, color fields and a piano, and the tools with which they are drawn.

They are all in `instruments`, and you import it from `@gemma/core`. The nodes that come with Gemma are made of them.

## A screen

```bench nodes/throw angle=45
```

### instruments.screen(height, paint, width)

A [part](parts.md): a screen of dark glass, on which your function draws.

It is as wide as a field when you give no width. The function gets the [`draw`](drawing.md) that you know, the size as `width` and `height`, and a box full of tools. This one takes six things out of it:

```js nodes/throw#plot
```

`graticule` draws the net, `trace` the shining line, `lamp` the ball, `text` and `note` write.

### instruments.face(width, height, paint)

A drawing with the same tools, but without a screen under it. `ui.fixed` makes a part of it.

## The tools for a screen

```node nodes/paint-box
```

```js nodes/paint-box#tools
```

Some tools draw something that you give them, such as words, a picture or a color. It comes first, then the place, then the size.

Lines, words and signs:

| Tool | What it draws |
| --- | --- |
| `line(x1, y1, x2, y2, color, width)` | a line with round ends |
| `path(d, stroke, width, fill)` | a path with round ends |
| `trace(d, color, width)` | a path that shines |
| `guide(d, color, width)` | a path with a dark edge, for drawing on top of a picture |
| `graticule(x1, y1, x2, y2, columns, rows)` | a net of thin lines |
| `span(x1, y1, x2, y2, color, hole)` | an arrow with two ends that shows a distance. `hole` leaves room for a number in the middle |
| `text(words, x, y, color, size, align, room)` | words in bold letters. They are in the middle of `x` when you say nothing else |
| `note(words, { x, y, room, color })` | quiet words in the middle of the screen, such as "—" for nothing |
| `number(value, { x, y, width, size, format, unit, color, align })` | a number, written like in a [field](parts.md#ui-number-name-options). It makes itself smaller when there is no room |
| `value(value, { x, y, width, size, shape })` | any value: a number, a text, a color, a picture, a sound |
| `swatch(color, x, y, width, height)` | a piece of color. One can see it when the color is transparent |
| `picture(picture, x, y, width, height, { align })` | a picture, as large as it fits and never stretched |
| `wave(level, x, y, width, height, color)` | bars like those of a sound. `level` is a function that gets 0 to 1 and gives back a height |
| `lamp(on, x, y, radius, color)` | a lamp. It is lit for `true` and dark for `false`. For `null` it has a dash |
| `cross(x, y, color, size)`, `plus(x, y, color, size)` | the two signs |
| `head(x, y, angle, color)` | the head of an arrow |
| `ways(x, y, radius, color)` | two heads that say: this can be pulled to the left and to the right |
| `rail(x, y, width, height, share, at)` | a bar for scrolling. `share` says how much one sees, `at` where one is |
| `veil({ y, height })` | a dark veil over everything that was drawn before |

## Metal, paper and glass

```node nodes/workbench
```

```js nodes/workbench#tools
```

| Tool | What it draws |
| --- | --- |
| `well(x, y, width, height)` | the glass of a screen |
| `slip(x, y, width, height)` | the paper of a field |
| `opening(x, y, width, height, { radius, fill })` | a hole in the metal |
| `lip(x, y, width, height, { ends })` | the shadow that the edge throws into the hole. It comes last |
| `tape(x, y, width, height, { pitch, origin, locked })` | a paper tape with holes |
| `rod(x1, y1, x2, y2, width, metal)` | a round stick, of `"steel"` or `"brass"` |
| `wire(d, width, metal)` | a bent wire along a path |
| `disc(x, y, radius, metal)` | a round piece of metal |
| `screw(x, y, radius)` | a screw |
| `handle(x, y, width, height, radius, locked, color)` | something to pull on. `locked` is the look for a value that a cable sets |
| `bead(x, y, radius, locked, color)` | the same as a small ball |
| `driven(d)` | a shape in the look for a value that a cable sets |
| `cast(height)` | no drawing, but the `shadow` of something that lies this high above the metal |

With a few of them one can build things:

```node nodes/metronome
```

```js nodes/metronome#box
```

## Knobs and faders

### instruments.encoder(context, name, { min, max, span, step, unit })

A knob with a number beside it, for an input or a setting.

`context` is the object that `display` gets. The knob needs it to know whether a cable is plugged in. Then it is a dial of glass that only shows the value.

With `min` and `max` the knob has a scale and turns from one end to the other. Without them it turns round and round. `step` is what a pull of one pixel changes. When you say nothing, the knob follows the hand: with a scale it goes from end to end in 150 pixels, and without one it changes a large number faster than a small one, as a number field does.

`span` gives these two ends to the knob alone, such as `[0, 2]`. One can still type a larger number into the field.

```js
ui.ports(instruments.encoder(context, "angle", { unit: "°", min: 0, max: 90, step: 1 }), {
  input: "angle",
})
```

### instruments.fader({ at, text, live, off, mark, meter, drag })

A fader on dark glass, 264 wide.

```bench nodes/dimmer
```

`at` is the place of the handle from 0 to 1, and `text` stands at the end. `mark` is a place with a mark of its own. `drag` says [what happens when somebody pulls](hands.md#pull). `live: true` is the look for a value that a cable sets, and `off: true` greys the text. `meter` is a function that can draw into the lower part, such as a level.

A `fader({})` is empty. It is a place for the next cable.

### instruments.faderTravel

How far the handle of a fader can go: 176.

### instruments.gauge(p, x, y, width, height, share, from)

Draws a small bar with a scale, filled from `from` to `share`.

`p` is the box of tools of a screen. It is upright when it is higher than wide.

## Keys

### instruments.springKeys(keys, { width, height })

One key or several, side by side, that spring back after a press.

```graph
words: Text text="Boil the water, Add the tea, Wait"
split: Split Text at=Mark mark=", "
recipe: nodes/recipe
words.text -> split.text
split.parts -> recipe.steps
```

```js nodes/recipe#display
```

Every key is a list of up to four things.

1. What it does. [Hands](hands.md) lists everything that a key can do.
2. What is written on it. In place of a text there can be a function that draws a sign. It gets the box of tools, the middle of the key as `x` and `y`, and the color.
3. `true` when it can't be pressed now. It is pale then.
4. `{ tone, down, joins }`. `tone` is `"white"`, `"gray"`, `"red"` or `"amber"`. `down: true` shows the key pressed in, for something that is on. `joins` is the same as for [`.onPress`](hands.md#onpress-action-joins).

```js
[ui.flip("runs"), "Run", false, { tone: "red", down: config.runs }]
```

### instruments.keyBed(keys, width, height)

The same keys as a [box](drawing.md), to lay them into a drawing of your own.

### instruments.key(key, width, height)

One single key as a box, without the bed around it.

### instruments.crossKey(press, width, height)

A small cross to take something away.

### instruments.sendLamp(control)

A lamp that lights up for a moment whenever the node sends something with [`drive`](files.md#drive-control-value) or tells about it with [`sent`](live.md#sent).

## Colors

```bench nodes/between share=0.5
```

### instruments.colorField(context, name, { width, height })

A field for a color, with its code beside it.

A click on the color opens a wheel to mix it. A click on the code lets one type, such as `#F80` or `#FF8800`. When the input takes [four numbers](types.md#color-channels), the wheel has a slider for the opacity too.

The field brings no port along, so it needs [`ui.ports`](faces.md#ui-ports-part-input-output-at).

### instruments.colorList(context, name)

One color field for every input of a [group](many-ports.md), with a cross at each and a line for the next.

### instruments.colorHex(color)

Turns a color into a text such as `"#ff8000"`, and gives `null` for everything that is no color.

It leaves the opacity out. [`gp.hex`](drawing.md#gp-hex-color) keeps it.

### instruments.readHex(text)

Turns a code that somebody typed into the numbers of a color.

It takes `#F80`, `#FF8800`, and both with the opacity at the end. It stops with a sentence when the text is no color.

### instruments.splitColor(color)

Takes a color apart into `hue`, `saturation` and `value`, each from 0 to 1.

### instruments.joinColor({ hue, saturation, value })

Puts such a color together again.

## Build a color wheel of your own

The field is enough for most nodes. These are the pieces that it is made of. `event` is always what an [action](hands.md) gets.

### instruments.colorPicker(color, drag, { alpha, code })

The wheel for a [popup](hands.md#open-name-build), with a slider for the brightness.

`drag` is a function that gives an action for each part: it gets `"wheel"`, `"value"` or `"opacity"`. With `alpha: true` there is a slider for the opacity. `code` is a part of your own that stands below.

### instruments.colorWheel(context, name, { color, code, action, type, wired })

A wheel that stays on the face, with the field for the code below.

- `color` has `hue`, `saturation` and `value`, and `code` is the same color in numbers.
- `action` is the name of the action for a pull. Its `data` is `"wheel"` or `"value"`.
- `type` is the name of the action for a typed code.
- `wired` says what comes over a cable, such as `{ hue: true }`. That can't be pulled.

### instruments.colorDial(color, wired, size)

Only the round part, for a color from `splitColor`.

### instruments.smallDial

The size for a round part of 112 pixels. Without it, a dial has 188.

### instruments.slider(share, ground, { width, off, wired, middle })

A slider for a share from 0 to 1, on any ground.

`ground(draw, x, y, width, height)` draws the ground.

### instruments.opacityFace(color, options)

The same slider for the opacity of a color.

### instruments.slid(event, value, { width, min, max, stops })

The new value after a pull on such a slider, or `null` when nothing changes.

### instruments.moveColor(color, event, part, way)

The new `hue`, `saturation` and `value` after a pull on the wheel, or `null` when nothing changes.

`part` is `"wheel"` or `"value"`. With a `way`, a hue from 0 to 1, the pull changes only the saturation.

### instruments.turnedColor(color, event, part, size)

The same for a color of numbers. `part` can also be `"opacity"`. `size` is the size of the round part, such as `instruments.smallDial`.

## Pictures

### instruments.picturePanel(picture, { note, width, height, sized, frame, under, paint, grips })

A screen that shows a picture, 266 wide and 154 high.

```graph
stripes: nodes/stripes
mirror: nodes/mirror
stripes.image -> mirror.image
```

```js nodes/mirror#display
```

It does what one would forget otherwise. Without a picture it shows a dash, or your `note`. When the picture could not be made, it shows why. Behind a transparent picture there is a checkerboard.

- `sized: true` writes the size of the picture below.
- `paint` is a function that draws on top, and `under` one that draws behind the picture.
- `frame` is a [`gp.fit`](drawing.md#gp-fit-size-room-rim-center) that says where the picture lies. With it, `paint` can draw at a point of the picture: `frame.at([0, 0])` is its middle.
- `grips` are [grips](hands.md#instruments-grip-place-action-data-size) to pull on.

With a `frame` and no picture, only the dash is there. `paint` and `grips` wait for the picture.

### instruments.extent(picture)

Writes the size of a picture as "320 × 180".

### instruments.complain(p, sentence, width, height)

Writes a sentence in red onto a screen, on as many lines as it needs.

### instruments.faultOf(picture)

Gives the sentence that says why a picture could not be made. Without a picture it is the sentence of the node itself.

### instruments.attempt(make)

Calls a function and gives back its result, or `{ fault }` when it stopped with a sentence.

## Any value

```graph
row: Number Series from=0 to=1 count=8
warmth: nodes/warmth
shelf: nodes/shelf
row.numbers -> warmth.warmth
warmth.color -> shelf.things
```

A node that takes [`any()`](types.md#any) can't know what comes. These can draw it nevertheless.

### instruments.tray(width, height, goods, kind, back, front)

Draws values as small things that lie on the ground: words and numbers on paper, colors and pictures as they are.

```js nodes/shelf#shelf
```

`goods` is a list of `{ value, x, y, width, height }`. `x` and `y` are the middle of the thing. `opacity` makes it pale, and `lift` says how high it is above the ground. `kind` is the [kind](types.md) of the values, `back` draws what is behind them, and `front` what is before them.

### instruments.caption(value, { letters, digits })

Writes any value in a few letters, such as "3 items", "True" or "1, 0.5, 0".

### instruments.legible(text)

Makes the signs visible that one can't see in a text: a new line is "↵", a tab "⇥".

### instruments.measure(text)

Tells how wide a text is when its letters have the size 1. Multiply it by the size of the letters.

It is good enough to find out whether words fit. It is not exact.

### instruments.numberText(value, { format, unit, places, digits })

Writes a number as a text: all its whole digits, then three decimals, or three digits after the zeros when it is small. With `digits` it takes at most that many, as on a small display.

`instruments.numberText(0.2, { format: "percentage" })` is "20 %". `format` is one of the ways of [`ui.number`](parts.md#ui-number-name-options), and without it the number is written plainly.

### instruments.clockText(seconds, places)

Writes seconds as "1:05", or as "1:05.3" with one place behind the point.

### instruments.chipWidth(list, kind)

Tells how wide such a piece of paper should be for these values: 52 for words, 34 for others.

### instruments.ripple({ voice })

Gives a wave for `p.wave` that always looks the same for the same [`voice`](sound.md#which-sound-is-which).

## Ruled paper

```bench nodes/graph-paper value=130
```

Paper with squares is good for showing how large something is. For that a square has to count a round number: 1, 2 or 5, or one of these with zeros. The two keys in the corner choose how much.

### instruments.ruling(chosen, need)

Finds out how much a square counts.

```js nodes/graph-paper#display
```

`chosen` is the wish, here the setting `square`. `need` is the least that a square has to count so that everything is on the paper. It gives back `square`, the round number to draw with, and `squares`, all round numbers that are large enough.

Type 2000 into the field. 20 for a square is too little now, and the paper takes 200.

### instruments.zoomBed(square, squares)

Two keys with magnifying glasses that make the squares count less or more.

They write into the setting `square`, so the node needs one with this name. The box is 54 wide and 28 high. `.left` and `.top` say where it lies.

### instruments.zoomKeys(square, squares)

The same two keys as a list, for [`springKeys`](#instruments-springkeys-keys-width-height).

### instruments.squares

All round numbers for a square, from 0.000001 to 5,000,000,000.

### instruments.markText(n)

Writes the number at a mark as short as possible: "20", "1.5k", "3M".

## Things that move

```bench nodes/barrier open=true
```

### instruments.travel(name, target, ms)

Lets a number go to its new place in a soft movement, in 300 milliseconds or in as many as you say.

```js nodes/barrier#barrier
```

`display` says where the arm is meant to be: at 0 or at 70 degrees. `travel` gives back where it is right now, and has the face drawn again until it is there. `name` tells one movement on the face from another.

The movement is only on the face. The output changes at once.

### instruments.glow(name, on, color, blur, strength)

Gives the `shadow` of something that shines, and lets it fade out slowly after it went off.

```js
draw.circle(x, y, 8, { fill: color, ...instruments.glow("lamp", on, color, 10, 0.5) });
```

## A piano

```node nodes/piano-key
```

### instruments.piano(width, keys, { ink, play, idle })

A piano with 88 keys. `keys` is a `Set` with the numbers of the keys that are lit.

The keys have the numbers of MIDI: 60 is the C in the middle, 69 the A with 440 hertz. `ink` is the color of the light. `play` is what a press does, and `idle: true` makes the piano pale.

### instruments.keyAt(x, y, width)

Tells which key is at a place on the piano.

```js nodes/piano-key#actions
```

### instruments.noteName(key)

Writes the name of a key, such as "A4" or "C♯3".

## A recorder

### instruments.recordKey(p, x, y, on, down)

Draws the large red key of the nodes Save and Tape. `on` is whether it records, and `down` whether it is pressed.

### instruments.recordSpot(x, y)

An invisible box over this key, for the press.

### instruments.reelFoot(p, { width, base, seconds, at })

Writes the place and the length of a recording into the lower corner of a screen.

## Ports and values

### instruments.sample(context, name)

Gives the value that an input has now: from the cable when there is one, else the one that is typed on the node.

For a setting it gives the setting.

### instruments.samples(context, names)

The same for several names at once. It gives an object with one value for every name.

### instruments.mount(part, inputs, outputs)

Puts several ports beside one part, each at its own height.

```js
instruments.mount(panel, { image: 40, mask: 120 }, { image: 80 })
```

The heights are measured from the top of the part. [`ui.ports`](faces.md#ui-ports-part-input-output-at) does the same for one input and one output.

### instruments.addInput(name)

The empty line for the next cable of a [port in any number](many-ports.md).

### instruments.jack

The least distance between two ports that stand below each other.

## Sheets to fill in

### instruments.ledger(edits, width, height, { strip, rules, paint })

A sheet of paper with cells to type into, like those of the nodes Table and Record.

It gives back functions: `cell(box, text, edit)` puts a cell with a text onto the sheet, `name` one for a name, `key(box, press)` a place to press, `put(element, x, y, width, height)` anything else. `whole` is the drawing for `ui.fixed`. `edits` names the setting and the [action](hands.md) for everything that is typed.

### instruments.inlay(name, value, { width, height, size })

A field for a number that can stand inside another drawing.

## Colors of the faces

```node nodes/palette
```

| Name | Where Gemma uses it |
| --- | --- |
| `instruments.ink` | what one can set by hand, on paper |
| `instruments.legend` | words on the metal |
| `instruments.odd` | a value on paper that doesn't fit |
| `instruments.paper`, `instruments.ivory` | paper, and bright words on glass |
| `instruments.mint` | what a cable brings or an output gives, on glass |
| `instruments.amber` | what one can pull or press |
| `instruments.red` | faults |
| `instruments.low`, `instruments.dim` | quiet words and lines on glass, and very quiet ones |
| `instruments.grid` | the net on a screen |
| `instruments.glass` | the glass itself |
| `instruments.axisInk`, `instruments.axisGlow` | three colors each for X, Y and Z, on paper and on glass |

### instruments.tint(color, share)

Makes a color lighter, or darker when `share` is below 0. 1 is white and -1 is black.
