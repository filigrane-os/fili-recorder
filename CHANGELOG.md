# Changelog

## 0.11.1

- Menus: one taller than the window scrolls, a submenu without room beside its menu takes its place with a row to go back,
  and the arrow keys skip separators and unavailable entries in submenus too (fili-ui kit v0.46.0).

## 0.11.0

- Themes may bring ornaments ([decor] of the theme file, see the noel theme): snow, a frame and figures around the window, in the sidebar, on dialogs and buttons. A window that is already open takes them, and gives them back, when the theme changes. Nothing changes under a theme without them (fili-ui kit v0.43.1).

## 0.10.1

- Screen recording: blacks are no longer grey. wf-recorder writes limited-range video but tags it full range, so players did
  not expand it; the tags are now corrected when the image and the sound are joined (MP4 and MKV without re-encoding, WebM
  by declaring the range of its input).

## 0.10.0

- Screen recording: the whole screen, an area drawn with the mouse or one window picked with a click, with the microphone
  and the output mixed in, saved in `~/Videos/Recordings` (option `video_dir`).
- Video format: MP4, MKV or WebM (option `video_format`; WebM is encoded after the stop, so it takes longer to save).
- A screen recording is watched inside the window, with the same transport as the sound. The window is drawn with OpenGL.
- Needs `qt6-multimedia`, `wf-recorder`, `slurp`, `ffmpeg` and GStreamer with its PipeWire plugin.

## 0.9.0

- Share…: send a recording to an application (Facteur, Conversations), by Bluetooth or LocalSend.

## 0.8.0

- A Minimize button in the header (fili-ui 0.24.0): the window is put aside in the taskbar and comes back to its place (`fili-window`).

## v0.7.2 (2026-12-05)

- A window that needs you also tells the compositor: niri marks it urgent and its icon in the taskbar takes the accent.

## v0.7.1 (2026-12-04)

- Theme: fili-ui 0.20.0 (the theme's colours by name, secondary and info roles).
- Bar module: Cassette is called through PATH, so it works with the packaged application.

## v0.7.0 (2026-12-03)

- Named themes (`fili-theme use`, Settings > Appearance) now apply to Cassette: the theme is read by the shared reader of the fili-ui kit.

## v0.6.0 (2026-12-03)

- The sidebar folds to a rail of icons: the button at the start of the header, Ctrl+B, the bar menu, and by itself in a
  narrow window.
- Recordings and Record are the two modes of one view switch instead of two text buttons.
- fili-ui kit v0.16.0.


## v0.5.0

- fili-ui kit v0.9.1 (night ink look): the kit's search field; the mode switch has no frame and marks the current mode on the neutral selection; sidebar headings in tracked small capitals with the fold arrow on the right; selected rows on the neutral selection wash; lighter dividers.

## v0.4.0 (2026-11-26)

- The Window button of the header is the kit's (`fili-ui` v0.7.1): a click maximizes the column (niri's Mod+F) or gives it back its
  width, and its picture shows which; resting the pointer on it for a second opens the window panel, a right click opens it at once.
- A clearer selection from the kit: the current tab, the selected sidebar row and selected text are a translucent wash of the accent
  instead of grey steps; the kit's dialogs have a × at the top right.

## v0.3.1 (2026-11-23)

- The interface controls come from the shared kit `fili-ui` (v0.3.0) instead of local copies: theme, focus ring, kinetic scroll, window glyph, buttons, menu, drop-down choice, window panel, debug panel and Lia button. The look is the same; the three drop-downs of the Record page are the kit's (26 px high).
- `scripts/check-i18n.py` (run by `make test`) checks the French catalog against the texts of the code and of the kit; one missing text added, three unused ones removed.

## v0.3.0 (2026-11-22)

- The assistant is now named Lia: the header button and the menu entry say "Ask Lia", and the hidden brief is `shell/lia/<app_id>.md` (the older `rob/` is still read).
- A catalog of the commands of the window (`shell/ctl/<app_id>.json`, `fili-api show`) that follows the shared format; the assistant is driven by `fili-ai` as one client of the Filigrane contracts.

## v0.2.0 (2026-11-21)

- Everything Cassette brings to the desktop now lives in this repository and is installed with it (`make install`): the launcher (`data/fili-recorder.desktop`), the icon, and what the Filigrane shell reads, in `shell/`, instead of being kept in the distribution's repository: the `recorder` module of the fili-bar (`shell/fili-bar/recorder/`, with its French translations), the fallback menu of the bar (`shell/appmenu/fili-recorder.json`) and the brief of Rob for this application (`shell/rob/fili-recorder.md`). The package puts it in `/usr/share/filigrane/shell/`, `fili-bar link-system` (run at login) links it into the bar and the menus; a module, menu or brief of your own with the same name wins.
- A `Makefile` (`build`, `test`, `install`, `install-data`, `uninstall`); the CI runs `make build test`.
- `scripts/check-shell-menu.py` (run by `make test`) checks that the bar menu agrees with the actions and shortcuts of the window, and that the brief of Rob exists.

## v0.1.0 (2026-11-19)

First version in its own repository (it lived in `apps/fili-recorder` of filigrane-os/filigrane until then).

- Recording of an input and an output (mixed or separate), Opus / MP3 / WAV, playback, library, menu for the fili-bar
  driven by `fili-recorder ctl`, Debug panel.
- French catalog of the application now in `i18n/fr.json` (it was the shell's catalog).
