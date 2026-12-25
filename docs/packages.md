---
after: project, definition
---

# Packages

After this page you can use nodes of other people, put your own nodes into a package, and give that package away.

A package is a folder with nodes and a file `package.json` that names them. It is an ordinary package for JavaScript, as npm and Bun know it. All nodes that come with Gemma lie in such packages too: `@gemma/basics`, `@gemma/math` and so on.

## Add a package

Open the library with Tab and press "Packages" beside the list of nodes. "Add a package" takes one of three things:

- the name of a package on npm,
- a folder on your computer,
- an archive that ends in `.tgz`.

[Bun](https://bun.sh) downloads the package. Scripts that a package wants to run while it is installed are not run.

The nodes of the package now have a part of their own in the library. In the file of the project such a node is called after the package and after itself:

```json
{ "id": "warm", "kind": "warm-colors#warmer" }
```

A package does not need to have nodes. The nodes of the project can import anything that is in a package, as in any other JavaScript project.

## The package.json of a project

A project gets a `package.json` with its first package.

```json
{
  "name": "gemma-project",
  "type": "module",
  "private": true,
  "workspaces": ["libraries/*"],
  "dependencies": { "warm-colors": "workspace:*" }
}
```

- `dependencies` names the packages that the project uses. `workspace:*` means that the package lies in the project itself.
- `workspaces` says where such packages lie.

Downloaded packages lie in the folder `node_modules`. It does not have to be sent along with a project. When you open a project without it, Gemma downloads the packages again. Until a package is there, its nodes stand on the canvas and say what is missing: "Restore warm-colors#warmer in Packages to resume this node." "Restore packages" tries once more, for example when there was no network.

## Make a package

"New package" makes an empty package in the folder `libraries` of the project. "New node" puts a node into it, and the menu of a node of your own has "Move to" with the name of the package.

This is a finished one with two nodes:

```files
Tools/
  workspace.json
  package.json
  libraries/
    warm-colors/
      package.json  names the nodes
      warmer.js
      colder.js
      toward.js  what both of them use
```

```js projects/tools/libraries/warm-colors/warmer
```

```js projects/tools/libraries/warm-colors/toward
```

A node in a package looks like any other node. It can import the files that lie beside it.

## The package.json of a package

```json
{
  "name": "warm-colors",
  "version": "0.1.0",
  "type": "module",
  "peerDependencies": { "@gemma/core": "^0.1.0" },
  "peerDependenciesMeta": { "@gemma/core": { "optional": true } },
  "gemma": {
    "displayName": "Warm colors",
    "description": "Bring colors nearer to a fire or to the sea",
    "groups": { "Move a color": ["warmer", "colder"] },
    "nodes": { "warmer": "./warmer.js", "colder": "./colder.js" }
  }
}
```

Everything for Gemma stands under `gemma`:

| Field | What it is |
|---|---|
| `nodes` | for every node its name in the file of a project, and the script. The name can't have `#`, `/` or `\` in it. |
| `displayName` | the title of the package in the library. Without it, `name` stands there. |
| `description` | the sentence below the title |
| `groups` | the headings of the library, and the nodes that stand under each of them |

The other fields are those of every package. `peerDependencies` says for which `@gemma/core` the package was made. Gemma brings `@gemma/core` itself, so it is marked as `optional` and never downloaded.

A project can have `gemma.nodes` in its own `package.json` as well. Then its nodes can lie elsewhere than in `nodes`.

A package can bring more than nodes: [variants](order.md#variants) in a folder `variants`, and [saved states](shots.md) in a file `shots.json`.

## Give it away

The menu of a package has two ways.

- "Export" writes an archive into the folder `exports`, such as `warm-colors-0.1.0.tgz`. Somebody else adds it with "Add a package".
- "Publish" puts it on npm. Gemma first shows which files that will be. Everybody can read them then.

"Version" changes the number that both of them use.

## Change a package that is not yours

An installed package can't be changed, and neither can those that come with Gemma. "Make a copy" puts a copy with a new name into the folder `libraries`. This one is yours. Nodes on the canvas stay with the old package until you replace them.
