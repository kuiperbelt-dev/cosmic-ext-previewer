<img src="https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-previewer/main/res/dev.kuiperbelt.Previewer.svg" alt="" width="96" align="right">

# Previewer

Quick file previews, like Quick Look on the Mac. Shows photos (RAW and HEIC too), PDFs, office documents, video, music, fonts, code, archives, 3D models and G-code.

[Manual](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/docs/MANUAL.md) · [kuiperbelt.dev/previewer](https://kuiperbelt.dev/previewer/) · [What's new](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/CHANGELOG.md)

![Six preview windows: a 3D model, a song with its cover, Markdown, a Word document, Python source and a spreadsheet](https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-previewer/main/docs/images/viewers.png)

Office documents are Word, Excel and PowerPoint files. 3D models are STL, 3MF, STEP, glTF, OBJ and PLY. The `.deb` gives your file manager thumbnails for many of these.

## Install

For Pop!_OS, Ubuntu 24.04 or newer, Debian 13, and Fedora 44 and 45, on 64-bit Intel and AMD processors. Previewer is made for COSMIC, and the viewer also runs on other Linux desktops.

On Pop!_OS, Ubuntu and Debian, add my package source once, and you get updates with the rest of your system:

```sh
wget https://apt.kuiperbelt.dev/kuiperbelt-archive.deb
sudo apt install ./kuiperbelt-archive.deb
sudo apt update
sudo apt install cosmic-ext-previewer
```

After that all my apps are in COSMIC Store too.

On Fedora:

```sh
sudo curl -Lo /etc/yum.repos.d/kuiperbelt.repo \
  https://dnf.kuiperbelt.dev/kuiperbelt.repo
sudo dnf install cosmic-ext-previewer
```

To install without the package source, download the `.deb` from the [releases page](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/releases), open a terminal in that folder and run `sudo apt install ./cosmic-ext-previewer_*_amd64.deb`. The Fedora `.rpm` is on the same page.

On another distribution, take the Flatpak or the AppImage from the same page. They only have the viewer, without thumbnails and Alt+Space.

```sh
flatpak install --user ./cosmic-ext-previewer-*-x86_64.flatpak
```

The AppImage needs a system as new as Ubuntu 24.04. For Word and PowerPoint files that look the way they print, install LibreOffice. [What differs between the packages](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/docs/MANUAL.md#the-deb-flatpak-and-appimage).

## Add-ons

PostScript and EPS, XPS and DVI files need an add-on, so that Previewer does not bring their programs to everyone:

```sh
sudo apt install cosmic-ext-previewer-postscript cosmic-ext-previewer-xps cosmic-ext-previewer-dvi
```

`cosmic-ext-previewer-office` brings LibreOffice, for Word and PowerPoint files that look the way they print.

[Write one of your own](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/docs/ADDONS.md) for another kind of file.

## First steps

Open Previewer from the app library and click **Turn on Alt+Space**. Then select a file in COSMIC Files and press Alt+Space for a quick look; press it again and you are back in Files. This part is experimental. On GNOME, KDE Plasma, Cinnamon and Xfce you can [set up a key yourself](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/docs/MANUAL.md#a-preview-key-on-other-desktops).

You can also right-click a file and choose Open With, drop a file on the window from a file manager or a web browser, or run `cosmic-ext-previewer FILE`.

A right click on the file shown offers to open it in its app, show it in Files or copy it. Text can be selected and copied.

| Key | Does |
|---|---|
| Space, Esc or Ctrl+Q | Close |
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
| `$XDG_RUNTIME_DIR/cosmic-ext-previewer-dropped/` | Pictures and PDFs dragged from a web browser, until Previewer next starts |

There's no settings file. The Alt+Space shortcut is in COSMIC's own shortcut settings.

## Build it yourself

With a current stable [Rust](https://rustup.rs), `cargo build --release` builds the viewer without STEP files. [docs/DEVELOPING.md](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/docs/DEVELOPING.md) lists the packages you need, how to add STEP, and how to make the `.deb`, Flatpak and AppImage.

## Feedback and contributing

My apps don't phone home, so I only know what you tell me. What broke, what's missing, what gets on your nerves? [Send feedback](https://kuiperbelt.dev/feedback/) or open an [issue](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/issues). Tell me if you like something, too.

Missing a format? Attach a sample file if you can.

If you like to tinker, it's all here. Take Previewer apart, build your own version, send me a pull request.

## License

[GPL-3.0-only](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/LICENSE). [THIRD-PARTY.md](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/THIRD-PARTY.md) lists the libraries that come with it, and [THIRD-PARTY-LICENSES.md](https://github.com/kuiperbelt-dev/cosmic-ext-previewer/blob/main/THIRD-PARTY-LICENSES.md) the Rust crates.

COSMIC is a trademark of System76, Inc. Previewer is an independent project and is not affiliated with or endorsed by System76.

This project was written with substantial help from AI coding tools, and reviewed and tested by a human.
