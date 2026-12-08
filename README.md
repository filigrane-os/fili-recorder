# Cassette (fili-recorder)

The sound recorder and player of Filigrane: a Qt Quick window (Rust, cxx-qt) like Casier. It records an input (microphone)
and an output (what the speakers play), each one optional, so a call or a meeting is recorded whole, and plays the
recordings back. It only listens, the sound itself is never touched.

## Features

- **Record** an input (microphone), an output (what the speakers play) or both: a call or a meeting is recorded whole, into
  one mixed file or one per source. Start and stop from the window, the bar or the command line.
- Opus (default, about 29 MB an hour), MP3 or WAV, compressed at the end of the recording (GStreamer, lame).
- **Recordings**: list by date and kind, search, play and pause, previous and next, seek and 10 s steps.
- Rename, move to the trash, copy the name, show in Casier, open the folder, Share (Facteur, Conversations, Bluetooth,
  LocalSend).
- The `recorder` module of the fili-bar.
- Sound through PipeWire (`pw-record`, `pw-cat`); it only listens; no resident process.
- Command line: `fili-recorder start | stop | toggle | status | set ... | folder` (also `cassette`).

## On the Filigrane desktop

- The whole menu of the window, shortcuts included, in the global menu of the fili-bar.
- **`ctl`**: `fili-recorder ctl …` drives the open window with named commands, listed in `shell/ctl/` (`fili-api show fili-recorder`) and
  checked against the code by the CI. Scripts and the assistant call a command by its name instead of reading screenshots or
  simulating keystrokes: faster, more reliable, and far fewer tokens.
- **Lia** (optional): the button of the header, "Ask Lia…" in the menu or Mod+Ctrl+Y opens a session scoped to this
  application, which already knows its commands.
- Named themes, light, dark and accent followed live; header and status bar can be hidden; window buttons, window actions
  panel and Minimize.
- Debug panel (Ctrl+Shift+L) and log; a real bug becomes an incident (nothing is reported without your agreement).
- About card, French translation, optional settings in `~/.config/filigrane/fili-recorder.toml`.

Files go to `~/Music/Recordings` (`dir` in `~/.config/filigrane/fili-recorder.toml`).

## Build

```
QMAKE=/usr/lib/qt6/bin/qmake6 cargo build --release
```

Lives in filigrane-os/fili-recorder; the Filigrane distribution pins a tag (`apps/fili-recorder/upstream`). Everything it brings to the desktop (the `recorder` module of the fili-bar, the fallback
menu, the brief of Lia, the launcher and the icon) lives here (`shell/`, `data/`, `icons/`) and is installed by `make install`.
That its theme and its `KineticScroll.qml` follow the fili-shell is checked by the Filigrane repository (`tests/fili-shell/check-app-shell-parity.py`).

## Weight

Measured on each release, the window open and idle (resident memory, CPU averaged over 10 s).

| Version | Window RAM (RSS) | CPU idle |
|---|---|---|
| 0.4.0 | 83 MB | 0.3 % |
