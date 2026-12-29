<img src="res/dev.kuiperbelt.Previewer.svg" alt="" width="96" align="right">

# Previewer

See what's in a photo, PDF, 3D model or office document without opening every single one of them. If you miss Quick Look on the Mac, this is for you.

[Manual](docs/MANUAL.md) · [kuiperbelt.dev/previewer](https://kuiperbelt.dev/previewer/) · [What's new](CHANGELOG.md)

![Six preview windows: a 3D model, a song with its cover, Markdown, a Word document, Python source and a spreadsheet](docs/images/viewers.png)

It opens images (camera RAW and HEIC too), PDF, Word, Excel and PowerPoint files, video, music, fonts, source code, Markdown and archives. If you have a 3D printer, it also shows STL, 3MF, STEP, glTF, OBJ, PLY and G-code. The `.deb` gives your file manager thumbnails for many of these.

## Install

Add my package source once, and you get updates with the rest of your system:

```sh
curl -LO https://apt.kuiperbelt.dev/kuiperbelt-archive.deb
sudo apt install ./kuiperbelt-archive.deb
sudo apt update
sudo apt install cosmic-ext-previewer
```

After that all my apps are in COSMIC Store too.

If you'd rather not add it, download the `.deb` from the [releases page](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/releases), open a terminal in the folder it's in, and run:

```sh
sudo apt install ./cosmic-ext-previewer_*_amd64.deb
```

On Fedora:

```sh
sudo curl -Lo /etc/yum.repos.d/kuiperbelt.repo \
  https://dnf.kuiperbelt.dev/kuiperbelt.repo
sudo dnf install cosmic-ext-previewer
```

It's for Pop!_OS, Ubuntu 24.04 or newer, Debian 13, and Fedora 44 and 45, on 64-bit Intel and AMD processors. Previewer is made for COSMIC, and the viewer also runs on other Linux desktops.

On another distribution, take the Flatpak or the AppImage from the same page. They only have the viewer, without thumbnails and Alt+Space.

```sh
flatpak install --user ./cosmic-ext-previewer-*-x86_64.flatpak
```

The AppImage needs glibc 2.39 or newer. For Word and PowerPoint files that look the way they print, install LibreOffice. [What differs between the packages](docs/MANUAL.md#the-deb-flatpak-and-appimage).

## Add-ons

PostScript and EPS, XPS and DVI files need an add-on, so that Previewer does not bring their programs to everyone:

```sh
sudo apt install cosmic-ext-previewer-postscript cosmic-ext-previewer-xps cosmic-ext-previewer-dvi
```

`cosmic-ext-previewer-office` brings LibreOffice, for Word and PowerPoint files that look the way they print.

[Write one of your own](docs/ADDONS.md) for another kind of file.

## First steps

Open Previewer from the app library and click **Turn on Alt+Space**. Then select a file in COSMIC Files and press Alt+Space for a quick look; press it again and you are back in Files. This part is experimental. On GNOME, KDE Plasma, Cinnamon and Xfce you can [set up a key yourself](docs/MANUAL.md#a-preview-key-on-other-desktops).

You can also right-click a file and choose Open With, drop a file on the window, or run `cosmic-ext-previewer FILE`.

| Key | Does |
|---|---|
| Space or Esc | Close |
| ↑, ↓ | Previous or next file in the folder |
| Page Up, Page Down | Turn a page |
| F11 | Full screen |
| Ctrl+? | All keys |

## Known limits

- It doesn't edit files.
- 3D models are gray, without textures or animation.
- RAW photos show the JPEG the camera stored in the file.
- No EPUB, comics, RAR, OpenEXR or DDS, and no archives with a password.
- Alt+Space copies the selected file to the clipboard for a moment and then puts back what was there. A clipboard history will record the file.
- No packages for ARM.
- English only.

## Privacy and files

Previewer doesn't collect anything and makes no network connections. Links and web pictures inside a file are not loaded.

| Where | What |
|---|---|
| `~/.cache/cosmic-ext-previewer/` | Converted documents (up to 256 MB of office files and as much from add-ons) and the PDF library |
| `~/.cache/thumbnails/` | Thumbnails, written by your file manager |

There's no settings file. The Alt+Space shortcut is in COSMIC's own shortcut settings.

## Build it yourself

With a current stable [Rust](https://rustup.rs), `cargo build --release` builds the viewer without STEP files. [docs/DEVELOPING.md](docs/DEVELOPING.md) lists the packages you need, how to add STEP, and how to make the `.deb`, Flatpak and AppImage.

## Feedback and contributing

My apps don't phone home, so I only know what you tell me. What broke, what's missing, what gets on your nerves? [Send feedback](https://kuiperbelt.dev/feedback/) or open an [issue](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/issues). Tell me if you like something, too.

Missing a format? Attach a sample file if you can.

If you like to tinker, it's all here. Take Previewer apart, build your own version, send me a pull request.

## License

[GPL-3.0-only](LICENSE). [THIRD-PARTY.md](THIRD-PARTY.md) lists the libraries that come with it, and [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md) the Rust crates.

COSMIC is a trademark of System76, Inc. Previewer is an independent project and is not affiliated with or endorsed by System76.

This project was written with substantial help from AI coding tools, and reviewed and tested by a human.
