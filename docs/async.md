# Async work

Use `async execute` when a result needs time, such as a reply from a server. The group waits for that result in the current tick.

```plan js
import { input, signal, string } from "@gemma/core";

export default {
  name: "Fetch text",
  inputs: { url: input(string(), "") },
  outputs: { text: string() },
  async execute({ url }) {
    if (!url) return null;
    const response = await fetch(url, { signal: signal() });
    if (!response.ok) throw "HTTP " + response.status;
    const text = await response.text();  | Still the same tick
    return { text };
  },
};
```

Enter a URL that serves text. The reply appears on Text. Clear the URL to empty the output. For a file or URL that only needs reading, [`read`](files.md#read) already follows the address.

## While the node waits

An `await` holds the current tick of the group until the promise settles. This applies both live and in an [exact run](time.md#exact-runs). You can still call [`read`, `write` and `keep`](files.md) after an `await`.

- During [live playback](time.md#live-playback), a drawing in the same group as a slow filter waits for it. To keep drawing while the filter works, put the filter in an [independent group](groups.md#run-independently).
- In a film at 120 ticks per second, suppose a filter gets a picture on tick 0 and waits 200 milliseconds for the result. It sends the filtered picture with [`yield`](#several-answers) on tick 0. The filter gets the inputs for tick 1 just 1/120 second later in project time.

### signal()

Get an `AbortSignal` for the current run. Pass it to a function that can cancel work, such as `fetch`.

The signal fires when a value the run has read changes by hand, through a file or over a cable carrying an edit. Gemma starts a new run, even if the old one was waiting at a `yield`.

Try changing the URL while Fetch text is waiting. The signal tells `fetch` to stop the old request so the node can fetch the new URL.

Without `signal()`, a run waiting at `await` finishes first. A run at `yield` continues with the new inputs. Use this to [switch files while recording](files.md#start-a-fresh-file).

## One answer

Use `return` to give one result. If `execute` returns a promise, you must declare it `async` even when there is no `await` in the function. Returning a promise from a plain `execute` causes a fault.

Here [`download`](files.md#download) asks the user before fetching a large file and the output gives its local path.

```js
import { download, input, string } from "@gemma/core";

export default {
  name: "Local copy",
  inputs: { url: input(string(), "") },
  outputs: { path: string() },
  async execute({ url }) {
    if (!url) return null;
    return { path: await download(url) };
  },
};
```

## Several answers

Only `async *execute` can use `yield` to keep a run open across ticks. A plain `*execute` causes a fault, even if the generator never needs to wait.

In `given = yield result`, Gemma sends `result` on the current tick. On the next tick, the function resumes with that tick’s inputs and settings in `given`. A bare `given = yield` keeps the outputs unchanged. A [`return`](execute.md#when-it-runs-again) ends the run and uses up this item’s turn for the tick.

```js
import { address, boolean, input, setting, write } from "@gemma/core";

export default {
  name: "Hold middle C",
  settings: { port: setting(address("midi:", { save: true })) },
  inputs: { held: input(boolean(), false) },
  outputs: { playing: boolean() },
  async *execute(given) {
    const { port } = given;
    if (!port || !given.held) return { playing: false };
    const send = bytes => write(port + "?append", new Uint8Array(bytes));
    try {
      send([144, 60, 64]);
      do {
        given = yield { playing: true };
      } while (given.port === port && given.held);
    } finally {
      send([128, 60, 0]);
    }
    return { playing: false };
  },
};
```

Choose a [MIDI output](devices.md#messages) and turn Held on during playback. The node starts one note and gives `playing: true` in that tick. Each time it resumes, it checks the new values. When Held is off or Port is different, the loop ends.

With strict TypeScript, `given = yield { playing: true }` uses the type of `given`. If you introduce a variable for the next tick, give it a type, as in `const next: typeof given = yield { playing: true };`. JavaScript needs no type annotation.

## Cleanup

Put cleanup in `finally`. It runs even when the node or its list item disappears. Hold middle C saves the original port before the first `yield` so it can release the note on the same port. [Record values](files.md#start-a-fresh-file) writes the end of each file here.

When a film finishes normally, Gemma gives `finally` as long as it needs. After you press Stop, delete the node or quit, Gemma cuts cleanup short if ten seconds pass without a write. The report names the file.
