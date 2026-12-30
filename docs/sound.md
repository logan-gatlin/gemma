# Sound

Each `Sound` value is one block of stereo samples for the tick.
Each block has a sample rate and an interleaved array of left and right samples.

```ts drawn {"at":0.04}
import { delta, type Hertz, type Sound } from "@gemma/core";

type Row = { pitch: Hertz<0> | null };
type Result = { tone: Sound | null };

export default class TestTone {
  static meta = { name: "Test tone" };
  pitch = 440;
  private phases: number[] = [];
  private fraction = 0;

  execute(given: readonly Row[]): Result[] {
    const rate = 48000;
    const total = delta() * rate + this.fraction;
    const count = Math.round(total);
    this.fraction = total - count;
    this.phases.length = given.length;
    return given.map(({ pitch }, index) => {
      if (pitch === null) return { tone: null };
      const phase = this.phases[index] ?? 0;
      const samples = new Float32Array(2 * count);
      const step = pitch / rate;
      for (let i = 0; i < count; i++) {
        const sample = 0.1 * Math.sin(2 * Math.PI * (phase + i * step));
        samples[2 * i] = sample;
        samples[2 * i + 1] = sample;
      }
      this.phases[index] = (phase + count * step) % 1;
      return { tone: { samples, rate } };
    });
  }
}
```

Test tone produces a sine wave at the given pitch.
The node keeps a separate phase for each pitch position and shares the fractional frame count across all positions.
A pitch change affects the rate of oscillation while the phase remains continuous.

## Samples and frames

A `Sound` has the form `{ samples, rate }`.
One **frame** is a pair of samples, left followed by right.

| Field | Meaning |
| --- | --- |
| `rate` | Frames per second, a positive integer. Gemma’s sound devices run at 48,000. |
| `samples` | A `Float32Array` of even length. Frame `i` has its left sample at `2 * i` and its right sample at `2 * i + 1`. |

At 48,000 frames per second, a [fixed tick](time.md#exact-runs) of 1/120 second contains 400 frames, or 800 samples.
During live playback the block length follows elapsed time.
A block can end up to two frames before or after the rounded end of its tick.

The `fraction` in Test tone carries the rounding error into the next tick.
For two intervals of 400.4 frames each, the first rounds to 400.
The remaining 0.4 brings the second to 400.8, which rounds to 401.
Rounding each interval separately would lose a frame.

Each entry in [`this.phases`](execute.md#memory) counts fractions of a turn.
At 440 Hz each frame advances by `440 / 48000` of a turn.
The next block begins where the previous block ended.

| Result | Effect |
| --- | --- |
| `{ tone: null }` | Silence at this position. |
| An empty sample array | A block of zero duration. |
| `[]` | No blocks on the cable. |

## Mixing

Gain scales each sample and preserves the rate and frame count.
A gain of 0.5 halves the amplitude.
A receiving node can scale a copy made with `new Float32Array(audio.samples)`.
Modifying a [received array](types.md#typed-arrays) has undefined behavior.

The full sample range is −1 to 1.
A mix can exceed that range on a cable.
Speaker and Save clip samples to that range and treat `NaN` and infinities as zero.

Sound Mix keeps the input rate when all rates agree and uses 48,000 frames per second when they differ.
Sound Mix and Math both carry small differences in block length across ticks.
For inputs of 400 and 401 frames, they mix 400 and retain one.
If the next inputs have 400 and 399 frames, the retained frame brings the second input to 400.

A shortage beyond rounding differences produces silence for the missing time.
Gemma drops excessive queued frames and reports the loss on the card.

## Speaker output

```ts
import { delta, write, type Sound } from "@gemma/core";

type Row = { audio: Sound | null };

export default class Play {
  static meta = { name: "Play" };
  execute(given: readonly Row[]) {
    for (const { audio } of given) {
      if (audio === null) continue;
      delta();
      write("sound:?append", audio);
    }
    return [];
  }
}
```

Two separate conditions determine whether identical consecutive blocks play.
[`delta()`](time.md#delta) schedules Play on each tick with audio.
The [`?append` parameter](io.md#replacement-and-append) sends every block even when its contents repeat.

Multiple appends to one speaker in the same `execute` call play in order.
Appends from different nodes mix together.
An idle node sends nothing.

For a speaker, `write` returns `true` when Gemma accepts the block for playback.
The device may still have it queued.
The result is `false` for an empty block, a missing output, a skipped repeat, or a release with `null`.
Speaker writes also return `false` during film export and [rehearsal](#playback-from-a-later-time).

The address `"sound:"` follows the system default.
A [speaker picker](io.md#picture-and-sound) lets the user choose another output.
A declared sound destination also helps [web export](web_pages.md#conditional-audio) identify nodes that start playing only after an interaction.

## When a change takes effect

During Play the block covers the interval that just elapsed.
Test tone applies the current pitch to the entire block.
In library nodes such as Tone, a new value reaches back at most one ordinary tick, with a limit of 20 milliseconds.

At 100 ticks per second, Tone retains the old pitch for the first 20 milliseconds of a 30-millisecond tick.
A [MIDI note](io.md#messages) can affect the pitch up to one ordinary tick earlier during Play than in a film.

In a film or during Step, the block begins at the current project time.
A new value takes effect at the start of the block, including the first block at time zero.

## Playback from a later time

A [rehearsal](io.md#write) runs the whole ticks before the requested start time without sending values outside the project.
Tick zero consumes no sound.
At 100 ticks per second, a start time of 3.404 seconds gives a rehearsal through 3.400 seconds.
The first live `delta()` includes the remaining 0.004 seconds.

The speaker skips audio before the selected time.
A script that counts frames with `delta()`, such as Test tone, can miss the first step after rehearsal.
Subsequent steps stay in sync.

## Between independent groups

[Independent groups](groups.md#independent) can exchange sound over cables or [channels](io.md#channels).
For a value containing just `{ samples, rate }`, Gemma inserts one ordinary tick of silence before the first frames, then splits or joins blocks to fit the receiving ticks.
Each frame arrives once, in order.

Sound nested inside an array or another record, or sound with extra fields, crosses as a whole value per receiving tick.
A reader that falls too far behind causes a fault.

## Playback speed

Frame counts follow project time.
At half speed, Test tone still makes 440 cycles per project second at its default pitch.
Speaker adjusts the duration for real time while preserving the audible pitch of 440 Hz.
At normal speed it passes the samples through.

After a speed change, tick rate change, or late tick, Speaker finishes the queued sound.
A silent interval can follow, up to about 0.4 seconds at quarter speed.

When samples run out, the last value fades to zero within 2 milliseconds.
A new sample ends the fade.
After a pause or device reset, Gemma fades in over the 2 milliseconds before each group’s first block.
Groups on separate clocks can overlap or leave a gap of one frame at a boundary.

Removing a source from a mix also fades its last sample to zero within 2 milliseconds and discards its queued frames.
Restarting a clock clears the queues for all its sources.

## Recording

Save records its Sound input to `.wav`, or combines Sound and Image in `.mp4`.
The film contains only the audio supplied to Save.
Speaker and `write("sound:?append", audio)` provide playback in the editor, an exported program, or a [web page](web_pages.md#audio-playback).

“Save film” and “Save sound” start upstream nodes with a Start input, such as Envelope, unless a cable controls the start.
Save waits for frames that rounding places in the next block and pads only the end of the file.

The [`save` input](io.md#save-and-tape-triggers) triggers recording during playback.
The “Save film” command on the card starts an [exact run](time.md#exact-runs).
