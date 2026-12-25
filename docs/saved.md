---
after: make-a-node, time
---

# What is saved

After this page you know what is still there when you open a project again, and where to put a value that has to last.

## Gemma saves by itself

You don't have to save. Gemma writes every change to `workspace.json`.

## What stays

- the nodes, their places, and the cables,
- the settings of every node,
- the value of every input that you set on the node,
- the groups, the channels and the control panel,
- the part of the canvas that you looked at last.

## What does not stay

- the values on the cables. They are calculated again.
- what a node keeps in its [memory](memory.md). A counter begins at its first number again.
- the time. A project begins at tick 0 when it is opened.
- a button that is held down.
- the steps that Ctrl+Z goes back.

## Where a node puts a value that has to last

A value that a person chose belongs into a [setting](settings.md). Settings are saved, they can be undone, and they travel with the node when it is copied.

`execute` can read settings but not change them. Only a hand on the node changes them, through [an action](hands.md) or a control. So a project that runs all night does not change by itself.

A value that a node found out belongs into the memory, or into a file. The node Save writes files.

## Only what was changed

The file holds only the settings that somebody changed. All others come from the code of the node. So when you change the first value of a setting in the code, every node that nobody touched follows, and the others keep their value.
