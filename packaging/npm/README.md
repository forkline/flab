# Flab

The factory lab for your agents.

Flab is an open-source, local-first engineering environment for exploring, understanding, designing and improving software products and the factories that build them.

```sh
npm install -g @forkline/flab
flab
```

Flab opens in a window of its own, signed in. Without installing: `npx @forkline/flab`. On a server or over SSH, `flab serve` runs it without a browser, and `flab open` prints a link to open it with.

To open Flab from your applications menu, run `flab desktop`, or press the button on “Setup”. `flab desktop --remove` takes it out again. From `npx` it is refused, because npm empties its cache some day.

Flab runs on Linux with x64 or arm64 and glibc, such as Debian, Ubuntu or Fedora, and needs Node 22.15 or newer to start it. It needs Git, and the certificates of your system (`ca-certificates`). Alpine, macOS and Windows aren't supported yet. On Windows you can use it in WSL.

The window needs WebKitGTK 4.1, 2.42 or later, from your system: `sudo apt install libwebkit2gtk-4.1-0` on Debian and Ubuntu, `sudo dnf install webkit2gtk4.1` on Fedora, `sudo pacman -S webkit2gtk-4.1` on Arch. Without it everything else works: Flab opens in your browser and says why, as it does with `flab --browser`. Some Ubuntu releases, such as 24.04, may not let the window's sandbox start, and then it is the browser too.

Source, documents and issues: <https://github.com/forkline/flab>
