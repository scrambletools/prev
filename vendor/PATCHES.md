# Vendored dependencies

## smithay-clipboard 0.7.3

Copied from crates.io and wired in with `[patch.crates-io]` in the root
`Cargo.toml`. License: MIT (see `smithay-clipboard/LICENSE`).

**Why:** winit 0.30 has no file drag and drop on Wayland, and Hyprland
delivers drag events only to the first `wl_data_device` a client creates.
iced's clipboard creates that device, so a second device in prev would never
see a drag.

**Change:** `src/dnd.rs` is new, and `src/state.rs` (whose drag hooks are
empty upstream) now handles drag and drop both ways, reported to a handler
installed with `smithay_clipboard::dnd::set_drag_handler`:

- Drops: drags offering any of the types given to `set_accepted_mimes`
  (a trailing `*` matches by prefix, for Chromium's
  `application/octet-stream;name="…"` file contents) are accepted in the
  most preferred one, with copy or move (move while
  `set_prefer_move` says the user holds Shift). On drop the data is read
  and reported as `DragEvent::Dropped` with its type and action, before
  the offer is finished.
- Drags: `dnd::start_drag` starts a drag from the surface where the
  pointer button is held (the press serial is tracked from the worker's
  own pointer), offering each given type with its bytes and an optional
  icon drawn into a `wl_shm` buffer on its own surface (`wl_compositor`
  and `wl_shm` are bound for this). `DragEvent::SourceEnded` reports the
  outcome.
- Hyprland sends no `action` events, so when none arrives the Shift key
  decides between copy and move on both sides.

**Change:** `src/lib.rs` shares one worker among all `Clipboard`s on a
display, and dropping them no longer stops it; `smithay_clipboard::shutdown`
does, and prev calls it just before exiting, while the Wayland connection
is still open.

**Why:** iced makes a clipboard per window and drops it with the window.
When prev replaced its start window with a document window, the worker
released its data devices just as Hyprland sent them a new selection
offer. libwayland discards events for destroyed objects without taking
the server-allocated ids they carry, so the next offer's id left a gap in
its object map ("not a valid new object id"), and the connection, and
prev, ended.

Clipboard behaviour is otherwise unchanged. The full diff is
`smithay-clipboard-dnd.patch` (`diff -ruN` of `src/` against the crates.io
release).

**Updating:** when iced moves to a newer smithay-clipboard, re-apply the
patch to that version, or drop the vendored copy if upstream has an
equivalent drag API.

## iced_graphics and iced_widget

