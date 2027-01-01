# Previewer changelog

## 0.4.0 (not released yet)

- A file dropped on the window opens there, also while another one is open. Pictures and PDFs can be dragged from a web browser too.
- If something you drop cannot be opened, the window says so.
- Ctrl+Q closes Previewer, as Space and Escape do.

## 0.3.0 (2026-12-30)

- Buttons and spacing follow the density set in COSMIC.
- In a very short window the menu scrolls, and the buttons of the start window and of a file's details stay in view.
- PostScript, EPS, XPS and DVI files open as pages, with zoom, fit and thumbnails, through add-on packages: `cosmic-ext-previewer-postscript`, `-xps` and `-dvi`. The card of such a file says which one to install.
- Installing Previewer brings much less with it.
- You can add kinds of file of your own with a small format file and a program.
- Add-ons get your file and nothing else: no network and none of your other files. LibreOffice is now kept away from them the same way.
- Photos taken with the camera turned are shown upright.
- Problems are written to the system log.

## 0.2.8 (2026-12-29)

- The floating preview on COSMIC no longer freezes after the mouse has moved over it: page arrows, keys and buttons show what they do.

## 0.2.7 (2026-12-27)

- Messages in plain words.
- Previewer has a new icon. Your pin, Alt+Space, default app choices and programs that ask it for previews keep working.
- On COSMIC, Alt+Space in Files opens the preview floating in the middle of the screen.
- The switch for it is called Alt+Space in Files, and the start window says what it does. It was named Quick preview.
- Keyboard shortcuts and About open beside the file when the window has room, and over it when not.
- Pressing the preview key twice quickly no longer leaves the preview open.
- The menu shows the keys for Open… and Keyboard shortcuts….
- The window without a file has a new layout.
- Keyboard shortcuts and About no longer stay on screen after you close them.
- About has a link to send feedback.
- Text and CSV files saved by Windows programs are shown to the end, with their accents.
- On Wayland the window no longer grows off the screen: it keeps its size, and the next file is fitted into it.
- Documents turn pages with the mouse wheel, Page Up and Page Down, and buttons under the page.
- Video and sound have a play button, a progress bar you can click and drag, and a mute button. A click on the picture pauses.
- F11 fills the screen from every window.
- Photos zoom with the wheel at the pointer and move when dragged; a double click shows full size. + and - count from the size you see.
- The arrows follow the order of COSMIC Files, skip hidden files, and stay within several selected files.
- Alt+Space on another file shows that file; it closes the preview only on the file shown or in the preview itself.
- The play, mute and page buttons are easy to hit with Compact density too.
- The menu and a right click offer Open in the file's app, Open with…, Show in Files and Copy.
- Text can be selected and copied, and a copy stays after the preview closes.
- A file that is slow to open shows its name at once and a spinner, and Esc works while it loads.
- The window without a file offers to turn on Alt+Space, and then says how to use it.
- A file without a preview shows its icon, what it is, why, and a button that opens it in its app.
- A PDF with a password asks for it.
- A picture or PDF with the wrong ending is shown for what it is.
- Sizes read KB and dates say Today and Yesterday, as in Files.
- Long lines wrap inside words, and see-through pictures get a gray behind them.
- In a light theme, code comments are readable, and code blocks and 3D models are light.

## 0.2.6 (2026-12-26)

- Opening Previewer from the app library shows a window: open a file, or drop one on it.
- Quick preview (Alt+Space in COSMIC Files) has a switch in that window and in the menu.
- Ctrl+O, or Open… in the menu, opens another file.

## 0.2.5 (2026-12-25)

- Keeps running when its log cannot be written.
- A preview asked for just as the app starts always opens.
- The package now includes the licenses of the fonts built into it.
- A file that cannot be previewed says why in plain words, such as "This file could not be opened".
- A file that is not there shows "File not found" under its own name.
- Keyboard shortcuts writes keys as "Ctrl+N", "Esc" and "F", with a comma between two keys.
- About links to "Source code".

## 0.2.4 (2026-12-22)

- Up, Down, Page Up and Page Down step through the folder in the floating preview too.
- The arrow keys keep working after the file on screen is deleted.
- PDF pages and converted documents fill the window and are sharp at any window size.
- Small tables no longer show a horizontal scrollbar.
- The Keyboard shortcuts page no longer cuts off long key names.
- New user manual.

## 0.2.3 (2026-12-22)

- The quick preview key works with the Sextant launcher: it previews the file selected there.
- Pressing the key again also closes a preview that a file manager or launcher opened.
- A menu with Keyboard shortcuts and About.
- New app icon.
- Fixed a crash that could happen when a window closed.

## 0.2.2 (2026-12-16)

- The window sizes itself to each file and stays centered as it resizes.
- Drag an edge, or use Ctrl+= and Ctrl+-, to resize. The next files keep your scale.
- Office documents show the whole page in a page-shaped window.
- Syntax highlighting for TypeScript, and for scripts and build files without an extension.
- Source code files can be opened with Previewer.

## 0.2.1 (2026-12-12)

- Spreadsheets (XLSX, XLS, ODS) show as a table with sheet tabs.
- Word, Writer, RTF and PowerPoint files show their pages when LibreOffice is installed, and their text when it is not.
- Thumbnails for spreadsheets, and for documents that carry a picture of themselves.
- `--install-shortcut` takes a key of your choice, and refuses one that is in use.
- The file name shows in the title bar.
- Archive listings keep each entry on one line.
- Fixed an error when the window closed at the same moment as the quick preview key was pressed.

## 0.2.0 (2026-12-12)

- Renamed from cosmic-previewer to cosmic-ext-previewer. The new `.deb` replaces the old package.
- Alt+Space previews the file selected in COSMIC Files (experimental, off until you turn it on).
- G-code, OBJ and PLY files, with thumbnails.
- SVG, camera RAW, AVIF, JPEG XL, animated WebP and APNG.
- Rendered Markdown, syntax highlighting, and CSV and TSV as tables.
- Contents of ZIP, 7z and tar archives.
- Flatpak and AppImage builds.
- An app icon.

## 0.1.0 (2026-12-11)

- First release: images, PDF, 3D models (STL, 3MF, STEP, glTF), fonts, video, audio and text.
