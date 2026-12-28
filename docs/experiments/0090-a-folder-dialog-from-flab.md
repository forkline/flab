# 90. Which folder dialog can Flab open, and do a field's suggestions show in the window?

28 December 2026 · GTK 3.24.52, WebKitGTK 2.54.5, xdg-desktop-portal 1.22.1 with its GTK backend 1.15.3, Linux 6.18, X11 (Xvfb) without a window manager or a graphics card · For [0102](../decisions/0102-first-start-without-a-tour.md#settled-while-building) and [0108](../decisions/0108-the-desktop-app.md#a-folder-dialog-besides-the-window)

## Question

A page can't open a folder dialog. Does one that Flab opens in a process of its own work with and without a portal, and does the list of suggestions of a path field show in Flab's window?

**Short answer:** the dialog works both ways. The list shows, but in Flab's page not while somebody types into a field that they just entered.

## Setup

- `flab-app --choose-folder` on a screen of Xvfb with a temporary home folder, once with no message bus and once with a private bus that could start only the portal and its GTK backend, not the portal for documents, so that nothing was mounted. `GTK_USE_PORTAL=1` both times.
- The same program through `flab serve` in the [test of the window](../../crates/flab-app/tests/window.rs), which chooses with Return, closes the dialog and ends Flab.
- `flab-app` with Flab's page and with a small page of inputs, clicked and typed into with `xdotool`.

## Result

| | Without a portal | With the portal and its GTK backend |
| --- | --- | --- |
| Whose window | `flab-app`'s, GTK's own dialog | `xdg-desktop-portal-gtk`'s |
| Choose with nothing picked | The folder that it shows | The same |
| Escape, or the cross of the window | Nothing chosen | Nothing chosen (Escape, the cross not tried) |
| Its input closes | It ends | The dialog of the portal goes too |

The folder to begin in was taken both times. GTK 3 asks a portal only with `GTK_USE_PORTAL=1`, or inside a Flatpak or a Snap.

**The list of suggestions shows in WebKitGTK,** also when its options arrive after the keystroke. In Flab's own page it opened on a click into the field that already had the keyboard, and stayed while typing, but didn't open while typing right after the first click. We don't know why: the small page opened it then. It also opens over what comes next when a value is set in a field that has the keyboard, so after the dialog the keyboard goes to the button.

A test that closes a window through a connection of its own has to wait for an answer before it closes that connection, or the request can be lost. It was, and the test waited without an end, so each of its waits now has one.

## What follows

Flab sets `GTK_USE_PORTAL=1` for the dialog, so that a desktop with a portal shows its own. The field keeps its suggestions, and "Choose…" is the way to look around.

**Not tried:** KDE and `xdg-desktop-portal-kde`, GNOME and its portal, a window manager, so also where the dialog appears, Wayland, `zenity` and `kdialog` for real (tests use stand-ins).

## Repeat it

`cargo test -p flab-app --test window folder_dialog` covers the dialog without a portal. For a portal, start a `dbus-daemon` of your own with a folder of services that has only `org.freedesktop.portal.Desktop` and `org.freedesktop.impl.portal.desktop.gtk`, and run `flab-app --choose-folder /some/folder` with that bus, a temporary home folder and the screen of an Xvfb, with its input held open.
