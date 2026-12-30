# Introduction

A project is a folder.
Its [`workspace.json`](workspace.md) file records which nodes are on the canvas, where they sit, how they connect, and the values entered for fields and constructor arguments.
Opening a project creates fresh instances and starts the clock at zero.

Two copies of [Minutes](properties.md) are separate instances of the same class.
Each has its own fields and cables.
One can receive four minutes from a Number node while the other receives a duration from a timer.

A [variant](variants.md) saves a particular configuration of a node or [group](groups.md).
A [package](packages.md) makes node definitions available across projects.
