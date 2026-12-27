# Sound

A sound holds one tick of stereo audio in `{ samples, rate }`, with `null` for silence.

```js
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

## Count samples

`rate` counts samples per second for each channel. `samples` is a `Float32Array` of values from −1 to 1, alternating left, right, left, right. At 48,000 samples per second, a [fixed step](time.md#exact-runs) of 1/120 second gives 400 stereo pairs and an array length of 800. During live playback the block length follows the elapsed time.

Carry the rounding error from one tick to the next in `fraction`. For example, if two ticks each need 400.4 samples per channel, the first gets 400. Its remaining 0.4 brings the next total to 400.8, which rounds to 401. Rounding each tick on its own would lose a sample.

To change the volume of a sound you receive, [copy the samples](types.md#typed-arrays) before multiplying them by the gain.

Reading the [clock](time.md) runs the node every tick. The [memory](execute.md#memory) keeps `phase`, the fraction of a wave at the start of the next block, so a change of pitch can continue from the same point in the wave.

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

Connect Tone to Audio. The call to `delta()` keeps playback ticking even for two identical blocks. [Append](files.md#replace-or-append) sends each block once. To choose a speaker or read a microphone, see [Devices](devices.md#picture-and-sound).

If the source and speaker run in different groups, see [how sound crosses the boundary of an independent group](groups.md#independent).
