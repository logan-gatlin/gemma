# Web pages

An exported scene runs inside a `<gemma-scene>` element. Use `page:` addresses to exchange values with the page.

```js
import { number, read, write } from "@gemma/core";

export default {
  name: "Page level",
  outputs: { percent: number() },
  execute() {
    const level = read("page:warmth");
    const percent = typeof level === "number" ? level * 100 : null;
    write("page:percent", percent);
    return { percent };
  },
};
```

Add Page level to a project that shows a picture. You can leave Percent unconnected. The node also sends its value to the page.

## Send and receive

In page code, let `scene` be the running element, for example `document.querySelector("gemma-scene")`.

### scene.set(name, value)

Supply a value to a node. Call `scene.set("warmth", 0.8)` on the page and the node above reads 0.8 at `page:warmth`.

### scene.get(name)

Read what the node has written. After the node processes the change, `scene.get("percent")` gives 80.

## What the export keeps

Gemma makes a trial run to decide which nodes to include. It keeps the picture you chose, the following nodes and everything that feeds them.

- Any node that calls `write` with a `page:` or `sound:` address during the trial. Even a call with `null` counts. Page level writes `null` to `page:percent` until the page sets `warmth`.
- Any node with a [sound output setting](#play-sound-on-cue) that has an address, even if the node stays silent during the trial.

Gemma leaves out the rest. Reading a `page:` value alone doesn’t put a node in the export. If a node of your own has no outputs and gets left out, the export tells you. Check these messages if a node runs only after a visitor does something.

If the project reads [stored results](files.md#keep), choose which ones go with the page under “Kept” in the export window.

## Device warnings

An exported scene can read `mouse:`, `key:` and `page:` addresses. For each node the page keeps, the export lists any inputs it tried to read during the trial that the page can’t use.

Look for warnings about sound and MIDI inputs, cameras, gamepads, serial ports, screen and window capture, UDP and WebSockets (`ws:` or `wss:`).

## Play sound

In a project that shows a picture, connect [Test tone](sound.md) to Speaker. Export the scene, serve the page over HTTPS and click anywhere on it. You should hear the tone through the browser’s usual output. If you chose a particular device on Speaker, Gemma tells you about the change at export.

The scene runs silently until the visitor clicks or presses a key on the page. Sound stops when the page is hidden or the scene scrolls completely out of view. It resumes when the scene is visible again.

To play a recording, choose a file on the Sound node and connect its Sound output to Speaker. Gemma includes the original file. The page loads the code to decode it when it reads the file. A server that supports HTTP range requests lets the page fetch part of a long recording and start playing before the whole file arrives.

If the node needs a microphone, the export says “A web page can't use a sound input on this computer.” Sound Input, `read("sound:")` and `read("sound:Desk")` all give `null` on the page. Gemma never asks the visitor for microphone access. Use a recording instead.

## Play sound on cue

Suppose a switch on the page turns a tone on and off. During the trial the switch stays off, so this node never calls `write`. The `device` setting gives Gemma a sound output address and keeps the node in the export. An empty setting wouldn’t do that.

```js
import { address, delta, read, setting, sound, write } from "@gemma/core";

export default {
  name: "On cue",
  settings: { device: setting(address("sound:", { save: true }), "sound:") },
  inputs: { audio: sound() },
  execute({ device, audio }) {
    if (!device || !read("page:listen") || audio === null) return;
    delta();
    write(device + "?append", audio);
  },
};
```

Connect Tone to Audio and disconnect Speaker. In the page’s click handler, call `scene.set("listen", true)` to hear the tone. Call `scene.set("listen", false)` to silence it. The source keeps running while the switch is off.

## Follow the visitor

Gemma reserves three names. Use [`read`](files.md#read) with the exact capitalization shown. Distances are in pixels.

| Address | What you get |
| --- | --- |
| `page:Area` | Scene `width` and `height`, `windowWidth` and `windowHeight`, and offsets `x` and `y` from the center of the window to the center of the scene. |
| `page:Scroll` | Current scroll `at`, maximum `end`, `windowHeight`, section position and height `sectionTop` and `sectionHeight`, scene `top` and `height`, and `stick` and `stickHeight` for a scene that sticks while scrolling. |
| `page:Preferences` | `dark` for a preference for dark colors and `calm` for reduced motion. |

Use [`read("mouse:")`](devices.md#mouse-keyboard-and-gamepad) for a position measured from the center of the scene. A finger on the scene puts `"Left"` in `buttons`, so Drag point also follows a touch.

Use [`read("key:")`](devices.md#mouse-keyboard-and-gamepad) for the keys the visitor holds down. It works while the page has the focus. When the visitor leaves the page, no key stays held. The scene doesn’t get what a visitor types into a text field, and keys still do what they normally do in the browser.