Patched for right to left text input and pick lists; the copies now live
in [scramble-ui](https://github.com/scrambletools/scramble-ui), with their
notes in its `vendor/PATCHES.md`. The root `Cargo.toml` patches both from
the same scramble-ui commit prev depends on, so they move together.

## winit 0.30.13

Copied from crates.io and wired in with `[patch.crates-io]` in the root
`Cargo.toml`. License: Apache-2.0 (see `LICENSE`).

**Why:** two things winit, under iced, receives from the system but
keeps to itself:

- the keyboard layout in use on Linux, which sets the side an empty text
  field starts on (X11 and Wayland tell every client which of the
  keymap's layouts is active);
- the files macOS asks the app to open. Finder, the Dock and `open`
  hand a Mac app its files through the application delegate's
  `application:openURLs:`, not as arguments, and winit owns the
  delegate;
- drags over a window on macOS, of which winit takes only file names;
- two fingers pinching on a Mac's trackpad, which winit does report, but
  in an event iced drops;
- a size a window takes at once on Wayland, which winit returns but does
  not report as `Resized`;
- a size the compositor gives a window on Wayland, which winit draws only
  after the callback for the window's last frame;
- and on macOS it gets in the way of a menu bar (see the last two
  changes).

**Changes:**

- `src/platform_impl/linux/common/xkb/state.rs`: the XKB state keeps the
  keymap it was made from, and whenever the active layout changes (and
  when the state is made) it looks up what that layout types on the
  three letter rows.
- `src/platform/keyboard_layout.rs` (new): `letters()` returns those
  letters. prev tells the layout's direction from their script
  (`crates/prev/src/input.rs`), so it needs no list of layout names.
- `src/platform_impl/linux/wayland/window/mod.rs` and
  `event_loop/mod.rs`: when `request_inner_size` changes a floating
  window's size at once, the window is flagged, and the event loop sends
  `Resized` with the new size before the window's next redraw, as it
  does after the compositor configures the window. iced throws away the
  size `request_inner_size` returns and draws at the size `Resized` gave
  it, so a window prev resized, through `set_window` or to fit the
  monitor, showed its old frame stretched to the new size (seen under
  labwc on Raspberry Pi OS).
- `src/platform_impl/linux/wayland/event_loop/mod.rs`: a window the
  compositor has just resized redraws at once, without waiting for the
  callback of its last frame. Hyprland moves an edge being dragged at
  once and shows the window's last frame against it until a frame at the
  new size comes, so the toolbar's far end jumped back and forth; the
  wait held that frame back by up to a refresh. The driver would hold it
  back in FIFO mode too, so scramble-ui's iced_wgpu presents in mailbox
  mode on Wayland.
- `src/platform_impl/macos/app_state.rs`: the application delegate
  implements `application:openURLs:` and hands the file paths to
  `src/platform/open_files.rs` (new), which keeps them until prev sets a
  handler; `Cargo.toml` adds the `NSURL` feature it needs.
- `src/platform_impl/macos/window_delegate.rs`: the window's dragging
  destination methods (and `draggingUpdated:`, which it adds) hand the
  `NSWindow` and the `NSDraggingInfo` to a hook in
  `src/platform/drag_drop.rs` (new) when prev has set one, and return
  its drag operation; without a hook they behave as before. prev reads
  the drag's pasteboard with its own bindings (`crates/prev/src/dnd_macos.rs`).
- `src/platform_impl/macos/view.rs` and `src/platform/pinch.rs` (new):
  each step of a pinch is also sent as a `MouseWheel` event that moves by
  next to nothing, which iced hands to the widget under the pointer. A
  widget that scrolls stays where it is, and prev's canvases read the
  zoom from it (`crates/prev/src/pinch.rs`).
- `src/platform_impl/macos/view.rs` and
  `src/platform_impl/linux/wayland/seat/pointer/mod.rs`: scrolling with
  two fingers is reported in logical units, as the system has it. winit
  multiplied it by the display's scale and iced does not divide by it
  again, so on a Retina or scaled display a page moved further than the
  fingers did.
- `src/platform/mod.rs`: the new modules.
- `src/platform/modifier_supplement.rs` and
  `src/platform_impl/ios/view.rs`: what iced asks of a key event, which
  winit does not have on iOS or Android, and the keyboard's Return as Enter.
- `src/platform_impl/ios/window.rs`: a window fills the screen whatever
  size it asks for, as iced always asks for one.
- `src/platform_impl/ios/frame_clock.rs` (new) and `window.rs`: redraws
  come from a `CADisplayLink`, one for each refresh of the screen, up to
  120 a second. winit asked UIKit to draw the view, which also made and
  cleared a picture of the whole screen for each frame, never in step
  with the screen, so scrolling shook. A frame may also have a third
  picture to draw in, where iced allows Metal two.
- `src/platform_impl/android/hooks.rs` (new), `mod.rs` and
  `src/platform/android.rs`: what winit needs to run under iced on
  Android. The event loop finds the `AndroidApp` that iced cannot hand
  it, and starts once Android has given the app a window, as iced opens
  its own at once. When Android takes the window away and gives a new one,
  as on the way back from another app, nothing is drawn until prev, told of
  it, has opened its window again: iced can't swap a dead surface where
  the GPU is used through OpenGL. The app gives the size of its surface,
  as the native window keeps the first one after a turn, and two more
  frames follow a resize. It can show its own keyboard, pass on what it
  types, and ask for the window's size again when its insets change. The
  system's light or dark theme is reported, and the app gives it once it
  changes.
- `src/platform_impl/macos/app_state.rs`: winit's default menu goes up
  only when the application has none, since iced starts prev, which puts
  up its menu bar, before winit's launch handler runs.
- `src/platform_impl/macos/view.rs`: the view answers `cut:`, `copy:`,
  `paste:` and `selectAll:` from the menu bar by handing the application
  the Command key press, the one that chose the item or, when it was
  chosen with the mouse, one made for it; without this, the menu's key
  equivalents would keep those keys from prev's text fields.
- `src/platform_impl/macos/window_delegate.rs` and `view.rs`: a new
  cursor is also set straight away when the pointer is over the view.
  winit sets it through cursor rects alone, which AppKit applies only
  when the mouse moves and not while a button is held, so a cursor prev
  sets on a key press or as a drag starts waited for the pointer to
  move.
- `src/platform_impl/macos/window_delegate.rs`: each window also
  watches the application's `effectiveAppearance`, which follows the
  system. iced sets every window's appearance to the app's theme, and
  winit ignored appearance changes of such windows, so a switch between
  light and dark in System Settings never reached an app following the
  system.
- `src/window.rs`: `set_cursor` shows the standard arrow for
  `CursorIcon::Pointer`, `CursorIcon::Grab` and `CursorIcon::Grabbing`.
  prev uses no hand cursors, and iced's own widgets, such as buttons,
  checkboxes, menus and sliders, ask for them; this one place catches
  them all, on every system.

- `Cargo.toml`, `src/platform_impl/macos/cursor.rs`, `ffi.rs` and
  `window_delegate.rs`: the feature `app-store` leaves out what the Mac
  App Store turns down: blurring through the window server's private
  library, and cursors taken by undocumented names, for which it uses
  AppKit's public ones, or the arrow.

The full diff is `winit.patch` (`diff -ruN` of `src/` and `Cargo.toml`
against the crates.io release).

**Updating:** when iced moves to a newer winit, re-apply the patch to that
version, or drop the copy if winit comes to expose both.

## zbus 5.19.0

Copied from crates.io and wired in with `[patch.crates-io]` in the root
`Cargo.toml`. License: MIT (see `zbus/LICENSE`).

**Why:** [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724):
zbus stopped reading from the bus at the first message whose header had a
field or a flag it did not know, though the D-Bus specification asks for
both to be ignored. Another program on the bus could so end a connection
prev uses for the desktop's dialogs, settings or keyring. The fix is in zbus
6.9.0 only, and `mundy` (through iced), among others, still needs
zbus 5.

**Changes**, after upstream's
[#2251](https://github.com/z-galaxy/zbus/pull/2251), adapted since zbus 5
reads headers in another way:

- `src/message/field_code.rs` and `src/message/fields.rs`: fields with
  unknown codes are left out, in received messages and in a `Header` read
  through serde. Code 0, which is invalid, is still an error.
- `src/message/skip.rs` (new): skips the value of such a field without
  reading it, so that one that cannot be read, such as a handle with no
  file descriptor, does no harm.
- `src/message/mod.rs` and `src/connection/socket/mod.rs`: received
  messages are read that way.
- `src/message/header.rs`: unknown flags are dropped.
- `tests/unknown_header_fields.rs` (new), and its entry in `Cargo.toml`.
  prev's own tests do not run it. To run it, copy `vendor/zbus` out of
  this repository and use
  `cargo test --features p2p --test unknown_header_fields`.

The full diff is `zbus.patch` (`diff -ruN` of `src/`, `tests/` and
`Cargo.toml` against the crates.io release).

cargo-deny does not check vendored crates against advisories, so look for
new ones on zbus by hand.

**Updating:** drop the copy when zbus 5 has a release with the fix
([#2264](https://github.com/z-galaxy/zbus/issues/2264)), or when nothing
in `Cargo.lock` needs zbus 5 any more.
