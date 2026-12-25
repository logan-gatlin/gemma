---
after: execute, light
---

# Sound

After this page you can write nodes that make a sound, change one, play a file, and measure how loud it is.

## A sound is a plan

```bench nodes/hum pitch=220
```

```js nodes/hum#execute
```

This node does not calculate any sound waves. It says what should be heard: a tone with this pitch. Gemma makes the sound from it, 48,000 values a second, beside everything else.

So `execute` doesn't have to be quick enough for sound. It runs when the pitch changes, and the tone glides to the new pitch.

To hear it, connect it with the node Speaker.

```graph
hum: nodes/hum pitch=220
speaker: Speaker
hum.sound -> speaker.sound0
```

### createSound(kind, options)

Makes a sound that can go on a cable of the kind `sound()`.

It works only in `execute`, and not in the [background](background.md). These are the kinds.

| Kind | Options | What it is |
| --- | --- | --- |
| `"tone"` | `tone`: `"sine"`, `"triangle"`, `"saw"` or `"square"`; `frequency` in hertz | one tone |
| `"noise"` | | a hiss |
| `"clip"` | `file`, `position` in seconds, `loop` | a sound file |
| `"input"` | `device` | a microphone; `""` is the one that the computer uses |
| `"mix"` | `from`, `levels` | several sounds together |
| `"product"` | `from` | several sounds multiplied |
| `"filter"` | `from`; `pass`: `"low"`, `"high"`, `"band"` or `"notch"`; `frequency` in hertz; `resonance` | a sound without some of its pitches |
| `"echo"` | `from`, `time` in seconds, `feedback` from 0 to 1 | a sound that repeats |
| `"room"` | `from`, `size` in meters, `duration` in seconds | a sound in a room, where it lingers for that long |
| `"pan"` | `from`, `position` from -1 for left to 1 for right | a sound at the side |

`from` is a sound, or a list of sounds. A `null` in the list is silence. An effect that gets no sound gives `null`. A number that is `null` counts as 0.

## Change a sound

```node nodes/muffle cut=400
```

```js nodes/muffle#execute
```

A sound that comes in goes into `from` of the next one. So sounds are put together like the nodes on the canvas.

`"low"` lets the low pitches through, up to `frequency`. With a `resonance` of 0.7 the filter cuts evenly. More makes the pitches around `frequency` stand out.

## Mix sounds

```bench nodes/chord pitch=220
```

```js nodes/chord#execute
```

`levels` says how loud every sound is in the mix. 1 leaves it as it is, 0 is silence, and 2 is twice as much. Without `levels` everything stays as it is.

The levels go by the places in `from`. When one of the sounds is `null`, the others keep their own levels.

Everything between -1 and 1 can be heard clean. One tone goes up to 0.25, so there is room for a few of them.

## Which sound is which

`execute` calls `createSound` in every run. Still the tone goes on and does not start anew. Gemma sees that the first sound of this run is the first sound of the last one, and only changes its numbers.

It goes by the order. When a node makes once three sounds and then two, the order is no longer enough.

```node nodes/swarm
```

```js nodes/swarm#execute
```

`key` is a name for a sound. The sound with the same name in the next run is the same sound. When a number of the list goes away here, the other tones go on without a crack.

When a node works through a [list](lists.md), every item has its own sounds. Names are not needed for that.

## Play a file

```node nodes/play-file
```

```js nodes/play-file#execute
```

### openSound(path)

Opens a sound file and tells how long it is.

The path begins in the folder of the project. Reading takes a moment. Until then `openSound` gives `null`, and `execute` runs again when the file is there. `file.seconds` is the length. `file.shape` is a list of how loud the file is from beginning to end, for a face that wants to draw it. When the file can't be read, `openSound` stops the node with a sentence.

A clip is at a `position`. When the position moves on with the time, the clip plays. When it moves twice as fast, the clip plays twice as fast. When it moves back, the clip plays backwards. When it stands still, or is `null`, nothing is heard.

`loop: true` says that the end goes over into the beginning.

## Measure a sound

```graph
hum: nodes/hum pitch=220
loudness: nodes/loudness
hum.sound -> loudness.sound
```

```js nodes/loudness#execute
```

### listen(sound)

Gives the last sixth of a second of a sound as numbers.

`samples` holds the numbers from -1 to 1. Left and right take turns: the first is left, the second is right, and so on. The newest stand at the end. `rate` says how many there are in a second for each side. In the first moment `rate` is 0, because nothing was heard yet. For `null` it gives `null`.

A node that listens runs on every tick. Nobody has to hear the sound. It can also be measured when no Speaker is connected.

### describeSound(sound)

Gives the plan of a sound as an object.

For the sound of Muffle, `describeSound(inputs.sound)` gives this:

```js
{
  kind: "filter",
  pass: "low",
  frequency: 400,
  resonance: 0.7,
  from: [{ kind: "tone", tone: "triangle", frequency: 220 }],
}
```

With it a node can build the same sound again, for example several times and at different moments. The node Strike does that.

## Play it

```node nodes/loudspeaker
```

```js nodes/loudspeaker#execute
```

### speaker

`speaker: true` lets a node play sounds.

### play(sound, device)

Plays a sound until a run of the node does not call it any more.

`device` is the name of a loudspeaker. Without it, or with `null`, the sound comes out where all sounds of the computer come out. Everything that is played also goes into the [film](films.md), when one is saved.
