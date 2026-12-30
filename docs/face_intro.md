# Introduction

A node’s face shows its values and responds to the mouse.
The same number can appear in a [field](display_and_fields.md#field), on a [knob](display_and_fields.md#knob), or on a meter drawn on a [canvas](canvas.md).

Gemma builds a standard face from the node’s ports and constructor arguments.
The optional [`display`](display_and_fields.md#display) method returns a [box](boxes.md) for the whole card.
It can combine controls, drawings, and [mouse handlers](press_and_drag.md) in a custom layout.
