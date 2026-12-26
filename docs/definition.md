---
after: make-a-node, ports, types
---

# The parts of a node

After this page you know every field that a node can have, and where to read more about it.

A node is one file with one object. The file gives the object to Gemma with `export default`.

```node nodes/breath pace=12
```

```js nodes/breath
```

Everything above the object is ordinary JavaScript: imports, constants, small functions. Gemma reads only the object.

Not one field has to be there. An empty object is a node too, only without ports and without work.

## What it says about itself

### name

The title of the node.

Without it the node is called like its file.

### description

One sentence that says what the node does.

It stands beside the node in the library, and the search looks into it.

### tags

A list of other words under which the search finds the node.

```js
tags: ["wave", "slow", "calm"],
```

Good words are those that somebody would type who doesn't know the name. The words that fit best come first. The very first one counts like a second name.

### icon

The sign of the node, as the text of an SVG picture.

The signs that come with Gemma are drawn on a square of 18 × 18. A line with the color `currentColor` gets the accent color of the node. Without an icon the node has a diamond.

### accent

The color of the sign, written as `"#ffb45f"`.

## All fields

| Field | What it is | Page |
| --- | --- | --- |
| `name`, `description`, `tags` | how the node is called and found | above |
| `icon`, `accent` | its sign and its color | above |
| `inputs` | the ports on the left, or a function that gives them | [Ports and cables](ports.md#input-kind-value-words-role) |
| `outputs` | the ports on the right, or a function that gives them | [Ports and cables](ports.md#output-kind-words) |
| `labels` | other words for ports and for the title | [Ports in any number](many-ports.md#labels) |
| `when` | when a port or a setting is of use | [Ports in any number](many-ports.md#when) |
| `config` | the settings and their first values | [Settings](settings.md) |
| `validate` | what a setting may be | [Settings](settings.md#validate) |
| `settingsFor` | the settings with which it gives a certain value | [Settings](settings.md#settingsfor) |
| `view` | the settings that change only the look of the face | [Settings](settings.md#view) |
| `execute` | the work | [Execute](execute.md) |
| `remembers` | whether it knows its last run | [Memory](memory.md) |
| `everyTick` | whether it runs on every tick | [Memory](memory.md#everytick) |
| `delay` | the input that says how long each result waits | [Memory](memory.md#delay) |
| `connect` | a connection to something outside | [Live connections](live.md) |
| `inFilm` | whether a node with `connect` works in a film | [Live connections](live.md#infilm) |
| `restart` | the inputs that stop a slow run at once | [Slow work](background.md) |
| `heavy` | from which size on it works in the background | [Slow work](background.md) |
| `speaker` | whether it plays sounds | [Sound](sound.md#speaker) |
| `saves` | whether it writes files | [Files and devices](files.md#write-a-file) |
| `downloads` | the files that it downloads once | [Files and devices](files.md#downloads) |
| `drives` | whether it turns devices | [Files and devices](files.md#turn-a-device) |
| `window` | that it shows its picture on a monitor | [Files and devices](files.md#window) |
| `camera` | that other programs see its picture as a camera | [Files and devices](files.md#camera) |
| `channel` | whether it sends on a channel or listens to one | [Order on the canvas](order.md#channel) |
| `lasts` | the port that says how long a film of it is | [Exported films](films.md) |
| `instead` | the setting that takes the place of some cables in a film | [Exported films](films.md#instead) |
| `ahead` | the input that goes through a run which is worked out first | [Memory](memory.md#ahead) |
| `display` | the face | [The face of a node](faces.md#display) |
| `preview` | what only the face needs | [The face of a node](faces.md#preview) |
| `actions` | what happens when a hand does something | [Hands](hands.md) |
| `types` | the types of the state, the report and what an action gets; Gemma itself doesn't read it | [In TypeScript](#in-typescript) |

## In TypeScript

### node(definition)

Gives the object back as it is. In a file that ends in `.ts` it tells TypeScript what the object is.

```js
export default node({
  inputs: { pace: input(number(), 12) },
  outputs: { level: output(number()) },
  execute: ({ inputs }) => ({ level: inputs.pace === null ? null : inputs.pace / 60 }),
});
```

TypeScript then knows from `inputs` that `inputs.pace` is a number or `null`, and from `outputs` that `level` has to be one.

## Which fields don't go together

Some fields want opposite things. Gemma refuses the file and says which.

- A node with `connect` goes without `remembers`, `everyTick` and `delay`, and its `execute` can't be `async`.
- `inFilm` is only for a node with `connect` and `execute`.
- `everyTick`, `delay`, `speaker`, `drives` and `saves` don't go with an `async execute`. Another node can do this part. Connect a Delay, a Speaker or a Save to an output, or a node of your own without `async`.
- `restart` is only for an `async execute`.
- `heavy` is only for a plain node. It doesn't go with `remembers`, `everyTick`, `connect`, `delay`, `speaker`, `drives` and `saves`, and not with an `async execute`.

## A field that doesn't exist

A field with a wrong name is a fault, not a field that nobody reads. When the name is close to a real one, Gemma asks.

```repair repairs/no-such-field
Gemma refuses this file and says `evryTick: unknown property. Did you mean everyTick?`.
One letter is missing in the name of a field.
```
