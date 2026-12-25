---
after: faces, drawing
---

# Hands

After this page you can make faces that answer a hand: keys to press, handles to pull, words to type, and small popups that open.

The ready [parts](parts.md) and the [instruments](instruments.md) do all this by themselves. This page is for your own drawings, and for the places where a part should do more than it does.

## Press

```step steps/pad-1
```

`.onPress(ui.action("put"))` makes the drawing answer a press. The press calls the function `put`, which stands in the field `actions` of the node.

`x` and `y` are the place of the pointer in the drawing. [`gp.view`](drawing.md#gp-view-room-scale-center) knows which place in the drawing belongs to which two numbers. `view.at` puts the ball where the numbers say, and `view.from` goes the other way.

`put` gives the two numbers back under the name `place`. This is the value that changes.

Press anywhere in the field, and the ball jumps there.

## Pull

```step steps/pad-2
```

`.onDrag` in place of `.onPress`, and the function runs again and again while somebody pulls.

`dx` and `dy` say how far the pointer has come since the pull began. `start` holds the settings as they were at that moment. The ball no longer jumps to the pointer. It moves as far as the hand does. `view.scale` is how many pixels a 1 is long.

Pull far enough, and the ball leaves the field.

## Round numbers and an end

```step steps/pad-3
```

`moved` adds the way of the hand to a number. It keeps between `min` and `max`, and it gives round numbers: a hand can't set 0.4117647.

At a number in `stops` the ball holds for a moment. Here it is easy to find the middle again.

## When a cable is plugged in

```step steps/pad-4
```

With a cable in the input the hand can do nothing. `.onDrag(false)` turns the pull off, and the pointer becomes a sign for "not here". `bead` draws its ball open when the fourth thing it gets is `true`.

```bench nodes/pad
```

## When something else moves it too

```graph
wave: Oscillator rate=0.2
boat: nodes/boat
wave.value -> boat.stream
```

Pull the boat. It goes with your pointer, although the stream carries it on.

```js nodes/boat#row
```

The boat is at `place` plus `stream`. `inputs` holds the values as they were when the pull began, just as `start` does for the settings. So `start.place + inputs.stream` is where you took the boat, and `moved` adds the way of the hand.

[`now()`](#actions) gives the inputs as they are at this moment. The action subtracts the stream of this moment, and what is left is the new `place`.

## Everything about an action

### actions

The functions that change settings when somebody presses, pulls or types.

Each one gets one object and gives back the settings that change, as `{ place: [0, 1] }`. `{}` changes nothing. An input with a value of its own counts as a setting too. When a cable is plugged into it, what an action says about it is passed over.

A setting that the action named earlier in the same pull, and doesn't name any more, goes back to where it was. So an action can say at every moment what follows from the whole pull.

New values go through the [rules of the settings](settings.md#validate). An action that can't do what is asked stops with a sentence, `throw "The table is full."`, and Gemma shows it.

One pull is one step for "Undo", however long it is.

| Name | What it is |
| --- | --- |
| `x`, `y` | where the pointer is in the drawing |
| `dx`, `dy` | how far it has come since the pull began |
| `from` | where it was when the pull began, as `{ x, y }` |
| `config` | the settings as they are now |
| `start` | the settings as they were when the pull began |
| `inputs` | the values on the inputs as they were when the pull began, also those that come over a cable |
| [`now`](#when-something-else-moves-it-too) | a function that gives these values as they are at this moment |
| `connected` | the names of the inputs with a cable |
| `names` | the names of the inputs in every [group](many-ports.md#names) |
| `data` | what [`ui.action`](#ui-action-name-data) was given |
| `text` | what was typed |
| `value` | the number that was typed or pulled in a [number field](#give-a-field-an-action-of-its-own) |
| `shift` | whether the Shift key is held |
| `gesture` | `"press"`, `"drag"`, `"type"` or `"paste"` |

It also gets four functions that calculate with the way of the hand: `moved`, `settled`, `turned` and `taken`.

### moved(number, way, share, { min, max, stops })

Gives the number that a pull makes out of a number.

`way` is the way of the hand, usually `dx` or `-dy`. `share` is how much one pixel counts. `share` can also be a function that gets the way and gives the new number, for a scale whose steps are not all alike.

`stops` is a list of numbers at which the pull holds. A single number means all its multiples: `stops: 15` holds at 0, 15, 30 and so on.

### settled(number, share, stops)

Rounds a number to what the hand can set when one pixel counts `share`.

`moved` does this by itself. `settled` is for a number that you have calculated on your own.

### turned(degrees, near)

Rounds an angle, holds at every 45 degrees, and picks the turn that is nearest to `near`.

With it a handle that goes around a middle can be turned past 360 degrees: 350 is followed by 370, not by 10.

### taken(place, reach)

Says where a handle at `place` is now.

Somebody who takes the handle itself moves it by the way of the hand, and gets `null` as long as nothing has moved. Somebody who presses farther away than `reach` gets the handle right at the pointer.

## A finer hand

A pull gets finer the farther the pointer leaves the part. Beyond 40 pixels one pixel counts a half, beyond 80 a fifth, and it goes down to a hundredth. With the Shift key it counts a tenth everywhere.

`dx`, `dy`, `x` and `y` have this in them already. An action has to do nothing for it.

For drawing with the pointer this is wrong, because the line has to stay under it. `.onDrag(action, { follows: true })` lets the values follow the pointer exactly.

### .onPress(action, { joins })

Runs an action when somebody presses an element.

It runs when the button goes down. An element can be pressed, pulled or typed into, but only one of the three. Instead of an action one can write `false`, and the element is off.

Every press is one step for "Undo". With `joins: 2`, presses on the same element are one step together, as long as the next one comes within two seconds. The key of the node Tempo has this, because nobody wants to undo a rhythm beat by beat.

### .onDrag(action, { follows })

Runs an action again and again while somebody pulls on an element.

### .onRightPress(action)

Runs an action when somebody presses an element with the right mouse button.

It only takes a [`ui.action`](#ui-action-name-data).

### ui.action(name, data)

Runs a function of [`actions`](#actions).

`data` can be anything that the function has to know, such as which one of ten handles it is. It arrives as `data`.

### instruments.grip(place, action, data, size)

Makes a round spot around `place` that can be pulled.

It shows itself only when the pointer is over it. `action` is the name of the function in `actions`, and `data` is handed to it. `size` is 24, or `[width, height]` for a spot with corners. Several grips lie over one drawing with `.children(…)`. With `false` as the action the spot is off. Without an action it only lights up, and the pull goes to what lies beneath it.

## Keys that need no function

For the most usual things there is an action already made. They all name the setting that they change.

```bench nodes/three-keys
```

Hold the first key, and "Down" is on for as long.

### ui.set(name, value)

Sets a setting to a value.

When several keys that set the same setting lie side by side, one can press the first and pull over the others.

### ui.step(name, values, by, from)

Sets a setting to the next number in a list.

`values` are the numbers, the smallest first. `by` is 1 for the next larger one and -1 for the next smaller one. At the end of the list nothing happens. When the setting holds a number that is not in the list, `from` says where to begin.

```js
ui.step("size", [8, 16, 32, 64], 1, 16)
```

### ui.hold(name)

Sets a setting to `true` while the key is held down, and to `false` after it.

### ui.flip(name)

Turns `true` into `false`, and `false` into `true`.

## Pulls that need no function

```bench nodes/three-pulls
```

```js nodes/three-pulls#display
```

Pull in the first field and the bar ends at your pointer. Pull the second one to the side or up. Pull the third one up and then down.

### ui.slide(name, { min, max, step })

Sets a number by the place of the pointer: `min` at the left edge, `max` at the right one.

Without anything else it goes from 0 to 1.

### ui.scrub(name, { step, min, max, unit })

Makes a number larger when somebody pulls to the right or up, and smaller when they pull to the left or down.

Every pixel is one `step`, and a step is 0.1 when you don't say it.

### ui.flick(name)

Sets a setting to `true` when it is pulled up, and to `false` when it is pulled down.

## Type where it stands

```bench nodes/name-plate
```

Press the name and type. There is no field for it. The words on the plate are the field.

```js nodes/name-plate#plate
```

### .edit(name, { path, text, action, below, unit, min, max, step, format })

Makes a text of the drawing a place to type a setting.

The setting decides whether a number or a text can be typed. A number can also be pulled to the side. `unit`, `min`, `max`, `step` and `format` are the same as for [`ui.number`](parts.md#ui-number-name-options).

- `path` leads to one part of a setting: `["rows", 2]` is `rows[2]`.
- `text` is what stands there when the typing begins, if it is something else than the setting.
- `action` is a function in `actions` that gets what was typed as `text`. With `unit`, `min`, `max` or another rule for numbers it gets the number as `value` too.
- `below` is a path too. It leads to the part that is typed next after Enter.

## Give a field an action of its own

```bench nodes/wheel
```

The wheel has one setting, its radius. The second field shows the diameter, and one can type or pull there as well.

```js nodes/wheel#display
```

```js nodes/wheel#actions
```

`from` is the number that the field shows in place of the setting. `action` is the function that gets the new number as `value`. `ui.vector` and `ui.select` take `from` and `action` too.

## Open a popup

```bench nodes/crayon
```

Press the color. A popup with eight crayons opens, and it stays open until you press somewhere else or press Escape.

```js nodes/crayon#display
```

### open(name, build)

Gives an action that opens a small popup beside the thing that was pressed.

`open` is one of the things that `display` gets. `build` is a function that gives back the popup, a part such as `ui.fixed`. It runs only while the popup is open. A node can have several popups, each with its own name.

```js nodes/crayon#choice
```

## Begin with the value of an input

```bench nodes/beat-length
```

Pull a cable out of an input, let go, and choose a node in the library. The new node begins with the value that the input held, so nothing changes at first.

Gemma does this by itself when the node has a setting with the same name as its output, or as the input that it feeds. This node has only a tempo and gives a time. So it says how one follows from the other:

```js nodes/beat-length#actions
```

In front of an input that held 0.5 seconds, the tempo becomes 120.

### take

The action that sets a new node so that it gives the value of the input for which it was chosen.

It gets this value as `value` and gives back settings, like every action. It runs only when Gemma has found no place for the value. A [variant](order.md#variants) keeps the settings that it brings along.

## Keep the scale still

```bench nodes/long-bar
```

This scale is as long as the number needs. Pull the ball beyond 10, and the scale goes to 20. Pull it back without letting go. The scale stays at 20, because a ball on a scale that changes under it can't be steered. When you let go, it becomes 10 again.

```js nodes/long-bar#display
```

### keep(view, fits)

Keeps a scale as it was while somebody pulls on the node.

`keep` is one of the things that `display` gets. Give it the scale that would be right now. As long as nobody pulls, you get just this back. During a pull you get the former one, unless `fits` says `false` about it. The scale can be a number, a list or an object. A node can keep one of them.

## Show that something can be touched

The pointer becomes a pointing hand over something that can be pressed, and an open hand over something that can be pulled. A setting with a cable shows the sign for "not here" by itself when `ui.set`, `ui.flip` or another ready action belongs to it. With a [`ui.action`](#ui-action-name-data) you say it yourself, as the pad does.

| Method | What it does |
| --- | --- |
| `.hover(look)` | another look while the pointer is over it |
| `.active(look)` | another look while it is pressed |
| `.cursor(name)` | another pointer: `"pointer"`, `"crosshair"`, `"grab"`, `"grabbing"`, `"text"`, `"ew-resize"` or `"ns-resize"` |
| `.locked()` | shows that the hand can do nothing here |
| `.armed(look)` | another look while the node waits for a [control to be learned](#ui-learn-name-part-device) |
| `.sent(look, control)` | another look for a moment, when the node has sent something to this control |

A look is a function that gets an empty box and gives it the [methods](drawing.md#look) that should count for as long.

```js
.hover(look => look.border(2, "#ffffff"))
```

With this, the crayons [in the popup](#open-a-popup) get a white edge while the pointer is over them. A look can change how the box looks, how large it is and where it stands. It can't have a `.child` or an action.

## Files, devices and windows

These actions open a list or a window of the computer. What one chooses there is written into the setting, which has to be a text.

### ui.file(name, { filters })

Opens the window in which one chooses a file.

`filters` says which files it shows, each group with a name: `[["Images", ["png", "jpg"]]]`. Gemma knows the usual endings as [`endings`](files.md#endings). A file in the folder of the project is written without the way to this folder, so that the project can be moved.

### ui.folder(name)

Opens the window in which one chooses a folder.

### ui.target(name, endings)

Opens the window in which one says where a new file goes.

`endings` are the kinds of files that can be made, such as `["png", "jpg"]`. The first one is taken when nobody types another.

### ui.device(name, kind)

Opens a list of the devices that are plugged in.

`kind` is `"sound"`, `"microphone"`, `"camera"`, `"midi"` or `"serial"`. Without it the list has the loudspeakers.

### ui.learn(name, { part, device })

Waits until somebody moves something on a device, and writes down what it was.

The text it writes is a control as [`watch`](live.md#watch-control-callback) takes it, such as `Knob 21 on Desk`. With `part` it listens only to controls that begin with this word, such as `"Notes"`. With `device` it listens only to this one, and writes the control without the device. Escape ends the waiting, and so does a press somewhere else.

### ui.window(name, monitor)

Opens the window of the node on a monitor, or closes it.

### ui.again()

Runs an [`async execute`](background.md) once more, although nothing has changed.

### ui.remove(input)

Takes away one row of a [list of inputs](many-ports.md).

### ui.sign(name, { top })

The sign with a channel, as Transmitter and Receiver have it.

A press on it opens the list of the [channels](order.md#channels). The setting is called `transmits` or `receives`. The sign is laid on a drawing with `.child`, and [the node Lamp](order.md#a-node-of-your-own-on-a-channel) shows how.
