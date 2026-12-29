# Writing an add-on

An add-on teaches Previewer a kind of file. It is a program that turns the file into something Previewer already shows, and a small format file that names it. There is nothing to compile and nothing to link.

## The smallest example

This shows the description of a `.deb` package. Save the program as `~/.local/bin/deb-info` and make it executable:

```sh
#!/bin/sh
# deb-info INPUT OUTPUT
dpkg-deb --info "$1" > "$2"
```

Save the format file as `~/.local/share/cosmic-ext-previewer/formats/deb.format`, with your own home folder in the `Exec` line:

```ini
[Previewer Format]
Version=1
Name=Debian package
Extensions=deb;
Exec=/home/you/.local/bin/deb-info %i %o
Output=text
```

Open a `.deb` file. No restart is needed.

## The format file

Format files are read from `cosmic-ext-previewer/formats/*.format` below `~/.local/share` and below each folder of `XDG_DATA_DIRS` (usually `/usr/share`). A file in your own folder hides one of the same name elsewhere. A broken file is skipped, with a line in the log.

| Key | Meaning |
|---|---|
| `Version` | The form of this file: `1` |
| `Name` | What the details card calls the kind |
| `MimeType` | Content types, separated by `;` |
| `Extensions` | File name endings without the dot, separated by `;` |
| `Magic` | The file's first bytes in hex, such as `f702` |
| `Exec` | The program and its arguments. `%i` is the input file, `%o` the output file, `%%` a percent sign |
| `Output` | What the program writes: `pdf`, `png`, `text`, `csv` (shown as a table), `gltf` or `stl` |
| `TimeLimit` | Seconds, 30 if absent, 120 at most |
| `ReplacesBuiltIn` | `true` to take over a kind Previewer shows itself. It works only in your own folder |

At least one of `MimeType`, `Extensions` and `Magic` is needed. Put double quotes around an argument with spaces. No shell reads the line, so there are no variables, pipes or wildcards.

## What the program gets

The files people open are not trusted, so the program runs in a `bubblewrap` box:

- It sees the system's programs, libraries and fonts, the one file (read-only) and an empty folder for the output. A program outside `/usr` is visible too, but not the files beside it.
- It has no network, no home folder and an empty environment.
- It has 2 GB of memory, the time limit, and 200 MB for any file it writes.
- The input is named `document.` plus its ending, not the file's own name.

It must write the output file and exit with status 0. The result is kept in the cache until the file changes. Where `bubblewrap` does not work, add-ons do not run.

## Packaging

Install the format file in `/usr/share/cosmic-ext-previewer/formats/` and depend on the program and on `bubblewrap`. For thumbnails in the file manager, also install a `.thumbnailer` file in `/usr/share/thumbnailers/` with `Exec=cosmic-ext-previewer --thumbnail %i %o %s` and your types. `pdf`, `png`, `gltf` and `stl` results get thumbnails. The files in [`res/addons`](../res/addons) are examples.
