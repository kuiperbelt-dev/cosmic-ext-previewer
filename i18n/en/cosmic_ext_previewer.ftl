# Menu of the header bar and of a right press on the file
menu-open-in-app = Open in app
open-in = Open in { $app }
menu-open-with = Open with…
menu-show-in-files = Show in Files
menu-copy = Copy
menu-open = Open…
menu-shortcuts = Keyboard shortcuts…
menu-about = About { $name }…

# Drawer pages
close = Close
keyboard-shortcuts = Keyboard shortcuts
about-comment = Quick file previews for the COSMIC™ desktop
source-code = Source code
send-feedback = Send feedback

# Keyboard shortcuts: group titles
group-window = Window
group-folder = Folder
group-view = View
group-media = Audio and video

# Keyboard shortcuts: what the keys do
does-close = Close
does-resize = Make the window bigger or smaller
does-own-size = Back to the file's own size
does-full-screen = Fill the screen
does-open = Open a file
does-copy = Copy
does-select-all = Select all text
does-files = Previous or next file
does-page-or-files = PDF page, or five files back or ahead
does-zoom = Zoom in or out
does-fit = Fit to window, or page to width
does-reset-view = Reset the view
does-wireframe = Model: wireframe on or off
does-markdown = Markdown: formatted or plain text
does-pages = Previous or next page, slide or sheet
does-play = Play or pause
does-seek = Seek back or forward 5 s

# Names of keys
key-escape = Esc
key-page-up = Page Up
key-page-down = Page Down
key-space = Space
key-comma = Comma
key-period = Period
key-with-ctrl = Ctrl+{ $key }

# The window without a file, and the quick preview switch
choose-file-title = Open a file
open-a-file = Open a file…
start-title = Preview files from COSMIC Files
start-empty = No file open
start-drop = Drop a file here
start-drop-unusable = Only files and pictures can be dropped here
start-how = Select a file there and press { $key } for a quick look. Press it again and the preview is gone.
turn-on-key = Turn on { $key }
key-in-files = { $key } in Files
switch-caption = Previews the file selected there
key-used-by = { $key } is used by { $by }
change-in-settings = Change it in COSMIC Settings.
use-key = Use { $key }
disabled-shortcut = a disabled shortcut
shortcuts-unreadable = COSMIC’s shortcuts can’t be read. Set the key in COSMIC Settings, under Keyboard.
key-not-changed = The key could not be changed. Set it in COSMIC Settings, under Keyboard.
key-not-changed-disk-full = The key could not be changed. The disk is full. Set it in COSMIC Settings, under Keyboard.
key-not-changed-no-write = The key could not be changed. The shortcuts file may not be written. Set it in COSMIC Settings, under Keyboard.
# The name COSMIC Settings shows for the quick preview shortcut
shortcut-description = Preview the file selected in Files

# Bars under a document or a video
page-previous = Previous page (Page Up)
page-next = Next page (Page Down)
page-of = Page { $page } of { $pages }
media-pause = Pause (P)
media-play = Play (P)
media-unmute = Unmute
media-mute = Mute

# Why a file is not shown
problem-not-found = File not found
problem-not-opened = This file could not be opened
problem-no-permission = No permission to open this file
problem-password = This file needs a password
problem-wrong-password = Wrong password
problem-too-large = This file is too large to preview
problem-empty = This file is empty
problem-nothing = Nothing to show in this file
problem-no-codec = This computer has no support for this kind of video or sound
problem-no-playback = Cannot play audio or video
problem-no-pdf = Cannot open PDF files
problem-not-converted = LibreOffice could not convert this file
problem-install-libreoffice = Install LibreOffice for a full preview
problem-not-whole = This version of Previewer can’t show the whole document
problem-install-postscript = Install cosmic-ext-previewer-postscript to preview PostScript files
problem-install-xps = Install cosmic-ext-previewer-xps to preview XPS files
problem-install-dvi = Install cosmic-ext-previewer-dvi to preview DVI files
problem-not-this-version = This version of Previewer can’t show this kind of file
problem-no-program = The program this add-on needs is not installed
problem-no-sandbox = Add-ons need bubblewrap, which does not work here

# The details card: what the file is, how much, and when it was changed
kind-folder = Folder
kind-file = File
item-count = { $count ->
    [one] { $count } item
   *[other] { $count } items
}
# Joins two details of a file: "Folder, 2 items"
details-join = { $first }, { $second }
today = Today
yesterday = Yesterday
day-and-time = { $day }, { $time }
size-bytes = { $value } B
size-kb = { $value } KB
size-mb = { $value } MB
size-gb = { $value } GB
size-tb = { $value } TB
password = Password

# Text and Markdown
showing-first = Showing the first { $kilobytes } KB
too-complex = Too complex to format, shown as plain text

# Audio without a title, and a font without a name
audio = Audio
font-unknown = Unknown
# The sample sentence of a font; use one with every letter of the language
font-sample = The quick brown fox jumps over the lazy dog 0123456789

# Archive listings
archive-summary = { $count ->
    [one] { $count } item, { $size } uncompressed
   *[other] { $count } items, { $size } uncompressed
}
archive-summary-partial = { $count ->
    [one] at least { $count } item, at least { $size } uncompressed
   *[other] at least { $count } items, at least { $size } uncompressed
}
archive-more = …and { $count } more
archive-cut-large = Only part of the list is shown: the file is very large.
archive-cut-damaged = Only part of the list is shown: the file is damaged.

# Tables: rows and columns left out. $shown is $count with digit grouping
table-more-rows-uncounted = …and more rows
table-more-rows-at-least = …and { $shown }+ more rows
table-more-rows = { $count ->
    [one] …and { $shown } more row
   *[other] …and { $shown } more rows
}
table-more-columns = { $count ->
    [one] …and { $shown } more column
   *[other] …and { $shown } more columns
}

# Office documents
sheet-number = Sheet { $number }
slide-number = Slide { $number }
more-sheets = +{ $count } more sheets
no-sheets = no sheets in this file
empty-sheet = this sheet is empty
rest-not-shown = …the rest is not shown
converting = Converting…
converting-libreoffice = Converting with LibreOffice…

# 3D models shown in part
model-cut-detail = Only part of the model is shown: it is very detailed
model-cut-undrawable = Only part of the model is shown: some of it can’t be drawn
model-cut-early-end = Only part of the model is shown: the file ends early

# Under the picture of a G-code file
gcode-grams = { $grams } g
gcode-meters = { $meters } m
gcode-grams-meters = { $grams } g, { $meters } m
gcode-millimeters = { $value } mm
gcode-layers = { $height } layers
duration-seconds = { $seconds }s
duration-minutes = { $minutes }m { $seconds }s
duration-hours = { $hours }h { $minutes }m
