# Time

A tick is one step of project time.
Live playback measures elapsed time between ticks.
Step and film export use fixed intervals.
A [loop](#loops) carries a value from the previous tick.
[Async work](#async-work) can hold a tick open or span several ticks.

```plan ts
import { delta } from "@gemma/core";

type Row = { goal: number | null };
type Result = { value: number | null };

export default class Follow {
  static meta = { name: "Follow" };
  goal = 0;
  private values: (number | null)[] = [];

  execute(given: readonly Row[]): Result[] {
    this.values = given.map(({ goal }, i) => {
      if (goal === null) return null;
      const before = this.values[i] ?? goal;
      if (before === goal) return goal;  | No clock read at the goal
      const gap = (before - goal) * 0.5 ** (delta() / 0.1);
      return Math.abs(gap) < 0.001 ? goal : goal + gap;
    });
    return this.values.map(value => ({ value }));
  }
}
```

Follow halves the distance to its goal every 0.1 seconds.
With a change from 0 to 8, the curve passes through 4 at 0.1 seconds and 6 at 0.2 seconds.
Live ticks can fall between those times.

When the gap falls below 0.001, Follow returns the exact goal.
When all positions have reached their goals, the next call skips `delta()` and Follow stops running until Goal changes.

## Clocks

A synchronous node that reads a clock runs again on the next tick.
The same rule applies to a visible face that reads a clock.
An [async call](#async-work) holds its group’s current tick while it waits.

### performance.now()

Project time in milliseconds since the start, updated once per tick.

At a constant speed of 120 pixels per second, `120 * performance.now() / 1000` is the distance traveled in pixels.

### delta()

The duration of the current tick in seconds.
The first tick of live playback has a duration of zero.
Step and film export give the first tick a full interval.

At 120 pixels per second, `120 * delta()` gives 6 pixels for a live tick of 0.05 seconds and 1 pixel for a fixed tick of 1/120 second.

### Date.now()

The computer’s current time in milliseconds since the Unix epoch.
`Date()` returns the current time as a string and `new Date()` returns it as a `Date` object.
All three read the computer’s clock, even during [film export](#exact-runs).

If rendering ten seconds of film takes a minute, `performance.now()` advances by 10,000 milliseconds and `Date.now()` advances by 60,000.

## Live playback

Each group’s clock starts when its first tick finishes.
Opening a large video on that tick leaves project time at zero.
Later waits count in full.
A filter that takes 50 milliseconds adds that time to the interval before the next tick.

Gemma schedules ticks from their due times.
At 100 ticks per second, a tick due at 10 ms might start at 11 ms.
The next tick is still due at 20 ms.
If it starts on time, `delta()` gives 0.009 seconds.
A delay of a full interval or more resets the schedule to the actual start and produces one long step.

An [independent group](groups.md#independent-groups) can wait for async work while other groups continue to run.

## Step

Editing an input while paused leaves project time unchanged.
A node without [memory](execute.md#memory) runs immediately.
A stateful node can keep its current output until the next tick.

Step advances the project by one fixed tick.
The first step from the start has project time zero.
Each subsequent step adds 1/120 second at the default rate.
Step consumes that interval of [sound](sound.md#when-a-change-takes-effect) without playing it.
Independent groups read each other’s latest complete values.

## Exact runs

“Save film” on a Save card and “Save silent film” on a picture start an exact run from the beginning of the project.
Every group runs in cable order from the first tick, including independent groups.

The rate in [`workspace.json`](workspace.md#project-fields) sets the interval, by default 1/120 second.
A [file read](io.md#read) or [async call](#while-the-node-waits) can delay the next tick without changing that interval.

Save takes the picture from Image and an optional [soundtrack](sound.md#recording) from Sound.
The first picture determines the film size.
Gemma fits later pictures to that size.
Frames before the first picture are black.

The whole project runs during export.
Even a disconnected Save node or script can write files.
Live sources such as microphones supply values only during playback.
A [recording](io.md#devices-in-a-film) supplies the same material during export.

A [fault](exceptions.md#effects-of-a-fault) stops the film only if the film depends on that branch.
Other faults and [warnings](exceptions.md#warn) appear in the report.

## Loops

The cable that closes a loop appears dashed.
It carries the previous tick’s results.
On the first tick or after a failure at the source, the corresponding input fields contain `null`.
A leading `~` marks this delay in [workspace.json](workspace.md#cables).

If every node in the loop passes a `null` field through unchanged, the loop stays empty.
A Switch with an initial value or a fallback such as `before ?? 0` supplies the first value.

```ts
type Row = { before: number | null };
type Result = { count: number };

export default class CountTicks {
  static meta = { name: "Count ticks" };
  execute(given: readonly Row[]): Result[] {
    return given.map(({ before }) => ({ count: (before ?? 0) + 1 }));
  }
}
```

With Count connected to Before, the first three lists on Count are `[1]`, `[2]`, and `[3]`.
A Delay adds its own duration to the cable’s one tick.
At [120 ticks per second](#exact-runs), a loop with a one-second Delay takes 121 ticks per circuit.

Breaking the loop elsewhere leaves the dashed cable’s delay in place.
Reconnecting that cable while the loop is open removes the delay.
The delay applies to values.
Count ticks declares both ports as numbers.
If the loop leaves a [type variable](io.md#connected-types) unresolved, Gemma uses `unknown`.

## Lists in a loop

Ordinary cables determine the number of [input records](execute.md#pairing-inputs).
If every list arrives on a delayed cable, the longest list determines the count.

A single delayed item repeats across all the current records.
With several delayed items, Gemma fills missing positions with `null` and drops surplus items.
For a current list of three items, a delayed `[3, 4]` acts as `[3, 4, null]`.

## Async work

An `async execute` function can wait for a result within a tick.
An `async *execute` generator can also keep local state across ticks and produce a series of results.

```plan ts
import { signal } from "@gemma/core";

type Row = { url: string | null };
type Result = { text: string | null };

export default class FetchText {
  static meta = { name: "Fetch text" };
  url = "";
  async execute(given: readonly Row[]): Promise<Result[]> {
    return Promise.all(given.map(async ({ url }) => {
      if (!url) return { text: null };
      const response = await fetch(url, { signal: signal() });
      if (!response.ok) throw "HTTP " + response.status;
      const text = await response.text();  | Still the same tick
      return { text };
    }));
  }
}
```

Fetch text waits for all response bodies and returns the texts in input order on the same tick.
An empty URL produces a `null` text field.
For a simple file or URL read, [`read(url)`](io.md#read) works in a synchronous node and returns `null` while the bytes are pending during playback.

## While the node waits

An `await` holds the current tick of the group until the promise settles.
[`read`](io.md#read), [`write`](io.md#write), and [`keep`](io.md#keep) remain available after the wait.

During [live playback](#live-playback), other nodes in the group wait too.
An [independent group](groups.md#independent-groups) allows the rest of the graph to advance.

During an [exact run](#exact-runs), a node that waits 200 milliseconds on tick 0 still returns its result on tick 0.
At 120 ticks per second, tick 1 is only 1/120 second later in project time.

### signal()

Returns an `AbortSignal` for the current run.
Passing it to `fetch` allows a change to the URL to cancel the pending request.

The signal fires when an edit changes a value the run has read.
The edit can come from the card, a file, or a cable.
Gemma starts a new run even if the previous one was suspended at `yield`.

Without a call to `signal()`, an operation already at `await` finishes first.
A generator at `yield` resumes with the new inputs.
This allows a [recorder to switch files](io.md#recording-across-files) within one run.

Deleting or replacing the instance cancels the run and Gemma discards any later result.

## One answer

An `async execute` function returns a promise for one list of output records.
For Fetch text the return type is `Promise<Result[]>`.
A promise from a synchronous `execute` causes a fault, even when the function returns the promise directly without `await`.

```ts
import { download } from "@gemma/core";

type Row = { url: string | null };
type Result = { path: string | null };

export default class LocalCopy {
  static meta = { name: "Local copy" };
  url = "";
  async execute(given: readonly Row[]): Promise<Result[]> {
    return Promise.all(given.map(async ({ url }) => ({
      path: url ? await download(url) : null,
    })));
  }
}
```

[`download`](io.md#download) asks for confirmation before fetching a large file.
Local copy returns one path per URL.

## Several answers

An `async *execute` generator yields lists of output records on successive ticks.
In `AsyncGenerator<Result[], Result[], readonly Row[]>` the three types describe what it yields, what it returns and what it receives on the next tick.
A synchronous generator (`*execute`) causes a fault.

| Expression | Behavior |
| --- | --- |
| `given = yield results` | Publishes the list and resumes on the next tick with that tick’s input records. |
| `given = yield []` | Publishes an empty list and resumes with the next tick’s input records. |
| `return results` | Publishes the final list and ends the run. |

```ts
import { write, type Address } from "@gemma/core";

type Row = { port: Address<"midi:", "save"> | null; held: boolean | null };
type Result = { playing: boolean };

export default class HoldMiddleC {
  static meta = { name: "Hold middle C" };
  port = "";
  held = false;
  async *execute(given: readonly Row[]): AsyncGenerator<Result[], Result[], readonly Row[]> {
    const port = given[0]?.port;
    if (!port || !given[0].held) return [{ playing: false }];
    const send = (bytes: number[]) =>
      write(port + "?append", new Uint8Array(bytes));
    try {
      send([144, 60, 64]);
      do {
        given = yield [{ playing: true }];
      } while (given[0]?.port === port && given[0].held);
    } finally {
      send([128, 60, 0]);
    }
    return [{ playing: false }];
  }
}
```

Hold middle C uses the first input record to control one note on the selected [MIDI port](io.md#messages).
It yields `[{ playing: true }]` while Held stays on.
A change of port or a release ends the loop.
The original port stays in scope for the note-off message.

In `given = yield [{ playing: true }]`, the third type in `AsyncGenerator` makes the new value of `given` a list of input records.

## Cleanup

The `finally` block runs even when the node disappears.
It releases the note in Hold middle C and closes each file in [Record values](io.md#recording-across-files).

At the normal end of a film, Gemma waits for cleanup to finish.
After Stop, node deletion, or quitting, Gemma cuts cleanup short after ten seconds without a write.
The report identifies the file.
