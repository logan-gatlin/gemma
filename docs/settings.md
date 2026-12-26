---
after: ports, execute
---

# Settings

After this page you can give a node values of its own, say which of them are allowed, and tell somebody who types a wrong one what is wrong with it.

## Values that belong to the node

```bench nodes/seat
```

This node takes nothing in. What it gives out is chosen on its face.

```js nodes/seat#settings
```

`settings` names every setting with its type and its first value. A new node on the canvas begins with these. A setting can hold a number, a text, `true` or `false`, `null`, a list or a plain object.

A setting has no port. That is the difference to an input with a value of its own, such as `input(number(), 12)`. A cable can take the place of an input's value. A setting changes only on the node itself.

[`execute`](execute.md#config) can read the settings but not change them. It runs again when one of them has changed.

### setting(type, value, words, { label, check })

Says what a setting may be, and with which value it begins.

Everything is the same as for an [`input`](ports.md#input-type-value-words-label-check). Without a value it begins with `null`. A setting and an input can't share a name.

The node Seat has no `display`. Gemma makes its [face](faces.md#a-node-without-a-face-of-its-own) and looks at the types for it. From the `choice` come three keys, and from `color()` comes a field for a color.

`settings` can be a function, like [`inputs`](many-ports.md#ports-that-follow-a-setting).

## A rule of your own

```bench nodes/match text=gemma
```

This node asks if a text fits a pattern. Not every text is a pattern: in `([a` two brackets are never closed.

```js nodes/match#settings
```

`check` is a function that gets the value. It is asked about what somebody types and about what stands in the file, not about what a cable brings. When the value can't be used, it throws a sentence. Otherwise it does nothing.

`new RegExp` stops by itself when it can't read a pattern. Its own words are for programmers, so the rule catches them and throws others.

A rule sees only its own setting. When two settings don't go together, `execute` can [stop with a sentence](faults.md) instead.

A rule gives nothing back. When it does, for example because somebody wrote `text => text.length > 0`, Gemma refuses the node.

### Say where in a text

```node nodes/numbers
```

The text of this node can have many lines. Only one of them may be wrong.

```js nodes/numbers#settings
```

Such a rule throws an object. `message` is the sentence, and `place` is the line and the letter in it. Both are counted from 1.

A click on the pencil opens the text in a large window. Gemma asks the rule while somebody types there. It draws a red line under the place and writes "Line 3" in front of the sentence.

### Ask something that takes time

A rule can be an `async` function. Such a rule is asked while somebody types in the large window, and once for the value in the file. A film waits for the answer. On the canvas the node runs with the value until the answer comes.

The node Shader checks its code like this. The graphics card reads the code to find out if it is right, and that takes a moment.

## When a value is not allowed

What happens then depends on the way the value came.

**Somebody types it.** The field shows an orange line under the text. After Enter it goes back to the old value, and the sentence stands beside it with the name of the node.

**It is in the file of the project.** The project opens all the same. The node runs with the first value of the setting and shows the sentence. The file keeps what stands there until somebody changes the setting.

**You change the code of the node.** When an old value doesn't fit into the new code, the first value takes its place. Gemma keeps the old one. Change the code back, and it is there again.

## Begin with the value of an input

Pull a cable out of an input, let go, and choose a node in the library. The new node begins with the value that the input held, so nothing changes at first.

Gemma does this by itself when the node has a setting with the same name as its output.

## Who changes a setting

- The ready parts of a face, such as `ui.number` and `ui.select`. They are on the page [Parts](parts.md).
- Keys, pulls and typing in your own drawings. They are on the page [Hands](hands.md).
- Whoever edits [`workspace.json`](project.md).
