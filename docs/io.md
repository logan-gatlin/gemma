# I/O

A cable connects an [output](#outputs) to an [input](#inputs).
Their [types](types.md) determine which values can travel over the cable.
Nodes also exchange values with [files](#files), [channels](#channels), and [devices](#devices) by passing an [address](#addresses) to `read` or `write`.

```plan ts drawn {"inputs":{"price":10}}
import type { Percent, Range } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row = {
  /** The price of one item. */
  price: number;                           | Required input
  count: Range<0>;                         | Zero or more
  discount?: Percent;                      | Optional input
};
type Result = {
  /** Price including tax. */
  total: number;
};

export default class Price {
  static meta = { name: "Price" };
  tax: Percent = 0.2;                      | A control without a port
  count = 1;                               | Local value of Count

  execute({ price, count, discount = 0 }: Row): Result {
    return { total: price * count * (1 - discount) * (1 + this.tax) };
  }

  display() {
    return plate(
      field("price"), field("count"), field("discount"),
      field("tax"), field("total")
    );
  }
}
```

At a price of 10, the default count of 1 and tax of 20 % give a total of 12.
With no cable, Discount supplies `undefined`, so `discount = 0` applies.
The same default applies when a cable on Discount carries no value.
If a cable on Count carries no value, Gemma [skips Price](execute.md#empty-inputs), even with `count = 1`.
[`field("tax")`](display_and_fields.md#field) puts Tax on the face without adding an input.

## Ports

The standard plate places inputs on the left and outputs on the right.
A [custom plate](plate_and_ports.md#port) can place them anywhere.

Gemma reads the names and types of the ports from `execute`.
A name such as `toLow` appears as “To low” on the card.
For hover text, put a comment such as `/** The price of one item. */` above the property in the input or result type.
Port names cannot start with `>`.
`error` and `item` are ordinary port names.

## Inputs

Each property of the [input record](execute.md#execute) names an input.
An input supplied only by a cable needs no field on the class.
A field of the same name supplies the local value when the cable is absent.
In Price, `count = 1` sets the default, and editing Count changes `this.count`.
A cable supplies `count` in the input record without changing `this.count`, even when the cable carries no value.
Disconnecting it restores the current local value.

| Property of `Row` | Instance field | Value without a cable |
| --- | --- | --- |
| `price: number` | None | `undefined`, so Gemma skips Price |
| `count: Range<0>` | `count = 1` | `this.count` |
| `discount?: Percent` | None | `undefined`, so `discount = 0` applies |

A `?` lets the node run without a value for that input.
With no local value, `a?: T` has a gray ring and `a: T | undefined` has an orange ring.
Both let the node run with `a` set to `undefined`.

[`Range<0>`](types.md#range) on the input keeps both arriving and local values of Count at or above zero.
The field `count = 1` needs no second annotation.
[`Percent`](types.md#percent) keeps Discount and Tax between 0 and 1 and shows them as percentages.

## Outputs

Each property of the [result record](execute.md#results) names an output.
The cable carries the value of that property.
A node that sometimes has no result can return `undefined`.

## What connects

Each input takes one cable.
Connecting another replaces it.
An output can feed many inputs.
Gemma matches the output type to the input type and applies these conversions.

| Output | Input | Result |
| --- | --- | --- |
| `Vector3` | `Vector2` | The first two components. |
| `Color` | `Vector3` | Red, green, and blue. |
| `Vector3` | `Color` | Red, green, and blue with opacity 1. |
| Boolean | Number | 1 for `true` and 0 for `false`. |
| Number | Text | All digits, even when the face rounds the display. |
| Record | Record | All [required fields](types.md#records) must be present. Extra fields stay with the record. |
| `unknown` | Any type | Gemma checks compatibility when the value arrives. |

Every member of a [union](types.md#unions) must fit, allowing for conversions.
`null` is an ordinary value, so `number | null` cannot connect to `number`.
A `number | null` input accepts both 0 and `null`.

At the port itself, `undefined` never prevents a connection.
A `number | undefined` output can connect to a `number` input.
When that cable carries no value, Gemma [skips the receiving node](execute.md#empty-inputs).
Inside a [list or record](types.md#lists-and-records), `undefined` must fit the receiving type.

A value from an `unknown` output that does not fit gives a warning on the card.
The receiving input gets `undefined`.

A cable that closes a [loop](time.md#loops) carries the previous tick’s result.

## Input groups

`Several` gives one property a row of its own for each connection.
The node receives the values in an array, from top to bottom.

```ts drawn {"inputs":{"layer0":2,"layer1":3,"layer4":7}}
import type { Several } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row = { layer: Several<number | undefined, 2> };
type Result = { total: number };

export default class Add {
  static meta = { name: "Add" };

  execute({ layer }: Row): Result {
    let total = 0;
    for (const n of layer) total += n ?? 0;
    return { total };
  }

  display({ layer = [] }: Partial<Row>) {
    const panel = field("layer");
    layer.forEach((_, i) => {
      const label = "Term " + (i + 1);
      panel.ports({ input: "layer" + i, label });
    });
    return plate(panel, field("total"));
  }
}
```

### Several<T, Min>

The second argument is the minimum number of rows and defaults to zero.
Add starts with two.
An extra socket accepts the next cable.
Include `undefined` in the item type to let the node run with an empty socket.
In Add, a row without a cable or a local value gives `undefined` and contributes zero.
A cable with no value also contributes zero.

With `Several<number, 2>`, an empty socket makes Gemma skip `execute`.
[`display`](display_and_fields.md#display) still receives an array with `undefined` at that socket.
`Partial<Row>` makes the group optional but leaves its item type unchanged.
Use `layer: readonly (number | undefined)[]` in the input type for that face.

Positions start at zero.
For `[2, 3, 7]` the third port is `"layer2"` and Add returns `{ total: 12 }`.
The [saved names](workspace.md#cables) can be `layer0`, `layer1`, and `layer4` after two middle rows have been removed.
The face counts by position for both `field("layer" + i)` and `.ports({ input: "layer" + i, label })`.

A result property can grow too.
Words gives each word its own output.
Its face gets the current list of words from the second argument of [`display`](display_and_fields.md#display).

```ts drawn
import type { Several } from "@gemma/core";
import { field, plate, readout } from "@gemma/ui";

type Row = { text: string };
type Result = { word: Several<string> };

export default class Words {
  text = "red green blue";

  execute({ text }: Row): Result {
    return { word: text.match(/\S+/g) ?? [] };
  }

  display(_row: Partial<Row>, result?: Result) {
    const words = result?.word ?? [];
    return plate(field("text"), ...words.map((word, i) =>
      readout(word).ports({ output: "word" + i, label: "Word " + (i + 1) })
    ));
  }
}
```

## Hiding ports

A mode can change which controls and ports appear on a card.
The types stay the same.
For example, `.hide("b")` hides B when a calculation needs only A.
A connected port stays visible, dimmed.
The node still receives B, so its calculation must decide when to ignore it.
Make B optional if the node should run without it.

```ts drawn [{},{"values":{"shape":"Free","height":80}}]
import type { Vector2 } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Row = { width: number; height?: number };
type Result = { size: Vector2 };

export default class Frame {
  static meta = { name: "Frame" };
  shape: "Square" | "Free" = "Square";
  width = 240;
  height = 120;

  execute({ width, height }: Row): Result | undefined {
    if (this.shape === "Square") height = width;
    if (height !== undefined) return { size: [width, height] };
  }

  display() {
    const free = this.shape === "Free";
    const card = plate(
      field("shape"), field("width"),
      free && field("height"), field("size")
    );
    return free ? card : card.hide("height");
  }
}
```

In Square, Frame leaves out the Height control and hides its port.
It uses Width twice and gives `[240, 240]`.
In Free, the saved Height of 80 replaces the initial 120 and the size is `[240, 80]`.
Switching to Square and back to Free restores the saved Height.
Hiding an output leaves its value on the cable.

## Connected types

A type variable carries a type from one port to another.
First takes the first item from a list.
Connect a list of numbers and Item gives a number.
An empty list gives no value.

```ts
type Row<T> = { list: readonly T[] };
type Result<T> = { item: T };

export default class First<T> {
  execute({ list }: Row<T>): Result<T> | undefined {
    if (list.length) return { item: list[0] };
  }
}
```

When several inputs share `T`, Gemma takes the union of the types that arrive.
The same applies to the members of a [growing input](#input-groups).
Without a cable, a local value can supply the type.
A variable left unresolved, for example in a loop, becomes `unknown`.

An output can depend on the input type through `T extends X ? A : B`.
The test applies to each member of a union.
Here a string gives its length and a number gives a yes or no answer.

```ts
type Row<T> = { value: T };
type Answer<T> = T extends string ? number : boolean;
type Result<T> = { answer: Answer<T> };

export default class Inspect<T extends string | number> {
  execute({ value }: Row<T>): Result<T> {
    const answer = typeof value === "number" ? value > 0 : value.length;
    return { answer: answer as Answer<T> };
  }
}
```

Gemma resolves these relationships without creating or running the node.
A [list](execute.md#lists) at a bare `T` arrives whole.
A bare `T` requires a value.
Use `T | undefined` to let the node run without one.

## Addresses

An address identifies the source for `read` or the destination for `write`.
The prefix distinguishes a channel such as `"channel:level"` from a file named `"level"`.
HTTP and HTTPS URLs are read-only.

### Address<Prefix, Mode>

A string with a picker for a field, an input, or a [constructor argument](properties.md#constructor-arguments).
For example, `file: Address<".txt">` in `Row` gives the local field `file = ""` a text file picker.
The field displays a name such as `Desk`.
The node receives the complete address, such as `midi:Desk`.
An empty string means no selection.
An address with just a prefix can have a meaning of its own, such as `"sound:"` for the default sound device.

| Arguments | Picker |
| --- | --- |
| `"image/*"`, `"audio/*"`, or `".json"` | Files matching the filter. One string can contain several comma-separated filters. |
| `"/"` | Folders. |
| `".txt", "save"` | New file. The first extension is the default. |
| `"sound:"`, `"camera:"`, `"midi:"`, or another prefix | Available sources, or destinations with `"save"`. |
| `"channel:"` | [Channels](#channels) by name, with the node sending each one. |

The picker encodes a literal `?` as `%3F` and a literal `%` as `%25` in a name.
A channel named `Why?` has the address `"channel:Why%3F"`.

### read(address)

Returns the current value and tracks it as a dependency.
A change schedules another call to `execute`.

An unset or pending value gives `null`.
A missing file causes a fault.
During [film export](time.md#exact-runs), Gemma waits for pending reads.

| Address | Read | Write |
| --- | --- | --- |
| `assets/ferry.txt` | File bytes | Text or bytes |
| `assets/` | Names in the folder | |
| `https://…` | Response bytes | |
| `channel:Breath` | The value sent | Any value |
| `page:warmth` | A value set by a [web page](web_pages.md) | A value for the page |

TypeScript infers the result for a literal address such as `read("mouse:")`.
A general string, such as an address from an input, defaults to file bytes (`Buffer`).
An explicit type argument describes other sources, as in `read<Picture>(source)` or `read<number>("channel:Breath")`.

### write(address, value)

Sends a changed value and returns whether Gemma passed it on.
For a monitor, the return value indicates whether the monitor is open.

The value stays in effect until the node writes `null`, fails, or disappears.
Gemma also withdraws the value when it [skips the node](execute.md#empty-inputs).
A monitor then closes.
A file retains its contents.
For files, sound, and messages, the [`?append` parameter](#replacement-and-append) sends every write, including repeated values.

When several nodes write to one address, the last one to start takes precedence.
[Sound with `?append`](sound.md#speaker-output) can mix several sources on one speaker.

During a **rehearsal**, Gemma runs the project without sending values outside it.
Channels still work and channel writes return `true`.
File writes take effect during [film export](time.md#exact-runs).

## Files

A file stores bytes on disk.
Relative paths start in the project folder.
Paths starting with `/` are absolute.
Image, Video, and Sound decode common file formats.
Save encodes them.

```plan ts
import { read, type Address } from "@gemma/core";

type Row = { file: Address<".txt,.md"> };
type Result = { text: string };

export default class ReadText {
  static meta = { name: "Read text" };
  file = "";
  execute({ file }: Row): Result | undefined {
    if (!file) return;           | Nothing chosen
    const bytes = read(file);    | File dependency
    if (bytes === null) return;  | Still loading
    return { text: bytes.toString() };
  }
}
```

Read text decodes file bytes as text.
A change to the file runs the node again.
The file extension filters the picker but has no effect on the bytes returned by `read`.

## JSON data

JSON files arrive as bytes.
Parsing checks the syntax.
The output type determines which parsed values the node can return.

```ts
import { read, type Address } from "@gemma/core";

type Row = { file: Address<".json"> };
type Result = { values: (number | null)[] };

export default class Sequence {
  static meta = { name: "Sequence" };
  file = "";
  execute({ file }: Row): Result | undefined {
    if (!file) return;
    const bytes = read(file);
    if (bytes === null) return;
    let values: unknown;
    try {
      values = JSON.parse(bytes.toString());
    } catch {
      throw "Choose a valid JSON file";
    }
    const fits = (n: unknown) => n === null || Number.isFinite(n);
    if (!Array.isArray(values) || !values.every(fits)) {
      throw "Choose a list of numbers or nulls";
    }
    return { values };
  }
}
```

Sequence accepts `[0, null, 5]` and preserves all three positions.
The list `["5"]` parses successfully but fails the numeric check.
For the first file, the Values cable carries [one list](execute.md#lists), `[0, null, 5]`.

## Replacement and append

A file write such as `write("note.txt", text)` replaces the contents.
The new file takes the destination name once the write finishes.

With `?append`, each write adds to the end of the file.
Another program can read the partial file between writes.
If the address already has a parameter, the suffix is `&append`, as in `serial:/dev/ttyUSB0?9600&append`.

Each `screen:`, `camera:`, `channel:`, or `page:` address holds a single value.
Adding `?append` to one of these addresses makes `write` throw an exception.

```ts
import { write, type Address } from "@gemma/core";

type Row = {
  file: Address<".txt", "save">;
  line: string;
  add: boolean;
};

export default class AddLine {
  static meta = { name: "Add line" };
  file = "";
  line = "";
  add = false;
  private previous = false;

  execute({ file, line, add }: Row) {
    if (file && add && !this.previous) write(file + "?append", line + "\n");
    this.previous = add;
  }
}
```

Add line tracks the previous Add value and writes once per transition from off to on.
Editing Line while Add stays on runs the node again without appending a duplicate.

## File formats

Connect a picture to Image on Save, sound to Sound, a mesh or scan to Model, and a drawing, path, or table to Data.
Choose a file type on the card or type its ending in the file name.

| Open with | Opens and saves | Opens only |
| --- | --- | --- |
| Image | `.png`, `.jpg`, `.jpeg`, `.jfif`, `.exr`, `.webp`, `.tif`, `.tiff`, `.avif`, `.gif`, `.aseprite`, `.ase`, `.bmp`, `.tga`, `.hdr`, `.rgbe`, `.qoi`, `.ico`, `.psd`, `.psb`, `.ppm`, `.pnm`, `.pam`, `.pgm`, `.pbm`, `.pfm`, `.jxl`, `.dds`, `.jp2`, `.j2k`, `.j2c`, `.jpc`, `.jpx`, `.dpx` | `.heic`, `.heif`, `.cin`, `.nef`, `.dng`, `.cr2`, `.cr3`, `.arw`, `.raf`, `.orf`, `.rw2`, `.apng` |
| Video | `.mp4`, `.m4v`, `.mov`, `.webm`, `.mkv`, `.gif`, `.apng`, `.webp`, `.avif`, `.aseprite`, `.ase`, `.avi`, `.mpg`, `.mpeg`, `.ts`, `.m2ts`, `.mts`, `.mxf`, `.wmv`, `.flv`, `.ogv`, `.3gp`, `.vob`, `.dv` | — |
| Sound | `.wav`, `.wave`, `.flac`, `.mp3`, `.m4a`, `.ogg`, `.oga`, `.opus`, `.aiff`, `.aif`, `.caf`, `.aac`, `.mka`, `.wma`, `.ac3`, `.wv`, `.tta`, `.w64`, `.au` | `.amr`, `.ape`, `.dsd`, `.dsf`, `.dff`, `.webm`, `.mkv`, `.mp4`, `.mov` |
| Model | `.glb`, `.obj`, `.stl`, `.gltf`, `.ply`, `.fbx`, `.usdz`, `.usda`, `.usd`, `.dae`, `.3ds`, `.x3d`, `.off`, `.3mf`, `.amf`, `.wrl`, `.vrml` | `.usdc`, `.lwo`, `.blend` (Blender 2.76), `.vrm` |
| Point Cloud | `.ply`, `.xyz`, `.pts`, `.las`, `.laz`, `.e57`, `.pcd`, `.splat`, `.spz`, `.sog`, `.ksplat`, `.csv`, `.txt` | `.ptx`, `.json` |
| Vector File | `.svg` | — |
| Load | `.json`, `.geojson`, `.csv`, `.tsv`, `.txt`, `.html`, `.htm`, `.md`, `.log`, `.srt`, `.vtt`, `.ics`, `.xml`, `.yaml`, `.yml`, `.toml`, `.xlsx`, `.rss`, `.atom`, `.gpx`, `.kml` | `.svg` |

Use Image for the first picture in an animation or Video to play it.
On Save, choose Still or Animation for GIF, WebP, AVIF, or Aseprite.
For a sequence, choose Frames or use a name such as `frame%04d.png`.
PNG, JPEG, TIFF, DPX, and EXR can all hold numbered frames.
DPX stores 10 bits per color. DDS stores uncompressed RGBA, with half-float values at 16 bits.
DV needs 720 × 576 pixels at 25 frames per second (PAL) or 720 × 480 at 29.97 (NTSC).
Save adjusts the frame rate to match the picture size.

Image opens the first page of a TIFF and the flat picture in a Photoshop file.
For Nikon High Efficiency RAW files, Image shows the camera’s large JPEG when one is available.
Use lossless compression on the camera to work with the raw light values.
Load reads the first sheet of an Excel workbook as tab-separated text.
Save writes one sheet with values.

## Save and Value Recorder triggers

During playback, a value of `true` on Save’s `save` input or Value Recorder’s `record` input requests a start.
A request that cannot start immediately stays pending while the input remains `true`.
A change to `false` cancels it.

| Destination | Behavior |
| --- | --- |
| Save with a data file such as `result.json` | Writes once when data becomes available. Another write requires a new transition from off to on. |
| Save with `.wav` or `.mp4` | Records [sound or pictures](sound.md#recording) until Save turns off. The completed file gets its final name and `savedFile` reports its path. |
| Value Recorder | Records values such as numbers and positions. A pending recording starts when Value gets a cable and ends when Record turns off. |

## Recording across files

A replacement write starts a new recording.
`write(file, "")` starts an empty file.
The Record values node starts a JSON list with `"["`, appends one number or `null` per tick, and closes the list with `"]"`.

```ts
import { write, type Address } from "@gemma/core";

type Row = {
  file?: Address<".json", "save">;
  record?: boolean;
  value?: number;
};

export default class RecordValues {
  static meta = { name: "Record values" };
  file = "";
  record = false;
  value = 0;
  async *execute(row: Row): AsyncGenerator<void, void, Row> {
    while (row.record && row.file) {
      const { file } = row;
      const append = file + "?append";
      write(file, "[");
      let comma = "";
      try {
        do {
          write(append, comma + JSON.stringify(row.value ?? null));
          comma = ",";
          row = yield;
        } while (row.record && row.file === file);
      } finally {
        write(append, "]");
      }
    }
  }
}
```

A file change reaches the generator when it resumes at [`yield`](time.md#several-answers).
The [`finally` block](time.md#cleanup) closes the previous list.
The outer loop opens the new file and writes the current value on the same tick.
For consecutive integers, a file ending at 84 is followed by a file starting at 85.
A [`return`](time.md#several-answers) at the switch would skip 85.

The same timing applies to film encoders.
The old encoder’s final bytes belong to the old file.
The new encoder receives the current picture before the next `yield`.

## Stored results

### keep(name, value?)

`keep(name, value)` stores a value on this computer and returns it.
`keep(name)` retrieves the value or returns `null` for an unknown name.
A type argument such as `keep<number[]>(name)` specifies the stored type in TypeScript.

Names are shared across projects.
A name based on both the source data and the options distinguishes results that depend on either.
Gemma removes the oldest entry when space runs out.
[Memory](execute.md#memory) belongs to one node.

Export lists the results read by the project under “Kept and loaded” for a program or “Kept” for a [web page](web_pages.md#what-the-export-keeps).
Each entry toggles inclusion in the export.

### download(address)

Returns a promise for the local path of a downloaded file.
[Async nodes](time.md#one-answer) can await it.
Gemma requests confirmation for large downloads.
The saved file travels with an exported program.

## Channels

A channel carries a value between nodes that share an address.
For example, `write("channel:Breath", level)` supplies `read("channel:Breath")`.
Without a sender the read returns `null`.

The nodes can store the same address under different [input names](#inputs).
The fields `out = ""` and `inbox = ""` start with no channel selected.

| Property in `Row` | Use in `execute` |
| --- | --- |
| `out: Address<"channel:", "save">` | `if (out) write(out, level)` |
| `inbox: Address<"channel:">` | `const level = inbox ? read(inbox) : null` |

Renaming a channel updates the addresses and preserves the keys `out` and `inbox`.
The project’s channel list stores each channel’s description, icon, category, and value type.
A channel remains in the project until removed.

After the first tick, nodes advancing together exchange values in the same tick.
A channel loop delays one read by one tick, like a [loop cable](time.md#loops).
An [independent group](groups.md#independent-groups) reads the latest complete value at the start of its own tick.

## Devices

During playback, [`read`](#read) and [`write`](#write) exchange values with devices by address.
A [camera](#picture-and-sound) supplies the latest picture.
A [message source](#messages) supplies the messages received since the last tick.
The [mouse, keyboard, and gamepad](#mouse-keyboard-and-gamepad) report their current state.

```ts
import { read, type Address, type Picture } from "@gemma/core";

type Row = { source: Address<"camera:"> };
type Result = { image: Picture };

export default class LiveCamera {
  static meta = { name: "Live camera" };
  source = "";
  execute({ source }: Row): Result | undefined {
    if (!source) return;
    const image = read<Picture>(source);
    if (image) return { image };
  }
}
```

Live camera returns no value until a source is selected and the first [texture](textures.md) arrives.
After that, Image holds the latest frame.
Its Source input accepts a cable, so the camera can change during playback.
[Camera](properties.md#constructor-arguments) takes its device address once at construction.

A [web export](web_pages.md#device-warnings) supports `mouse:`, `key:`, and `page:` for live input and uses the browser’s audio output.

## Picture and sound

| Address | Read | Write |
| --- | --- | --- |
| `sound:` or `sound:Desk` | [Sound](sound.md) from a microphone | Sound for a speaker |
| `camera:Desk` | Latest texture | A texture for other programs to see as a camera |
| `screen:Left` | Latest texture of the monitor | Full-screen texture |
| `window:Notes` | Latest texture of the window | Read only. |
| `screen:` | A list of monitors with `name`, `x`, `y`, `width`, and `height` | |

Sound Input and `read("sound:")` follow the default microphone in the editor and exported programs.
A read returns `null` until sound arrives, then a [stereo block](sound.md#samples-and-frames) of `{ samples, rate }` at 48,000 frames per second.
Readers on the same clock receive the same block in a tick.

| Device picker | Instance field | Property in `Row` |
| --- | --- | --- |
| Microphone | `device = "sound:"` | `device: Address<"sound:">` |
| Speaker | `device = "sound:"` | `device: Address<"sound:", "save">` |

The address `"sound:"` follows the system default.
If a named device disappears, reading it causes a fault and writing to it returns `false`.
For speakers, `write(device + "?append", audio)` sends [every block](sound.md#speaker-output), including a repeat.

```ts
import { write, type Address, type Picture } from "@gemma/core";

type Row = { target: Address<"screen:", "save">; image: Picture };
type Result = { open: boolean };

export default class Projector {
  static meta = { name: "Projector" };
  target = "";
  private previous = "";

  execute({ target, image }: Row): Result {
    if (this.previous && this.previous !== target) write(this.previous, null);
    this.previous = target;
    return { open: target ? write(target, image) : false };
  }
}
```

Projector writes `null` to close the previous monitor when Target changes.
If Image has no value, Gemma skips Projector and closes the monitor.
For a monitor, `write` reports whether the display is open.
Escape closes it until its address changes.

## Messages

| Address | Read | Write |
| --- | --- | --- |
| `midi:Desk` | MIDI messages, each a `Uint8Array` | One message or a list |
| `serial:/dev/ttyUSB0?9600` | Bytes at the given speed | Bytes or text |
| `wss://…` | WebSocket messages | One message or a list |
| `udp:8000` | Packets, each a `Uint8Array` | |
| `udp:10.0.0.7:6454` | | One packet or a list |

A plain `write` skips repeated values.
The [append parameter](#replacement-and-append) sends every call, as in `write("serial:/dev/ttyUSB0?9600&append", line)`.

A message already sent stays in effect.
A MIDI note-off in the [`finally` block](time.md#cleanup) of an async generator releases the held note even if the node disappears.
Gemma releases all notes when the project stops.

A note can [affect sound](sound.md#when-a-change-takes-effect) up to one ordinary tick earlier during Play than in a film.

## Web server

Put `vote.html` in the project.
While the project plays, `read("server:8080?vote.html")` serves it on port 8080 on the local network.
Use `read("server:127.0.0.1:8080?vote.html")` for this computer alone, or give the IPv4 address of one of its networks to serve just there.

The first read can give `null`.
When the server is ready you get `{ link, visitors }`.
Open `link` in a browser or connect it to QR Code.
Each browser tab is a visitor with an `id`, the last `value` it sent and a list `sent` of everything it sent since your last read, in order, including repeats.
Reloading the tab keeps its number and clears its value.

Gemma keeps up to 1,024 messages on the port between your reads, or fewer if memory runs low.
If you miss any, the card tells you.
If incoming messages fill the memory Gemma set aside for them, it drops the message that won’t fit and warns you on the card and in the browser console.

```ts
import { read, write, type Address } from "@gemma/core";
import { field, plate } from "@gemma/ui";

type Result = { link: string; yes: number };

export default class Vote {
  static meta = { name: "Vote" };
  page: Address<".html"> = "";

  execute(): Result | undefined {
    if (!this.page) return;
    const server = read(`server:8080?${this.page}`);
    if (!server) return;
    const yes = server.visitors.filter(visitor => visitor.value === "yes").length;
    write("server:8080", yes);
    return { link: server.link, yes };
  }

  display() {
    return plate(field("page"), field("link"), field("yes"));
  }
}
```

Choose `vote.html` for Page.
In it, load `/gemma.js` to send and receive values.
The visitor’s number is `gemma.id` while connected.
When you edit the page or a file it loaded from Gemma, `/gemma.js` updates style sheets in place and reloads the page for other changes.
With session storage, Gemma keeps your visitor number and tries to restore the scroll position and form entries present when the page loads.
It skips passwords, hidden fields, and files.

```text
<script src="/gemma.js"></script>
<button onclick="gemma.send('yes')">Yes</button>
<button onclick="gemma.send('no')">No</button>
<output></output>
<script>
  gemma.onmessage = ({ data }) => document.querySelector("output").value = data;
</script>
```

`write("server:8080", value)` sends to everyone.
New visitors get the last such value when they join.
`write("server:8080/3", value)` sends just to visitor 3 if connected.
A private reply isn’t saved for later.

Both `write` and Web Server’s Broadcast input take JSON values such as text, numbers, lists, and records.
You can’t send a picture directly.
Messages can be any size that fits in memory.
A slow visitor gets only the latest broadcast.
Private replies go in order.
Up to 1,024 replies totaling up to 12 MB can wait for one visitor.
A larger reply can go by itself when no other reply is waiting.
If a reply won’t fit, the sending card shows an error.
Until you set `gemma.onmessage`, the page keeps up to 64 messages it receives.
The page keeps up to 1,024 messages waiting to go out with `gemma.send`.
Each queue holds up to 12 million characters or one larger message.
The browser console warns you if either queue drops a message.

To serve a folder with its own `index.html`, end the path in `/`.
Anyone on the chosen network can read the visible files in that folder.
Use a different port for each server.
Nodes that read the same page on the same address and port share one server.
If they ask for different pages, the first keeps the port until it leaves.
It closes when the last reader leaves or the project stops.

## Mouse, keyboard, and gamepad

`read("mouse:")` tracks the pointer in a window.
[`onDrag`](press_and_drag.md#ondrag) handles drags on a control on the node’s face.

```ts
import { read, type Vector2 } from "@gemma/core";

type Result = { point: Vector2 };

export default class DragPoint {
  static meta = { name: "Drag point" };
  execute(): Result | undefined {
    const mouse = read("mouse:");
    if (!mouse?.buttons.includes("Left")) return;
    return { point: [mouse.x, mouse.y] };
  }
}
```

Drag point reports the pointer position relative to the center of the window while the left button is down.
Releasing the button leaves the output empty.

| Address | Value |
| --- | --- |
| `mouse:` | `{ x, y, wheel, buttons, width, height }`. The position counts from the center of the window. `wheel` gives the scroll and `width` and `height` give the window size. |
| `key:` | A list of keyboard keys held down, such as `["KeyA"]`. |
| `pad:Pad` | `{ axes, buttons }`. `axes` is a list of numbers and `buttons` a list of `{ pressed, touched, value }`, both in the order of a browser Gamepad. |

The mouse’s `buttons` array contains the names of held buttons.
The possible names are `"Left"`, `"Middle"`, `"Right"`, `"Back"`, and `"Forward"`.
A touch on a [web page](web_pages.md#page-state) counts as `"Left"`.

Letter names follow the character typed.
On a German keyboard, `"KeyZ"` refers to the key marked Z.
Left and right modifiers have separate names, such as `"ShiftLeft"`.
A web page receives keys [while it has focus](web_pages.md#page-state).

## Devices in a film

Live device readings are unspecified during [film export](time.md#exact-runs).
A recording supplies repeatable input to the project and its [Save node](sound.md#recording).
