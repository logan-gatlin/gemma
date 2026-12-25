# Make a node

After this page you can write a node of your own, see it in Gemma, and change it while it runs.

A node is one JavaScript file. Gemma draws it as a plate with a face. Values come in through the ports on its left side and go out through the ports on its right side.

The node of this page is called Breath. It gives a number that rises and falls like a breath.

```node nodes/breath pace=12
```

You build it in eight steps, and every step changes one thing.

## Where the file lies

A project is a folder. The file `workspace.json` in it says which nodes there are and how the cables run. The files of your own nodes lie in the folder `nodes`.

```project projects/first
```

One file in `nodes` is one node. The name of the file is how the project remembers the node, so `nodes/breath.js` is the node `breath`.

## Open the code window

1. Start Gemma and click "New project".
2. Click the empty canvas with the right mouse button. A menu opens around the pointer. Click "New node" in its middle, or press Tab instead. The library opens and shows every node there is.
3. Click an empty spot of the library with the right mouse button, and click "New node" again.

The code window opens with a small node in it. Delete all of its text. You start from nothing.

## Give it a name

```step steps/breath-1
```

The file gives one object to Gemma with `export default`. This object is the node. `name` is its title.

Click "Create node", or press Ctrl+S. Gemma makes the file `nodes/breath.js` from the name. The library now has a part called "Project", and Breath stands in it.

Click "Place" to put the node on the canvas.

## Give a value out

```step steps/breath-2
```

`outputs` lists what comes out of the node. The port is called `level`, and `number()` says that it gives a number.

`execute` is the function that does the work. It gives back one value for every output. For now that value is always 0.5.

The node got a port on its right side. Pull a cable out of it to use the number in another node.

```step steps/breath-3
```

`display` makes the face of the node: what one sees and touches. It gives back a list, and the parts of the list stand below each other.

`ui.readout` shows a text or a number that nobody can change. `{ output: "level" }` names the port, and the line shows its newest value.

## Let it move

```step steps/breath-4
```

Now `execute` asks for the time. `now()` gives the seconds since the project began to run.

The cosine turns the minutes into a wave that goes from 0 up to 1 and back again, 12 times a minute.

Gemma notices that this node reads the time. It runs the node again on every [tick](time.md#ticks), and that is 120 times a second. A node that reads no time runs only when something changes.

## Take a value in

```step steps/breath-5
```

`inputs` lists what goes into the node. `input(number(), 12)` is a port for a number that holds 12 until somebody changes it.

`execute` gets the value as `inputs.pace`. It is `null` when a cable is plugged in but brings nothing. Then this node gives back `null` too, which means: nothing on every output.

`ui.number("pace")` puts a field for the input on the face. Pull on the number to change it, or click it and type. Plug a cable into the port, and the field shows what the cable brings.

## Add a setting

```step steps/breath-6
```

`config` holds the settings. A setting is a value that belongs to the node. It has no port, and it is saved with the project.

`validate` says which values are allowed. `choice("Calm", "Steady")` allows only these two.

`ui.select` puts the choice on the face. `execute` gets the setting as `config.way` and looks up the matching wave in `ways`.

## Draw a face

```step steps/breath-7 at=1.5
```

The readout is gone. In its place there is [a dark screen](at:lamp) with a light in it.

`instruments.screen` makes the screen, 120 units high. It calls your function with everything that is needed to draw on it. Here that is `draw`, `note`, and the size as `width` and `height`.

Two circles make the light. Their size comes from the level. While there is no level, `note` writes a dash.

`ui.ports` puts the port next to the part that it belongs to. So the port `level` stays beside the screen.

```step steps/breath-8 at=1.5
```

`instruments.encoder` is a knob with a number beside it. Drag the knob to turn it. It goes from 0 to 60 breaths a minute.

A control in Gemma has two looks. Ink on paper means that you can set it by hand. Mint light on dark glass means that a cable sets it. The knob changes its look by itself.

## Tell others what it does

```bench nodes/breath pace=12
```

The finished node says what it is. `description` and `tags` help to find it in the library. `icon` and `accent` are its sign and its color.

An input and an output can carry a sentence too. It shows when the pointer rests on the port.

You can change this code here on the page. Try another color in `lamp`, or another number in `min` and `max`.

## Change it while it runs

Click the node with the right mouse button and click "Edit code". The code window opens with the file.

You can also open `nodes/breath.js` in any other editor. Gemma follows the file. When you save it there, the node on the canvas changes a moment later. The values of its inputs and settings stay.

When the new code has a fault, the node gets a red edge and a mark with a "!" at its top right corner. Click the mark to read what is wrong. The place in the file stands under the sentence, and a click on it opens the code there.

When Gemma can't read the file at all, for example because a bracket is missing, the node keeps the last code that worked. A mark with a "?" says so.
