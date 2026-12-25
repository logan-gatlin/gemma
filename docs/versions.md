---
after: command-line
---

# Versions

After this page you can find the files of an installed Gemma, tell how a new version arrives, and check by yourself whether an archive really is Gemma.

## Where Gemma lies

```files
~/.local/share/gemma/
  0.0.1/  one version, with everything that belongs to it
    gemma  the program
    libraries/  the nodes that come with Gemma
    licenses/
  0.0.2/  the next version
  current  a link to the version that opens
```

A version doesn't change after it has arrived. A new one gets a folder of its own, and then `current` points to it. The old one is deleted when it isn't open any more.

The entry in the menu and `~/.local/bin/gemma` lead to `current`.

## How a new one arrives

An installed Gemma looks for a new version 20 seconds after it starts, and then every six hours. It reads one small file: `https://gemma.logan.md/latest.json`.

When the version there is newer, this happens:

1. Gemma downloads the archive in the background. When the connection breaks, it goes on later from the same place.
2. It checks the size and the checksum.
3. It unpacks the archive and starts the new program once, without a window.
4. When that works, a word appears at the top of the window, such as "Restart into Caesium".

Nothing changes until you press it. Then the new version starts, and it opens what was open before. An older project [may not open in it](project.md). When the pointer rests on the word, Gemma says so: "Projects from before may not open in it."

If the new version does not start within a minute, the old one comes back and says so.

While Gemma plays a sound, shows a Screen or saves a film, it downloads nothing and offers nothing.

A right click beside the projects on the first page opens a menu. In it stands your version, such as "Gemma Barium". Press it, and Gemma looks for a new one at once.

## The letter

`latest.json` is the letter in which a new version introduces itself:

```json
{
  "version": "0.0.2",
  "name": "Caesium",
  "files": {
    "linux-x86_64": {
      "file": "/releases/0.0.2/linux-x86_64/Gemma-Caesium.tar.xz",
      "size": 187204608,
      "sha256": "73300871f44c168e7c949de2c750e60c2c9bb8ff530017c5a267234e9cb4db8e",
      "signature": "fa861bc3089693141c0baf0ef8a76fa61b5932b2896ed43dd27f5b0165d82dd0debca8cb2cd187a226620084610795a7147a9828364a2dfbf8e8e3d931c2b900"
    }
  }
}
```

This one is only an example. Its numbers are made up.

| Field | What it is |
| --- | --- |
| `version`, `name` | the number and the name |
| `files` | one entry for every kind of computer. There is only `linux-x86_64`. |
| `file` | where the archive lies on the same server |
| `size` | how many bytes it has |
| `sha256` | its checksum |
| `signature` | the proof that this letter comes from the makers of Gemma |

Gemma does not read a letter that is larger than 64 kilobytes. A letter with the same version or an older one changes nothing.

## The signature

The signature belongs to this text, with a space between the parts:

```terminal
0.0.2 Caesium linux-x86_64 187204608 73300871f44c168e7c949de2c750e60c2c9bb8ff530017c5a267234e9cb4db8e
```

It is made with Ed25519, a way to sign with two keys. The secret key signs. The public key can only check, so everybody may have it. Gemma carries the public key with it. A letter with a wrong signature is refused with "The new version arrived damaged."

The script `install.sh`, which brings the very first Gemma to a computer, compares only the checksum. From then on Gemma checks the signature of every new version.

This script does the same check:

```js letter/verify
```

```terminal
$ bun verify.js
This letter is real
```

Change one digit in the letter, and it says "Somebody changed this letter".

The key in the script belongs to the example. The key of Gemma is in the file `src/release/key.json` of its source.

## The archive

```files
Gemma-Barium.tar.xz
  Gemma-Barium/
    Install Gemma  opens Gemma, which installs itself
    program/  what becomes the folder of the version
```

You can unpack it anywhere and open "Install Gemma". Nobody has to be an administrator, because everything is written into your own home folder.
