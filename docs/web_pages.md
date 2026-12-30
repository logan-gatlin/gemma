# Web pages

An exported scene runs inside a `<gemma-scene>` element.
The element’s `set` and `get` methods exchange values with nodes through `page:` addresses.

```ts
import { read, write } from "@gemma/core";

type Result = { percent: number | null };

export default class PageLevel {
  static meta = { name: "Page level" };
  execute(): Result[] {
    const level = read("page:warmth");
    const percent = typeof level === "number" ? level * 100 : null;
    write("page:percent", percent);
    return [{ percent }];
  }
}
```

Page level reads a fraction at `page:warmth` and writes a percentage to `page:percent`.
Its Percent output can remain disconnected.
Until the page supplies a number, the node writes `null`.

## Scene methods

In page code, `scene` refers to the running element, for example `document.querySelector("gemma-scene")`.

### scene.set(name, value)

Supplies a value to the scene.
After `scene.set("warmth", 0.8)`, the node reads 0.8 from `page:warmth`.

### scene.get(name)

Returns the value written by the scene.
Once Page level has processed the change, `scene.get("percent")` returns 80.

## What the export keeps

A trial run determines which nodes the page needs.
The export includes the selected picture, the following nodes, and everything that feeds them.

- A node that calls `write` with a `page:` or `sound:` address during the trial.
  Even a write of `null` counts.
- A node with a [sound destination](#conditional-audio) that contains an address, even if the node stays silent during the trial.

Reading a `page:` value alone does not qualify a node for inclusion.
The export reports omitted custom nodes with no outputs.
This can affect nodes that first act in response to a visitor.

The export leaves out a field’s saved value when a cable supplies that input.
On the page, the input record gets the value from the cable and the field starts at its initial value.
Other saved values travel with the node, even if the trial never reads them.

“Kept” in the export window controls which results from [`keep`](io.md#keep) travel with the page.

## Device warnings

An exported scene supports `mouse:`, `key:`, and `page:` for live input.
For each included node, the export lists unsupported inputs read during the trial.

These include sound and MIDI inputs, cameras, gamepads, serial ports, screen and window capture, UDP, and WebSockets (`ws:` and `wss:`).

## Audio playback

Web audio requires a secure context such as an HTTPS page.
Speaker uses the browser’s usual audio output.
If the project specifies a particular device, Gemma reports the change at export.
The scene is silent until a visitor clicks or presses a key on the page.
Playback pauses while the page is hidden or the scene is completely out of view and resumes when visible again.

The Sound node plays recordings from their original files.
The page loads the decoder when it reads the file.
A server with HTTP range support allows playback of part of a long recording before the whole file arrives.

A page has no microphone input.
Sound Input, `read("sound:")`, and `read("sound:Desk")` all return `null`.
Gemma reports the unsupported input at export and never asks the visitor for microphone access.

## Conditional audio

A node that plays only on request can remain silent throughout the export trial.
The `device` input in On cue declares a sound destination, so the node stays in the export even when `page:listen` is unset.
An empty address would not have this effect.

```ts
import { delta, read, write, type Address, type Sound } from "@gemma/core";

type Row = { device: Address<"sound:", "save"> | null; audio: Sound | null };

export default class OnCue {
  static meta = { name: "On cue" };
  device = "sound:";
  execute(given: readonly Row[]) {
    if (!read("page:listen")) return [];
    for (const { device, audio } of given) {
      if (!device || audio === null) continue;
      delta();
      write(device + "?append", audio);
    }
    return [];
  }
}
```

`scene.set("listen", true)` enables speaker writes and `scene.set("listen", false)` silences them.
The audio source continues running in either state.

## Page state

Gemma reserves three case-sensitive names for page state.
[`read`](io.md#read) returns distances in pixels.

| Address | Value |
| --- | --- |
| `page:Area` | Scene `width` and `height`, `windowWidth` and `windowHeight`, and offsets `x` and `y` from the window center to the scene center. |
| `page:Scroll` | Current scroll `at`, maximum `end`, `windowHeight`, section position and height `sectionTop` and `sectionHeight`, scene `top` and `height`, and `stick` and `stickHeight` for a scene that sticks while scrolling. |
| `page:Preferences` | `dark` for a preference for dark colors and `calm` for reduced motion. |

[`read("mouse:")`](io.md#mouse-keyboard-and-gamepad) measures the pointer position from the scene center.
A touch on the scene puts `"Left"` in `buttons`.

[`read("key:")`](io.md#mouse-keyboard-and-gamepad) reports held keys while the page has focus.
Losing focus clears the list.
Text field input stays private to the field, and keys retain their usual browser behavior.
