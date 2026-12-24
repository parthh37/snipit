# Roadmap

Milestones are ordered; each one ships something usable. Details and priorities in
[ANALYSIS.md](ANALYSIS.md).

## M0 — Project setup

- [x] Scaffold Tauri 2 + React + TypeScript + Vite
- [x] Lint/format (ESLint, Prettier, rustfmt, clippy)
- [x] GitHub Actions CI: lint, test, build Windows installer
- [x] System tray icon with Quit
- [x] Release workflow (tag or "Run workflow" → GitHub release)
- [x] Auto-update (signed, from GitHub Releases)
- [x] Per-user installer with WebView2 bootstrapper

## M1 — Capture MVP

- [x] Global hotkeys, rebindable in Settings (`PrintScreen` region, `Shift+PrintScreen` full screen)
- [x] Freeze-frame region overlay across all monitors (mixed DPI) — _not yet tested on a multi-monitor setup_
- [x] Magnifier loupe, size readout, Esc to cancel
- [x] Window capture (hover highlight) — top-level windows; child controls come later
- [x] Full screen / single-monitor capture
- [x] Copy to clipboard or open in the editor + auto-save PNG to library folder (`Pictures\Snipit`)
- [x] `--capture` / `--capture-fullscreen` command-line flags

## M2 — Editor MVP

- [x] Editor with undo/redo, paste images from the clipboard
- [x] Editor zoom/pan (Ctrl+scroll, Space/middle-drag pan, fit / 100%)
- [x] Tools: arrow, rectangle, ellipse, line, pen, text, text bubble (callout), step numbers, highlighter
- [x] Pixelate
- [x] Blur
- [x] Crop (non-destructive, undoable)
- [ ] Resize image / canvas
- [ ] Recent captures tray
- [x] `.snip` project file beside each edited PNG: reopening restores the original and every annotation
- [ ] Export JPG/WebP/PDF

## M3 — Workflow

- [x] Gallery of saved snips (open, copy, show in folder, delete)
- [x] Gallery date grouping, search, tags (tags and the source app/window title are searchable)
- [x] Capture presets (capture type → delay/pointer → effects → output, own shortcut, tray menu)
- [x] Settings: hotkeys, after-capture action, launch at startup
- [x] Settings: output folder, filename template, theme
- [x] Delayed capture, cursor capture, repeat last capture
- [x] Quick styles for tools
- [x] Effects: border, shadow, torn edge; magnify, spotlight, pen

## M4 — Video

- [ ] Region/window/screen recording to MP4 (hardware encoder)
- [ ] System audio + microphone
- [ ] Pause / resume, trim
- [ ] GIF export

## M5 — Advanced capture

- [x] Scrolling capture with auto-stitch (mouse-wheel driven; starts from the top of the page)
- [ ] OCR text capture
- [ ] Color picker
- [ ] Panoramic (manual scroll) capture

## M6 — Polish & release

- [ ] Authenticode code signing (SmartScreen)
- [x] macOS app: universal, same captures, editor and widget, in-app updates
- [ ] Apple Developer ID signing and notarisation ("Open Anyway", permissions asked again)
- [ ] winget / Scoop packages
- [ ] Share plugins (custom HTTP upload, S3, Imgur)
- [ ] Webcam overlay, click visualisation
- [ ] Combine images / step-guide templates
