# Devices

Read a device by its address and write to a destination while the project plays.

```js
import { address, read, setting, texture } from "@gemma/core";

export default {
  name: "Live camera",
  settings: { source: setting(address("camera:")) },
  outputs: { image: texture() },
  execute({ source }) {
    return source ? { image: read(source) } : null;
  },
};
```

Pick a camera. The newest [texture](textures.md) appears on Image. Like any [read](files.md#read), the first result may be `null`. For devices that send messages, you get what arrived since the last tick.

For a project you’ll export to the web, check [which inputs the page can use](web.md#device-warnings).

## Picture and sound

| Address | Read | Write |
| --- | --- | --- |
| `sound:` or `sound:Desk` | [Sound](sound.md) from a microphone | Sound for a speaker |
| `camera:Desk` | Latest texture | A texture for other programs to see as a camera |
| `screen:Left` | Latest texture of the monitor | Cover the monitor with a texture. |
| `window:Notes` | Latest texture of the window | Read only. |
| `screen:` | A list of monitors with `name`, `x`, `y`, `width` and `height` | |

In the editor or an exported program, use Sound Input to listen to the default microphone, or call `read("sound:")`. It gives `null` until sound arrives, then a [stereo block](sound.md#count-samples) at 48,000 frames per second. Two readers on the same clock get the same block in a tick.

For a device picker, use `setting(address("sound:"), "sound:")` for input. For output, use `setting(address("sound:", { save: true }), "sound:")` and [append each block](sound.md#play-each-block-once). Choose `"sound:"` to follow the system default. If a device chosen by name goes away, reading it raises a fault and writing to it gives `false`.

On a [web page](web.md#play-sound), Gemma uses the browser’s output and takes no microphone input.

```js
import { address, boolean, setting, texture, write } from "@gemma/core";

export default {
  name: "Projector",
  settings: { target: setting(address("screen:", { save: true })) },
  inputs: { image: texture() },
  outputs: { open: boolean() },
  execute({ target, image }, last) {
    if (last.target && last.target !== target) write(last.target, null);
    return { open: target ? write(target, image) : false };
  },
};
```

The node closes its previous monitor when you choose another. Press Escape to close a monitor until its address changes. For a monitor the result of `write` tells you whether it is open.

## Messages

| Address | Read | Write |
| --- | --- | --- |
| `midi:Desk` | MIDI messages, each a `Uint8Array` | One message or a list |
| `serial:/dev/ttyUSB0?9600` | Bytes at the given speed | Bytes or text |
| `wss://…` | WebSocket messages | One message or a list |
| `udp:8000` | Packets, each a `Uint8Array` | |
| `udp:10.0.0.7:6454` | | One packet or a list |

Use [append](files.md#replace-or-append) for repeated sends, for example `write("serial:/dev/ttyUSB0?9600&append", line)`. A message already sent stays sent. To release a held note, send the release in [`finally`](async.md#cleanup) as in [Hold middle C](async.md#several-answers). Gemma releases all notes when the project stops.

If a note controls a sound, see [when it takes effect](sound.md#when-a-change-takes-effect) during Play and in a film.

## Web server

Put `vote.html` in the project. While the project plays, `read("server:8080?vote.html")` serves it on port 8080 on the local network. Use `read("server:127.0.0.1:8080?vote.html")` for this computer alone, or give the IPv4 address of one of its networks to serve just there.

The first read can give `null`. When the server is ready you get `{ link, visitors }`. Open `link` in a browser or connect it to QR Code. Each browser tab is a visitor with an `id`, the last `value` it sent and a list `sent` of everything it sent since your last read, in order, including repeats. Reloading the tab keeps its number and clears its value.

If more than 1,024 messages arrive on the port between your reads, Gemma drops the oldest and tells you on the card.

```js
import { address, number, read, setting, string, write } from "@gemma/core";

export default {
  name: "Vote",
  settings: { page: setting(address(".html")) },
  outputs: { link: string(), yes: number() },
  execute({ page }) {
    if (!page) return null;
    const server = read(`server:8080?${page}`);
    if (!server) return null;
    const yes = server.visitors.filter(visitor => visitor.value === "yes").length;
    write("server:8080", yes);
    return { link: server.link, yes };
  },
};
```

Choose `vote.html` for Page. In it, load `/gemma.js` to send and receive values. The visitor’s number is `gemma.id` while connected.

```text
<script src="/gemma.js"></script>
<button onclick="gemma.send('yes')">Yes</button>
<button onclick="gemma.send('no')">No</button>
<output></output>
<script>
  gemma.onmessage = ({ data }) => document.querySelector("output").value = data;
</script>
```

`write("server:8080", value)` sends to everyone. New visitors get the last such value when they join. `write("server:8080/3", value)` sends just to visitor 3 if connected. A private reply isn’t saved for later.

To serve a folder with its own `index.html`, end the path in `/`. Anyone on the chosen network can read the visible files in that folder. Use a different port for each server. Nodes that read the same page on the same address and port share one server. If they ask for different pages, the first keeps the port until it leaves. It closes when the last reader leaves or the project stops.

## Mouse, keyboard and gamepad

Use `read("mouse:")` to follow the pointer in a window. To let the user drag a control on a node’s face instead, use [`onDrag`](actions.md#ondrag).

```js
import { read, vector } from "@gemma/core";

export default {
  name: "Drag point",
  outputs: { point: vector(2) },
  execute() {
    const mouse = read("mouse:");
    if (!mouse?.buttons.includes("Left")) return null;
    return { point: [mouse.x, mouse.y] };
  },
};
```

Hold the left button in the middle of the window. Point should be near `[0, 0]` and follow the pointer until you release the button. Then the output goes empty.

| Address | Value |
| --- | --- |
| `mouse:` | `{ x, y, wheel, buttons, width, height }`. The position counts from the center of the window. `wheel` gives the scroll and `width` and `height` give the window size. |
| `key:` | A list of keyboard keys held down, such as `["KeyA"]`. |
| `pad:Pad` | `{ axes, buttons }` as on a browser Gamepad. |

`buttons` lists the mouse buttons held down. Test for `"Left"`, `"Middle"`, `"Right"`, `"Back"` or `"Forward"` with `includes`. On a [web page](web.md#follow-the-visitor), a finger counts as `"Left"`.

`key:` names a letter by what it types, so `"KeyZ"` is the key marked Z on a German keyboard too. Left and right are separate, as in `"ShiftLeft"`. On a web page, keys count [while the page has the focus](web.md#follow-the-visitor).

## Devices in a film

Devices receive values only during playback. What a live device supplies during an [exact run](time.md#exact-runs) is unspecified. For a repeatable film, use a recording as the source and connect it to [Save](sound.md#record-sound).
