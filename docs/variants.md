# Variants

A variant saves a node or group under a new name with its settings, files and any nodes you want to bring along.

```plan files
Documents/Gemma/Library/
  Nodes/                        | Nodes for all projects
    breath.js
  Groups/                       | Saved groups
  Variants/
    Breath/                     | Node title
      Asleep/                   | Variant name
        setup.json
        picture.png
        files/                  | Files used by this setup
```

In a [package](packages.md#node-names-in-package-files), use the node’s key instead of its title, for example `variants/breath/Asleep/`. The Scene library keeps Bend and Taper in `variants/deform/Bend/` and `variants/deform/Taper/`. Both are variants of Deform. Put a [demo](shots.md#library-demos) in `demo.json` inside the variant folder.

## Set up the variant

Save the following in `setup.json` for [Breath](index.md). Asleep should start at four breaths a minute with the pace controlled by Number.

```json
{
  "main": "breath",
  "description": "Four slow breaths a minute.",
  "tags": ["calm", "sleep"],
  "nodes": {
    "speed": {
      "kind": "@gemma/basics#number",
      "settings": { "value": 4 }
    },
    "breath": {
      "kind": "breath",
      "inputs": { "pace": "speed.value" }
    }
  }
}
```

Write a small [workspace](workspace.md) with three extra fields. Set `main` to the id of the node or group that gets the variant. Use `description` for a sentence in the library and `tags` for search words.

For a variant with no helper, omit Speed and replace the `inputs` entry on Breath with `"settings": { "pace": 4 }`.

## Include a file

Put the file in `files/` beside `setup.json`. Give its path from the variant folder as a string directly in the node’s `settings`. For [Read text](files.md), use `"settings": { "file": "files/note.txt" }`. Keep the path inside the variant and leave out `..`.

When you save a variant in Gemma, it copies the files chosen for reading into `files/`. Several references to one file share a copy. If two different files have the same name, Gemma numbers the second one. Folders, missing files and files that fail the [picker’s filters](files.md#address) get absolute paths. Empty paths and URLs stay as they are.

When you apply the variant, Gemma copies `files/note.txt` to `assets/note.txt` in the project and changes the setting to `"assets/note.txt"`. If a file there has the same name and contents, Gemma reuses it. If the contents differ, Gemma tries `note 2.txt`, then `note 3.txt` and so on. Gemma treats `Note.txt` and `note.txt` as the same name.

## In the project

A variant leaves existing cables in place. If the user has already connected Pace, applying Asleep keeps that cable and skips the Speed node that would have supplied Pace.

### brought

On each node the variant brings along, Gemma records the id of the main node.

If Pace was free, Speed gets `"brought": "breath"` in `workspace.json`. When the user replaces the variant, Speed leaves too unless the user has edited it.
