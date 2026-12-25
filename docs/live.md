---
after: execute, memory
---

# Live connections

After this page you can write a node that stays connected to something outside Gemma, such as a server, a device or another program.

`execute` runs, gives something back, and is over. News from outside don't wait for that. For such a node there is `connect`.

## Hear something

```node nodes/doorbell
```

This node opens a small web page on your own computer. Whenever somebody opens `http://localhost:4000`, the number goes up.

```js nodes/doorbell#connect
```

### connect

A function that Gemma calls once, when the node is there. It opens a connection that stays open.

It gets one object. This node takes three things out of it: `config`, `emit` and `signal`. The function can be `async`.

### emit(values)

Puts new values on the outputs.

It can be called at any time and as often as needed. The values are on the cables with the next [tick](time.md#ticks). An output that is not named keeps its value. `emit(null)` empties all outputs.

When several values come within one tick, the newest one counts. There is one exception. When a button is pressed and let go so quickly, both arrive, one tick after the other, so that no press is lost.

### signal

Tells the node when the connection is over. Close here what was opened.

It is an [`AbortSignal`](https://developer.mozilla.org/en-US/docs/Web/API/AbortSignal), as many parts of JavaScript use it. A connection ends

- when the node is deleted or the project is closed,
- when the code of the node changes,
- when a setting changes that `connect` has read,
- when the project goes "To the start".

In the last three cases `connect` is called anew right away. Here only `config.port` was read, so only another port opens the page again.

## Tell something

```node nodes/notice-board value=12
```

This node works the other way round. It shows the number that comes in on a web page.

```js nodes/notice-board#connect
```

`connect` gives back a function. Gemma calls it at the beginning and whenever something at the inputs changes.

It gets three things. `inputs` holds the values at the inputs. `time` is the time of the project in seconds. `sequence` counts the calls, beginning with 0. When a list comes in, it is called once for every item that changed.

The function can be `async`. Then the next call waits until the last one is done. When much more comes in than the node can handle, Gemma stops it:

> This node could not keep up with its inputs and was stopped. Send it less, then go "To the start".

## Devices

Gemma can listen to some devices by itself: to the mouse, to keyboards, knobs and pads that speak MIDI, to game controllers, to the serial port, and to messages in the format OSC.

```node nodes/knob control="Knob 21 on Desk"
```

```js nodes/knob#connect
```

### watch(control, callback)

Calls the function with every new value of a control.

A control is written as a text.

| Control | Value |
| --- | --- |
| `"Pointer"` | a list: x and y from the middle of the window, whether the button is held, the width and the height of the window. In a web page, the scene takes the place of the window. |
| `"Scroll"` | in a web page, a list in pixels: how far the page has scrolled and how far it can, the height of the window, the top and the height of the section, the top and the height of the scene, how far below the window's edge it sticks, and its height when it sticks |
| `"Page area"` | in a web page, a list in pixels: the width and the height of the scene, x and y of its middle from the middle of the window, the width and the height of the window |
| `"Preferences"` | in a web page, a list: whether the visitor wants dark colors, and whether they want less motion |
| `"Page value warmth"` | in a web page, a list with the value that the page has set under this name |
| `"Knob 21 on Desk"` | a number from 0 to 1 |
| `"Endless knob 21 on Desk"` | `{ by: 0.01 }`, how far it was turned |
| `"Notes on Desk"` | a list of the notes that are held |
| `"Pitch bend on Desk"` | a number from -1 to 1 |
| `"Left stick sideways on Pad"` | a number from -1 to 1 |
| `"/value on port 8000"` | what the OSC message says |
| `"Line at 9600 on /dev/ttyUSB0"` | the last line from the serial port |

Nobody has to type this. A key with [`ui.learn("control")`](hands.md#ui-learn-name-part-device) writes it into the setting: press the key, then move the knob on the device.

The function gets the values that are on the outputs now as its second argument. A node for an endless knob can add to them. `watch` gives back a function that ends the watching. When the device is not there, the node says so by itself.

## When nothing has arrived yet

```js nodes/knob#execute
```

A node can have `connect` and `execute`. Then `emit` does not reach the cables. `execute` runs and decides.

### arrived

The last values that `emit` gave, or `null` as long as there were none.

Here the output is 0 until somebody turns the knob. Without `execute` it would be empty.

## When something goes wrong

### complain(words)

Shows a sentence on the node while the connection stays open. `complain(null)` takes it away.

```js
socket.onclose = () => complain("The server does not answer");
socket.onopen = () => complain(null);
```

An error that is thrown in `connect`, or in the function that it gives back, ends the connection. The same happens when `emit` gets a value that does not fit the output. The node shows the sentence. Gemma tries again when something changes on it, or when the project goes "To the start".

### sent()

Lets the little lamp on the face blink, to show that something went out. The face has such a lamp when it uses `instruments.sendLamp`.

## What it can't have

A node with `connect` goes without [`remembers`](memory.md#remembers), [`everyTick`](memory.md#everytick) and [`delay`](memory.md#delay), and its `execute` can't be `async`. What it has to remember stands in a variable inside `connect`, like `rings` in the first example.

## In a film

What comes live can't be repeated. So a node with `connect` and outputs stops a [film](films.md) that needs it. Gemma says "Live input cannot be saved. Connect a fixed value instead". The node Tape records live values, so that a film can use them.

A knob is another case. It stands somewhere, also when nobody turns it.

### inFilm

Says that a node with `connect` works in a film as well.

```js nodes/knob#inFilm
```

It goes together with `execute`. A film doesn't call `connect`. It only runs `execute`, and `arrived` stays the same from the first picture to the last.

When the film is saved in the editor, `arrived` is what came last there. So the knob stands in the film where somebody left it. [`gemma export`](command-line.md#save-a-film) knows nothing of that. There `arrived` is `null`.

`inFilm` can also be a function. It gets the settings and says yes or no. The node Serial allows a film only while no device is chosen:

```js
inFilm: ({ config }) => !config.device,
```
