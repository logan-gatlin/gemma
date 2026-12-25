---
after: execute, time
---

# Slow work

After this page you can write nodes that calculate for minutes, load something, or look again every few seconds, while all other nodes go on.

## One word more

```bench nodes/primes place=200000
```

```js nodes/primes#execute
```

This node looks for the two hundred thousandth prime number. That takes longer than a tick, and a node that takes two seconds [is stopped](faults.md#when-a-node-takes-too-long).

The word `async` in front of `execute` changes this. Gemma then runs the function in a thread of its own, beside everything else. It may take as long as it needs, and it may use `await`.

- Until the first result is there, the outputs give [nothing](nothing.md).
- After that they keep the last result until the next one is there.
- While the node works, a lamp shines on it, and `display` gets `busy` as `true`.

`report` works during the run. Here it sends how far the work is, and `display` draws a bar from it.

## When the inputs change meanwhile

A run gets the values that were there when it began. When an input changes during the run, the run is out of date.

Gemma lets it finish, because a late result is better than none, and then starts a new run with the newest values. But it does not wait for ever:

- After 5 seconds it stops the old run.
- When the last finished run took long, it waits four times as long as that one took.
- When it had to stop a run because of this limit, it waits twice as long the next time.
- When somebody changed a setting, it waits only 1 second.

A node with `remembers: true` is not stopped in this way. Only an input of [`restart`](#restart) ends its run early.

A run that only takes long is not stopped, as long as its inputs stay the same.

### restart

A list of inputs that end an outdated run at once.

```js
restart: ["place"],
```

Here nobody wants the prime number for the old place. The new run begins at once.

### signal

Tells a run that it has been stopped.

It is an `AbortSignal`, the same as on a web page. Hand it to things that can be broken off.

```js
const answer = await fetch(address, { signal });
```

You don't need it for a calculation. That one ends by itself together with its thread.

## Look again later

```node nodes/free-memory
```

```js nodes/free-memory#execute
```

An ordinary node runs when an input changes. This one has no inputs, so it would run only once. It asks Gemma for the next run itself.

### againIn(seconds)

Runs the node again after that many seconds.

It counts for one time. A node that wants to go on calls it in every run.

[`watchFile`](files.md#watchfile-path) does the same for a file: it runs the node again when the file changes.

### again

Says whether somebody asked to do the work anew.

It is `true` when the run comes from a key on the face that was made with [`ui.again()`](hands.md#ui-again). The node Load has one. When it is pressed, Load asks the web page again instead of taking its kept copy.

## In a film

When Gemma saves a film, it waits for every run. So each picture has the results that belong to it, however long they take.

### exporting

Says whether a film or a picture is being saved right now.

A node can do without something then that only makes sense on the canvas, such as a second look at a slow server.

### warn(text)

Tells something to the person who saves a film.

The film is saved nevertheless, and the sentence stands under the result. On the canvas `warn` does nothing.

## What is different in the background

- There are no sounds. `createSound`, `openSound` and `listen` stop the node, and so does a sound that comes in on a cable. A sound is [a plan](sound.md#a-sound-is-a-plan) and doesn't need the background.
- `openFilm` and `openLive` stop the node too.
- `play`, `drive` and `saver` are not there, because `speaker`, `drives` and `saves` [don't go with](definition.md#which-fields-don-t-go-together) an `async execute`.
- `remembers: true` gives the node `previous`, `saveState`, `changed` and `rises`, as everywhere. `everyTick: true` is refused, so `tick`, `delta` and their neighbors are missing.
- Up to eight nodes work at the same time. The others wait for their turn.
- Each node has its own thread. When it has had nothing to do for half a minute, the thread ends. Variables at the top of the file are lost with it.

## Only when there is much to do

### heavy

Says from how many bytes on a plain node works in the background.

```js
heavy: 200_000,
```

Some work is quick for a short text and slow for a long one. A short one belongs into the tick, so that the result is there at once. With `heavy` a plain `execute`, without `async`, moves to the background when its inputs are at least that large.

## Work that only the face needs

A picture that only the face shows doesn't have to be made in `execute`. [`preview`](faces.md#preview) makes it, and only while somebody looks at the node.
