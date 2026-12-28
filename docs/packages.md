# Packages

To share nodes between projects, list their scripts in the `gemma` field of a JavaScript package.

## Install a package

In the library, open “Packages” and give an npm name, a path or a `.tgz` archive. Gemma skips install scripts. Project dependencies go in the project’s `package.json`. You can import code from a dependency even if it has no nodes.

## Make a package in a project

Create `libraries/warm-colors/` in the [project folder](workspace.md). Put this node in `libraries/warm-colors/warmer.js`.

```js drawn
import { color, input, number } from "@gemma/core";

export default {
  name: "Warmer",
  description: "Shift a color toward orange.",
  inputs: {
    ink: input(color(), [1, 1, 1, 1]),
    amount: input(number({ min: 0, max: 1, unit: "%" }), 0.5),
  },
  outputs: { result: color() },
  execute({ ink, amount }) {
    if (ink === null || amount === null) return null;
    const warm = [1, 0.5, 0, ink[3]];
    const result = ink.map((n, i) => n + (warm[i] - n) * amount);
    return { result };
  },
};
```

## Package manifest

Save this as `libraries/warm-colors/package.json` beside the node.

```json
{
  "name": "warm-colors",
  "version": "0.1.0",
  "type": "module",
  "description": "Shift colors toward firelight.",
  "peerDependencies": { "@gemma/core": "^0.1.0" },
  "peerDependenciesMeta": { "@gemma/core": { "optional": true } },
  "gemma": {
    "name": "Warm colors",
    "groups": { "Move a color": ["warmer"] },
    "nodes": { "warmer": "./warmer.js" }
  }
}
```

| Field | Meaning |
| --- | --- |
| `name` | Package name, the part before `#` in a project. |
| `peerDependencies` | The version of `@gemma/core` tells which Gemma the package supports. Mark the peer optional as shown. |
| `gemma.name` | Title in the library. |
| `gemma.nodes` | Node keys and paths to their scripts. Keep `#`, `/` and `\` out of the keys. |
| `gemma.groups` | Library headings and the keys under each one. |

## Node names in package files

In a package’s own [variants](variants.md), [demos](shots.md#library-demos) and [shot states](shots.md), a bare `kind` names a key in its `gemma.nodes`. Inside Warm colors, use `"kind": "warmer"`. In a [project](workspace.md#kind), that would mean a local file in `nodes/`. Use `"kind": "warm-colors#warmer"` there to get the package node.

## Project manifest

Add the local package to `package.json` at the root of the project. In an existing file, keep your other dependencies.

```json
{
  "name": "gemma-project",
  "type": "module",
  "private": true,
  "workspaces": ["libraries/*"],
  "dependencies": { "warm-colors": "workspace:*" }
}
```

`workspace:*` selects the package in the project. Downloaded dependencies live in `node_modules`.

## Check the package

Use this [workspace](workspace.md) in the same project. The key after `#` matches an entry in `gemma.nodes`.

```json
{
  "nodes": {
    "test": { "kind": "warm-colors#warmer", "settings": { "amount": 1 } }
  }
}
```

Result should be orange. Set Amount to 0 and it should match Ink. To distribute more with the node, add [shots or a demo](shots.md) or a [variant](variants.md).

## Ready-made groups

To include a [group](groups.md) called Chart, copy the contents of `Documents/Gemma/Library/Groups/Chart/` into `groups/Chart/` at the root of the package. Keep `setup.json`, `picture.png` and any [files the group uses](variants.md#include-a-file) together. In [`setup.json`](variants.md#set-up-the-variant), `main` names the group.

The group appears in the library under the package’s own heading. For example, you’ll find Chart under Graphics. The `gemma.groups` field in `package.json` only arranges nodes under headings in the library.
