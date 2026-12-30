# Variants

A variant is a named configuration of a node or group.
It can include [constructor arguments](properties.md#constructor-arguments), field values, connected helper nodes, and files.
Applying a variant preserves existing input cables.

```plan files
Documents/Gemma/Library/
  Nodes/                        | Nodes for all projects
    minutes.ts
  Groups/                       | Saved groups
  Variants/
    Minutes/                    | Node title
      Tea/                      | Variant name
        setup.json
        picture.png
        files/                  | Files used by this setup
```

In the personal library, the parent folder takes the node’s title.
A [package](packages.md#node-names-in-package-files) uses its node key.
For example, the Scene package stores Bend and Taper under `variants/deform/Bend/` and `variants/deform/Taper/`.
An optional [library demo](shots_and_demos.md#library-demos) lives in `demo.json` inside the variant folder.

## Variant setup

The `setup.json` file describes a small [workspace](workspace.md).
The `main` field identifies the node or group that receives the variant.
The library uses `description` for the summary and `tags` for search.

```json
{
  "main": "timer",
  "description": "A four-minute steep.",
  "tags": ["tea", "duration"],
  "nodes": {
    "amount": {
      "kind": "@gemma/basics#number",
      "values": { "value": 4 }
    },
    "timer": {
      "kind": "minutes",
      "inputs": { "minutes": "amount.value" }
    }
  }
}
```

Tea supplies four minutes to [Minutes](properties.md) through a Number node.
A node placed from a variant takes the variant’s name.
For [Frame](io.md#hiding-ports), `"values": { "shape": "Free", "height": 80 }` selects the two-input layout and sets its initial Height.

## Files

The `files/` folder sits beside `setup.json`.
A file input contains a path relative to the variant folder.
For [Read text](io.md#files), the entry is `"values": { "file": "files/note.txt" }`.
A bundled path stays inside the variant and cannot contain `..`.

| Source when saving | Stored reference |
| --- | --- |
| File selected for reading | A copy in `files/`. References to the same file share a copy. Distinct files with the same name get numbered copies. |
| Folder, missing file, or file outside the [picker’s filters](io.md#address) | Absolute path. |
| Empty path or URL | Original value. |

Applying the variant copies `files/note.txt` to `assets/note.txt` in the project and updates the file input.
Gemma reuses an existing file with the same name and contents.
For different contents it tries `note 2.txt`, then `note 3.txt`, and so on.
Name comparisons ignore case.

## In the project

If Minutes already has a cable on its input, the existing cable takes precedence and Gemma skips the Number node that Tea would have supplied.

### brought

Identifies the main node on each helper added by the variant.

For a main node with id `timer`, the helper’s entry in `workspace.json` includes `"brought": "timer"`.
Replacing the variant removes an untouched helper.
An edited helper stays in the project.
