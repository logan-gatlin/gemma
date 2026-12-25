---
after: ports, execute
---

# Settings

After this page you can give a node values of its own, say which of them are allowed, and tell somebody who types a wrong one what is wrong with it.

## Values that belong to the node

```bench nodes/seat
```

This node takes nothing in. What it gives out is chosen on its face.

```js nodes/seat#config
```

`config` names every setting and gives its first value. A new node on the canvas begins with these. A setting can hold a number, a text, `true` or `false`, `null`, a list or a plain object.

A setting has no port. That is the difference to an input with a value of its own, such as `input(number(), 12)`. A cable can take the place of an input's value. A setting changes only on the node itself.

[`execute`](execute.md#config) can read the settings but not change them. It runs again when one of them has changed.

## What is allowed

### validate

Says what a setting may be, with one rule for each.

```js nodes/seat#validate
```

A rule can be written in three ways.

- **A kind**, such as `color(3)`. [Kinds of values](types.md) shows them all. `choice("Quiet", "Family", "Dining")` allows only these three texts.
- **`integer`** for whole numbers.
- **A function of your own.** It comes [further down](#a-rule-of-your-own).

Not every setting needs a rule. Without one, a number stays a number, a text a text, and `true` or `false` stays one of the two. Lists, objects and `null` are not checked then.

The node Seat has no `display`. Gemma makes its [face](faces.md#a-node-without-a-face-of-its-own) and looks at the rules for it. From the `choice` come three keys, and from `color(3)` comes a field for a color.

An input that holds a value can have a rule too. The rule is asked about the value on the node, not about what a cable brings. A rule with the name of a [group](many-ports.md) counts for each of its inputs.

An input without a value of its own has nothing that a rule could look at. Gemma refuses such a node and says "validate.x: this input has no value of its own to check".

Rules also work when [a function gives the inputs](many-ports.md#ports-that-follow-a-setting). But then Gemma doesn't notice a rule whose name belongs to nothing.

### integer({ min, max })

A rule for whole numbers.

Both ends can be left out. The rule writes its sentence by itself:

> This needs a whole number from 1 to 40

## A rule of your own

```bench nodes/match text=gemma
```

This node asks if a text fits a pattern. Not every text is a pattern: in `([a` two brackets are never closed.

```js nodes/match#validate
```

The rule is a function that gets the value. When the value can't be used, it throws a sentence. Otherwise it does nothing.

`new RegExp` stops by itself when it can't read a pattern. Its own words are for programmers, so the rule catches them and throws others.

A rule sees only its own setting. When two settings don't go together, `execute` can [stop with a sentence](faults.md) instead.

A rule gives nothing back. When it does, for example because somebody wrote `text => text.length > 0`, Gemma refuses the node.

### Say where in a text

```node nodes/numbers
```

The text of this node can have many lines. Only one of them may be wrong.

```js nodes/numbers#validate
```

Such a rule throws an object. `message` is the sentence, and `place` is the line and the letter in it. Both are counted from 1.

A click on the pencil opens the text in a large window. Gemma asks the rule while somebody types there. It draws a red line under the place and writes "Line 3" in front of the sentence.

### Ask something that takes time

A rule can be an `async` function. Such a rule is asked while somebody types in the large window, and once for the saved value when its node is on the screen. When the saved value has a mistake, the node shows it. The rule is not asked when the node runs.

The node Shader checks its code like this. The graphics card reads the code to find out if it is right, and that takes a moment.

## When a value is not allowed

What happens then depends on the way the value came.

**Somebody types it.** The field shows an orange line under the text. After Enter it goes back to the old value, and the sentence of the rule stands beside it with the name of the node: "Seat: This needs a whole number from 1 to 40".

**It is in the file of the project.** The project opens all the same. The setting gets its first value, and Gemma says "Left out 1 setting that no longer fits."

**You change the code of the node.** When an old value doesn't fit into the new code, the first value takes its place. Gemma keeps the old one aside while the project is open. Change the code back, and it is there again.

## Begin with the value of an input

```bench nodes/beat-length
```

Pull a cable out of an input, let go, and choose a node in the library. The new node begins with the value that the input held, so nothing changes at first.

Gemma does this by itself when the node has a setting with the same name as its output. In a node that gives a picture it is the setting with the name of the input instead, such as its size. This node has only a tempo and gives a time. So it says how one follows from the other:

```js nodes/beat-length#settingsFor
```

In front of an input that held 0.5 seconds, the tempo becomes 120.

### settingsFor

Gives the settings with which a node gives a certain value.

Gemma asks it when the node is chosen for an input that holds a value. It gets this value as `value` and gives back settings, as an [action](hands.md#actions) does. With `null` or `{}` Gemma looks for a setting of the same name. When it throws a sentence, Gemma shows it, and the node keeps its first values. A [variant](order.md#variants) keeps the settings that it brings along.

## Settings only for the eye

```graph
words: Text text="Boil the water, Add the tea, Wait"
split: Split Text at=Mark mark=", "
recipe: nodes/recipe
words.text -> split.text
split.parts -> recipe.steps
```

Recipe shows one text out of a list. The two keys turn the pages.

### view

The settings that change only what the face shows.

```js nodes/recipe#view
```

Which page is open makes no difference for a cable. So `view` names the setting `step`, and `execute` does not run when it changes. The setting is saved like the others.

`execute` can't read it. If it tries, the node stops with "config.step: only the face of the node and its actions can read a setting that is listed in view".

## Who changes a setting

- The ready parts of a face, such as `ui.number` and `ui.select`. They are on the page [Parts](parts.md).
- Keys, pulls and typing in your own drawings. They are on the page [Hands](hands.md).
- Whoever edits [`workspace.json`](project.md).
