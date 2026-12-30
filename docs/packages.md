# Packages

A package makes nodes available across projects.
The `gemma` field in its `package.json` maps node keys to scripts and organizes them in the library.

## Installation

“Packages” in the library accepts an npm package name, a path, or a `.tgz` archive.
Gemma skips install scripts.
The project’s `package.json` lists its dependencies.
A node can also import code from packages that supply no nodes.

## Package manifest

A package’s manifest describes the package itself.
Paths in `gemma.nodes` are relative to that manifest.
In `libraries/warm-colors/package.json`, the key `warmer` refers to `libraries/warm-colors/warmer.ts`.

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
    "nodes": { "warmer": "./warmer.ts" }
  }
}
```

| Field | Meaning |
| --- | --- |
| `name` | Package name, the part before `#` in a project’s node kind. |
| `peerDependencies` | The version range of the `@gemma/core` peer describes which versions the package supports. |
| `peerDependenciesMeta` | Marks the `@gemma/core` peer as optional. |
| `gemma.name` | Title in the library. |
| `gemma.nodes` | Node keys and paths to their scripts. Keys cannot contain `#`, `/`, or `\`. |
| `gemma.groups` | Library headings and the node keys under each heading. |

## Node names in package files

In the package’s own [variants](variants.md), [demos](shots_and_demos.md#library-demos), and [shot states](shots_and_demos.md), a bare `kind` resolves to a key in `gemma.nodes`.
In a [project workspace](workspace.md#kind), a bare `kind` identifies a local file.

| Context | Reference to Warmer |
| --- | --- |
| Within Warm colors | `"kind": "warmer"` |
| In a project or another package | `"kind": "warm-colors#warmer"` |

## Project manifest

The project’s root `package.json` lists the package as a dependency.
The `workspaces` pattern identifies local packages, and `workspace:*` selects the local copy of Warm colors.
Downloaded dependencies live in `node_modules`.

```json
{
  "name": "gemma-project",
  "type": "module",
  "private": true,
  "workspaces": ["libraries/*"],
  "dependencies": { "warm-colors": "workspace:*" }
}
```

## Package nodes

Package scripts have the same [default export](node_intro.md) as local nodes.
The Warmer script blends the input color toward orange, preserving opacity.
Amount 0 preserves the original color and Amount 1 gives orange.

```ts drawn
import type { Color, Percent } from "@gemma/core";

type Row = { ink: Color | null; amount: Percent | null };
type Result = { result: Color | null };

export default class Warmer {
  static meta = {
    name: "Warmer",
    description: "Shift a color toward orange.",
    tags: ["color", "tint"],
  };
  ink: Color = [1, 1, 1, 1];
  amount = 0.5;
  execute(given: readonly Row[]): Result[] {
    return given.map(({ ink, amount }) => {
      if (ink === null || amount === null) return { result: null };
      const [r, g, b, a] = ink;
      const toward = (n: number, warm: number) => n + (warm - n) * amount;
      return { result: [toward(r, 1), toward(g, 0.5), toward(b, 0), a] as const };
    });
  }
}
```

A [workspace entry](workspace.md#node-entries) identifies the package and node key separately from the instance’s id and saved values.

```json
{
  "nodes": {
    "test": { "kind": "warm-colors#warmer", "values": { "amount": 1 } }
  }
}
```

## Ready-made groups

A package can also contain saved [groups](groups.md).
A group saved under `Documents/Gemma/Library/Groups/Chart/` has the same directory layout as `groups/Chart/` at a package’s root.
Both contain `setup.json`, `picture.png`, and any [bundled files](variants.md#files).
The `main` field in [`setup.json`](variants.md#variant-setup) identifies the group.

The library lists saved groups under the package’s own heading.
The manifest’s `gemma.groups` field controls headings for individual nodes.
