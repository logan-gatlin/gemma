# Web pages

Use `page:` addresses to exchange values between a web page and the project running in its `<gemma-scene>` element.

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

An exported web page can’t play [sound](sound.md) or read sound files. To hear the project, run it in the editor or export a program.

## Send and receive

In page code, let `scene` be the running element, for example `document.querySelector("gemma-scene")`.

### scene.set(name, value)

Supply a value to a node. Call `scene.set("warmth", 0.8)` on the page and the node above reads 0.8 at `page:warmth`.

### scene.get(name)

Read what the node has written. After the node processes the change, `scene.get("percent")` gives 80.

## Follow the visitor

Gemma reserves three names. Use [`read`](files.md#read) with the exact capitalization shown. Distances are in pixels.

| Address | What you get |
| --- | --- |
| `page:Area` | Scene `width` and `height`, `windowWidth` and `windowHeight`, and offsets `x` and `y` from the center of the window to the center of the scene. |
| `page:Scroll` | Current scroll `at`, maximum `end`, `windowHeight`, section position and height `sectionTop` and `sectionHeight`, scene `top` and `height`, and `stick` and `stickHeight` for a scene that sticks while scrolling. |
| `page:Preferences` | `dark` for a preference for dark colors and `calm` for reduced motion. |

Use [`read("mouse:")`](devices.md#mouse-keyboard-and-gamepad) for a position measured from the center of the scene. A finger on the scene puts `"Left"` in `buttons`, so Drag point also follows a touch.
