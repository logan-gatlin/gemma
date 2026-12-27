# Sound

A `sound()` port carries a block of stereo samples for one tick. To hear this node, connect Tone to Speaker and press Play.

```js drawn {"at":0.04}
import { delta, input, number, sound } from "@gemma/core";

export default {
  name: "Test tone",
  inputs: { pitch: input(number({ min: 0, unit: "Hz" }), 440) },
  outputs: { tone: sound() },
  execute({ pitch }, { phase = 0, fraction = 0 }) {
    if (pitch === null) return null;
    const rate = 48000;
    const total = delta() * rate + fraction;
    const count = Math.round(total);
    const samples = new Float32Array(2 * count);
    const step = pitch / rate;
    for (let i = 0; i < count; i++) {
      const sample = 0.1 * Math.sin(2 * Math.PI * (phase + i * step));
      samples[2 * i] = sample;
      samples[2 * i + 1] = sample;
    }
    return {
      tone: { samples, rate },
      phase: (phase + count * step) % 1,
      fraction: total - count,
    };
  },
};
```

Change Pitch from 440 to 660 Hz. You should hear the tone rise without a click.

## Count samples

Return `{ samples, rate }` on the output. One **frame** is a pair of samples, one for the left ear and one for the right.

| Field | What to supply |
| --- | --- |
| `rate` | Frames per second, a positive whole number. Gemma uses 48,000 for its sound devices. |
| `samples` | A `Float32Array` of even length. Put the left sample at `2 * i` and the right at `2 * i + 1` for frame `i`. |

At 48,000 frames per second, a [fixed step](time.md#exact-runs) of 1/120 second gives 400 frames and an array length of 800. During live playback the block length follows the elapsed time. A block can end up to two frames before or after the rounded end of its tick.

Carry the rounding error from one tick to the next in `fraction`. If two ticks each need 400.4 frames, the first gets 400. Its remaining 0.4 brings the next total to 400.8, which rounds to 401. Rounding each tick on its own would lose a frame.

Keep `phase` in [memory](execute.md#memory) too. It counts turns of the wave. At 440 Hz each frame advances by `440 / 48000` of a turn. Keeping the fraction of a turn lets the next block continue where the last one ended, even when Pitch changes.

Use `null` for silence. An empty array of samples lasts zero seconds. If you [omit the output](execute.md#execute), it keeps its previous block. A node that reads it every tick can then play that block again.

## Mix sounds

To change the volume of a sound you receive, [copy the samples](types.md#typed-arrays) before multiplying them by the gain. A gain of 0.5 halves each sample. Keep the rate and the number of frames.

Use −1 to 1 for the full range of a sample. A mix can go beyond that range on a cable. The speaker and Save clip each sample to that range and take `NaN` and infinities as zero.

Sound Mix keeps the rate if all inputs agree. If they differ, it mixes at 48,000 frames per second.

Suppose two inputs to Sound Mix bring 400 and 401 frames. The node mixes 400 and keeps the extra frame for the next tick. If the next blocks hold 400 and 399 frames, it can mix 400 again. Math handles the same difference in the same way.

If an input falls behind by more than rounding can explain, the missing time is silent. If too many frames pile up, Gemma drops the excess and reports it on the card.

## Play each block once

```js
import { delta, sound, write } from "@gemma/core";

export default {
  name: "Play",
  inputs: { audio: sound() },
  execute({ audio }) {
    if (audio === null) return;
    delta();
    write("sound:?append", audio);
  },
};
```

To try your own speaker, connect Tone to Audio and disconnect the library Speaker. The call to [`delta()`](time.md#delta) keeps Play running even for two identical blocks. [Append](files.md#replace-or-append) sends both. Without it, `write` sends a changed value once.

If one call to `execute` appends two half blocks to the same speaker, the second follows the first. Different nodes and different [list items](lists.md) that append to the same speaker play together. A sleeping node sends nothing.

`true` means Gemma accepted the block for playback. The sound may still be waiting for the device. `write` returns `false` for an empty block, a missing output, a repeated value it skips or a release with `null`. It also returns `false` during a rehearsal or a film. To choose an output or read a microphone, see [Devices](devices.md#picture-and-sound).

If your node starts playing only after a visitor presses a button, see [Play sound on cue](web.md#play-sound-on-cue) to make sure the web page includes it.

## When a change takes effect

During Play the block covers the time that just passed. Test tone uses the current pitch for that whole block. In library nodes such as Tone, a new value reaches back at most one ordinary tick and never more than 20 milliseconds.

For example, at 100 ticks per second, if a tick takes 30 milliseconds, Tone keeps the old pitch for the first 20. A [MIDI note](devices.md#messages) that changes the pitch can sound up to one ordinary tick earlier in Play than in a film.

In a film or when you press Step, the block starts at the current project time. A new value takes effect from the start of the block, including the first block at time zero.

## Start in the middle

Gemma first runs as many whole ticks as fit before the chosen time. This is a [rehearsal](files.md#write). Tick zero takes no sound. At 100 ticks per second, if you start at 3.404 seconds, the rehearsal runs through 3.400 seconds. The first live `delta()` includes the remaining 0.004 seconds.

Playback begins at the time you chose. The speaker skips anything before it. A script that counts frames with `delta()`, like Test tone, can miss its first step after a rehearsal. It continues from there without losing another step.

## Between independent groups

Send `{ samples, rate }` over a cable or [channel](files.md#channels) between [independent groups](groups.md#independent). When the first frames arrive, Gemma puts one ordinary tick of silence before them. It then splits or joins blocks to fit the receiving ticks. Each frame arrives once, in order.

If you put the sound in a list or another record, or add fields to the sound itself, each value crosses whole, one per receiving tick. If the reader falls too far behind, Gemma reports a fault.

## Change playback speed

Keep counting frames in project time. At half speed, Test tone still makes 440 cycles per project second at its starting pitch. The speaker fits the sound to real time and you still hear 440 Hz. At normal speed it passes the samples through.

If the speed or tick rate changes, or a tick comes too late, the speaker finishes the sound it has. You may hear silence until the next sound is ready, up to about 0.4 seconds at quarter speed.

When the speaker runs out of samples, its last value fades to zero within 2 milliseconds. A new sample ends the fade. After an interruption such as a pause or a device reset, Gemma fades in over the 2 milliseconds before each group’s first block. Two groups have separate clocks. Where one ends and the next starts, they can overlap or leave a gap of one frame.

If you remove a source from a mix, its last sample fades out the same way. Gemma discards any frames still waiting from that source. Restarting a clock clears the waiting frames for all its sources.

## Record sound

Connect Tone to the Sound input of Save and choose a `.wav` file. For a film, choose `.mp4` and also connect Image. Only the sound you connect to Save goes into the film. “Save film” and “Save sound” start every node that leads to Sound and has a Start input, such as Envelope, unless you start one of them with a cable. Speaker and `write("sound:?append", audio)` play in the editor, in an exported program or on a [web page](web.md#play-sound).

Save waits for frames that fall in the next block because of rounding. It pads the sound only at the end of the file. See [how to start Save from a cable](files.md#start-save-or-tape-from-a-cable) and [how to save a film](time.md#exact-runs).
