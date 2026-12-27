# iced_tiny_skia (vendored patch)

Vendored from the pinned libcosmic revision `b713738bb8d950d951d95b7b4b56da9839bffd73`
(`iced/tiny_skia`, iced fork 0.14.0) and wired in via
`[patch."https://github.com/pop-os/libcosmic.git"]` in the root `Cargo.toml`.
Everything except `src/window/compositor.rs` is byte-identical to upstream.

## Why

The software (CPU) renderer computes per-frame damage correctly
(`damage::diff` against the last frame's layers), but then presented with
plain `softbuffer::Buffer::present()`, which attaches the buffer and reports
**full-surface damage** (`wl_surface.damage_buffer(0, 0, w, h)`) on every
commit — and commits even when the computed damage was empty. Under a
Wayland compositor this forces a full-window recomposite on every redraw,
which shows as flicker whenever anything animates (image/PDF redraws,
activation state changes).

Verified against the pinned stack with an instrumented build: the diff path
produced small partial rects (e.g. `210x19` around changed text), yet the
wire trace showed `damage_buffer(0, 0, 480, 600)` for those same frames.
Upstream iced 0.13/master has the same `buffer.present()` call; the damage
machinery upstream of it is left untouched.

## The patch (`src/window/compositor.rs`)

1. Report to the compositor what differs from the last PRESENTED frame,
   and repaint what differs from the frame the mapped buffer holds. The
   screen shows the former, so a view that goes back to an earlier frame (a
   drawer closed again) would otherwise change the buffer and report next to
   nothing, leaving the drawer on screen.
2. Skip the present entirely when the screen already shows the frame
   (no attach, no commit, no frame callback).
3. Otherwise convert the logical damage rects to physical
   `softbuffer::Rect`s (round outward, clamp to the buffer; unit-tested in
   `damage_rects`) and present with `Buffer::present_with_damage`, so the
   compositor recomposites only what actually changed.
4. Before the repaint, snap each damage region outward to whole physical
   pixels (`snap_outward`). The repaint clears a region with a
   non-antialiased fill that skips pixels whose center lies outside it, so
   content that sat at a fractional position (a centered image) would
   otherwise leave a 1 px trace of its top and left edges after it moves.

## Buffer rotation contract

softbuffer's Wayland backend rotates two shm buffers: `buffer_mut()` always
maps the back slot and every `present_with_damage` swaps front/back and
advances the per-buffer ages (`softbuffer src/wayland/mod.rs:173,196-201`).
`Buffer::age()` therefore means "this buffer's contents are N presents old",
so the frame at index `age - 1` of the recorded history is what the mapped
buffer actually holds. That only stays true if history entries are recorded
for presented frames EXACTLY:

- the empty-damage skip must not record anything (softbuffer neither swaps
  nor ages on a skipped present; recording desynchronizes the mapping and
  later partial diffs repaint against the wrong frame, leaving stale
  content on screen), and
- the history must not be truncated while no aged buffer has been seen
  (`max_age == 0`): mapping a fresh age-0 buffer would otherwise wipe the
  history recorded for the other buffer and force a spurious full repaint.

Both invariants are unit-tested in `compositor::tests`
(`frame_history_stays_locked_to_buffer_rotation`,
`recording_on_skip_desyncs_the_history`) against a model of softbuffer's
rotation.
