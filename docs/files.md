# Files and channels

An address is text that tells Gemma where to read or write a value, from a file on disk to a channel between nodes.

```plan js
import { address, read, setting, string } from "@gemma/core";

export default {
  name: "Read text",
  settings: { file: setting(address(".txt,.md")) },  | Ask for a file
  outputs: { text: string() },
  execute({ file }) {
    if (!file) return null;                | Nothing chosen
    const bytes = read(file);              | Follow the file
    if (bytes === null) return null;       | Still loading
    return { text: bytes.toString() };
  },
};
```

Choose a text file. Change a word in it and save. The output should follow the edit. Even a file named `data.json` comes in as bytes. To read JSON, decode the bytes and check that the result matches your output type.

### address(what, { save }?)

Use this type for a setting or input to let the user pick an address. The field shows the name, such as `Desk`. The node gets the whole address, such as `midi:Desk`. Pass it straight to `read(source)` or `write(target, value)`. An empty string means nothing is selected. `"sound:"` selects the system’s default sound device.

The picker escapes special characters in the name. For example, choosing a channel named `Why?` gives `"channel:Why%3F"`. If you write an address yourself, use `%3F` for a literal `?` and `%25` for a literal `%` in a file or device name.

| What to pass | What opens |
| --- | --- |
| `"image/*"`, `"audio/*"` or `".json"` | A file picker. Separate several filters with commas in one string. |
| `"/"` | A folder picker. |
| `".txt", { save: true }` | A picker for a new file. Gemma uses the first extension unless the user supplies one. |
| `"sound:"`, `"camera:"`, `"midi:"` or another prefix | Available sources. Add `{ save: true }` for destinations. See [devices](devices.md). |
| `"channel:"` | [Channels](#channels) by name, with the node that sends each one. |

### read(address)

Get the current value and run again when it changes.

The result is `null` while the value is unknown or unset. A missing file throws a fault. An [exact run](time.md#exact-runs) waits for the read.

| Address | Read | Write |
| --- | --- | --- |
| `assets/ferry.txt` | File bytes | Text or bytes |
| `assets/` | Names in the folder | |
| `https://…` | Response bytes | |
| `channel:Breath` | The value sent | Any value |
| `page:warmth` | A value set by a [web page](web.md) | A value for the page |

Paths begin in the project folder. Start with `/` for an absolute path. The Image, Video and Sound nodes decode common formats. Save encodes them. For another format your node can work on the bytes directly.

### write(address, value)

Send a changed value. The return value tells you whether Gemma passed it on, or for a monitor whether it is open.

A value stays until the node writes `null` there, fails or is deleted. A monitor then closes and a file keeps its contents. If several nodes write to the same address, the last one to start wins. For [sound](sound.md#play-each-block-once), use `?append` to mix several nodes on one speaker.

A **rehearsal** is a trial run. Gemma sends nothing outside the project during a rehearsal. A [channel](#channels) stays inside the project, so it still works and `write` returns `true`. When you [save a film](time.md#exact-runs), writes to files take effect.

## Read a list from JSON

```js
import { address, array, number, read, setting } from "@gemma/core";

export default {
  name: "Sequence",
  settings: { file: setting(address(".json")) },
  outputs: { values: array(number()) },
  execute({ file }) {
    if (!file) return null;
    const bytes = read(file);
    if (bytes === null) return null;
    let values;
    try {
      values = JSON.parse(bytes.toString());
    } catch {
      throw "Choose a valid JSON file";
    }
    const fits = n => n === null || Number.isFinite(n);
    if (!Array.isArray(values) || !values.every(fits)) {
      throw "Choose a list of numbers or gaps";
    }
    return { values };
  },
};
```

A file containing `[0, null, 5]` should keep all three places. A file containing `["5"]` is valid JSON but fails the second check. The explicit [list type](lists.md#which-input) lets the next node work through the numbers one by one.

## Replace or append

`write("note.txt", text)` replaces the contents, even if the file already exists. The new file takes the name `note.txt` when the write is complete.

Add `?append` to the address to send every call in order, including repeated copies of the same value. After a parameter like `?9600` use `&append`. If you build a file with several calls, another program can read it between calls.

```js
import { address, boolean, input, setting, string, write } from "@gemma/core";

export default {
  name: "Add line",
  settings: { file: setting(address(".txt", { save: true })) },
  inputs: { line: input(string(), ""), add: input(boolean(), false) },
  execute({ file, line, add }, last) {
    if (file && line !== null && add && last.add === false) {
      write(file + "?append", line + "\n");
    }
  },
};
```

Choose a file, enter a line and switch Add on. Editing the text while Add stays on runs the node again. Checking the change from off to on ensures only one line is added per press.

## Start Save or Tape from a cable

During playback, send `true` to Save’s `save` input or Tape’s `record` input. If the node can’t start yet, it keeps the request while the input stays `true`. Send `false` to cancel a pending start.

For example, set File on Save to `result.json`. If Data is still empty when you switch Save on, leave it on. As soon as a value arrives, Save writes it once. To save another value, switch Save off and on again.

If Tape asks for a cable to Value, connect it while Record is still on. Recording starts when you connect the cable and ends when you turn Record off. Use Tape for values such as numbers and positions. For pictures and [sound](sound.md#record-sound), use Save.

With a `.wav` or `.mp4` file, Save records until you turn Save off. The file gets its final name when it is complete. Read the path from the `savedFile` output.

## Start a fresh file

Start each recording with a write that replaces the file. Use `write(file, "")` for an empty file or write the opening characters of your format. This node writes a JSON list with one number per tick. An empty input gives a `null` in the list.

```js
import { address, boolean, input, number, setting, write } from "@gemma/core";

export default {
  name: "Record values",
  settings: { file: setting(address(".json", { save: true })) },
  inputs: {
    record: input(boolean(), false),
    value: input(number(), 0),
  },
  async *execute(given) {
    while (given.record && given.file) {
      const { file } = given;
      const append = file + "?append";
      write(file, "[");
      let comma = "";
      try {
        do {
          write(append, comma + JSON.stringify(given.value));
          comma = ",";
          given = yield;
        } while (given.record && given.file === file);
      } finally {
        write(append, "]");
      }
    }
  },
};
```

Connect [Count ticks](ports.md#loops) to Value with its loop in place. Choose a new file `a.json` and turn Record on. While recording, change File to a new `b.json`. Turn Record off and open both files. Both should be valid JSON lists. If the last number in `a.json` is 84, the first in `b.json` should be 85.

The run resumes at [`yield`](async.md#several-answers) with the new file name. [`finally`](async.md#cleanup) closes the old list. The outer loop starts the new file and writes 85 before yielding again. A [`return`](execute.md#when-it-runs-again) on the switch would lose that 85.

For a film, follow the same order. Finish the old encoder and append its final bytes to the old file. Start a fresh encoder and file, then write this tick’s picture before the next `yield`.

## Channels

Send a value between nodes with a shared address such as `write("channel:Breath", level)` and `read("channel:Breath")`. While no node sends on it, `read` gives `null`. Ask [`typeOf`](dynamic.md#typeof) for the type at the address.

To let the user choose the channel, put the address in a [setting](ports.md#settings). You can choose a different key on each node.

| Entry in `settings` | Use in `execute` |
| --- | --- |
| `out: setting(address("channel:", { save: true }))` | `if (out) write(out, level)` |
| `inbox: setting(address("channel:"))` | `const level = inbox ? read(inbox) : null` |

When the user renames the channel, Gemma changes the addresses and keeps the keys `out` and `inbox`. The user gives a channel its description, icon, category and kind of value in the list of channels. The channel stays in the project until the user removes it. Where the user has not given a description, icon or category, Gemma takes it from text settings named `description`, `icon` and `category` on the sending node.

When the two nodes advance together, the reader gets the value in the same tick after the first tick. If channels form a loop, one read lags by one tick, like a [loop cable](ports.md#loops). For groups that advance separately, see [Run independently](groups.md#run-independently).

## Reuse expensive work

### keep(name, value?)

Store a value on this computer for later runs, even in other projects. Write it with `keep(name, value)`. Read it with `keep(name)`, which gives `null` when nothing is stored.

The name is shared across projects. Include everything the result depends on, such as the source data and the options. Gemma removes the oldest entry when space runs out.

When you export a program or a [web page](web.md#what-the-export-keeps), Gemma lists the results the project read. Look under “Kept and loaded” for a program or “Kept” for a page. Click an entry to leave it out. Click again to include it.

For a value specific to this run or project, use [memory or a setting](execute.md#memory).

### download(address)

Use `await download(address)` for a large file. Gemma asks the user before downloading and gives you the path to the saved file. The file travels with an exported program.
