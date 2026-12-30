# Changelog

What changed in each Kolada release, newest first.

## [Unreleased]

## [0.5.2] - 2026-12-06

### Fixed
- Linux: pairing gets its messages through, and the last ones always arrive before the connection closes.
- Android: a pairing code still works for a few minutes after you switch to another app.
- Mac: a picture in Beam opens full size in Kolada, and Beam comes back as it was; pictures saved from Beam keep the right extension.
- Mac: with a picture full size, an arrow, Page Down or Esc puts it back first instead of acting behind it.

## [0.5.1] - 2026-11-29

### Fixed
- A picture in Beam opens full size in Kolada, and Beam comes back as it was.
- Pictures saved from Beam keep the right extension.
- Linux: pairing works on networks where IPv6 goes nowhere, and says when it can't reach the other device.

## [0.5.0] - 2026-11-09

### Added
- Catcher for Chrome, Edge and Firefox: save a page, a selection or a link as a note in Kolada.
- Search in Beam: Ctrl+F (⌘F on a Mac) finds a beam.
- A note opened from search opens on the words you searched for, tinted until you edit it.
- Search results and the grid's cards show the words they matched.
- In the grid, a pill at the window's foot shows where the notes come up from.

### Changed
- A note's frontmatter folds to one quiet line above its title; a caught page shows its site and the day it was caught.
- The side menu's shadow is softer.

### Fixed
- The side menu's pin docks it beside the note instead of closing it.

## [0.4.10] - 2026-11-08

### Added
- Paste a screenshot, or a picture's path, and the picture goes in.
- A note exported as Markdown takes its pictures with it.
- Mac: typing follows the system's text replacements and spelling correction.
- Android: the key bar puts in a table.

### Changed
- A beamed note's card shows its headings and pictures, not its Markdown.
- Mac: Cmd+arrows and Control-A, E and K follow Arabic lines and paragraphs.
- Beams and synced changes wait on the server for a day at most.

### Fixed
- Android: the caret stays in sight when the keyboard is up.

## [0.4.8.1] - 2026-11-04

### Fixed
- Mac: Cmd+Backspace deletes to the line's start, and no longer moves the note to the trash.
- Android: Ctrl+Backspace deletes the word before the caret, and no longer moves the note to the trash.

## [0.4.8] - 2026-11-03

### Added
- Kolada for Android (Android 11 and later), as a direct download.
- A welcome screen on first launch: bring in your notes, choose writing help, pair a device.
- Import from Google Keep and Bear, and on the Mac from Apple Notes.
- Notes can show as a grid of cards, with its own search.
- A command palette: Ctrl+K or Ctrl+P (⌘P on a Mac).
- Move, duplicate and sort lines, type at several carets, and fold sections under headings.
- Math in notes: $…$ and $$…$$, as Obsidian writes them.
- Double-click a picture to see it full size.
- Paste a picture copied in Explorer, Photos or the Finder.
- Settings: choose the note's font, and turn off the louder features.

### Changed
- Pictures in list items and quotes show as pictures.
- A picture that isn't in the vault shows as a quiet tile with its name.
- Icons are filled, the same on every platform.
- Beams show up to six lines without a tap.
- Mac: VoiceOver says whether a folder is open or closed.
- Mac and Linux: an import says what came in, and what stayed behind.

### Fixed
- The notes folder chosen at install is the one Kolada opens.
- Long titles mixing Arabic and English end in "…" on the right side.
- Key names like Ctrl+P are no longer marked as misspelled.
- After a crash, Kolada opens on your notes.

## [0.4.7] - 2026-11-01

### Added
- Mac: VoiceOver reads notes and every button.

### Fixed
- Mac and Linux: notes added while Kolada was closed show in the side menu at once.

## [0.4.6] - 2026-11-01

### Added
- A link's card can copy, edit or remove the link, as well as open it.

### Changed
- The caret blinks while you work, then rests.
- Mac: headings are ⌥⌘1–3 and body text ⌥⌘0; ⌘H hides Kolada, and there's a Window menu.

### Fixed
- Lines that mix right-to-left and left-to-right words read in the right order.
- The caret moves the moment you press an arrow key.

## [0.4.5] - 2026-10-29

### Fixed
- Synced notes keep their real dates, and ones that arrived with the wrong date are fixed.

## [0.4.4] - 2026-10-29

### Added
- Beam up to 10 pictures at once, and save or copy them all.
- Settings can check for updates now.

### Changed
- Settings › Devices shows each device by a clear name and its own icon, and you can rename this one.
- Beam, menus, panels and the side menu have clearer surfaces and buttons.
- Beam recognises passwords better.

### Fixed
- Paired devices keep their names after you remove one.
- Buttons in Settings read clearly in both themes.

## [0.4.3] - 2026-10-28

### Added
- Beam: send text, links, passwords and pictures between your devices.
- Press Alt+Z to beam what you copied (Option+Z on the Mac).
- Pair your devices once, with a code or by scanning it with your phone.
- Beam stays open as you send, and a check shows when it arrives.
- Click a long beam to read it all, or open it as a note.
- A password you beam is copied once, then leaves the clipboard.
- Sync: your notes stay the same on every device you pair.
- If two devices change a note, the other version is kept in its history.
- Linux: Beam, and the AI writing assistant.

### Changed
- Search stays open while you open its results, and its ✕ ends it.
- New note has a new + icon.

### Fixed
- The AI writing assistant fixes Korean again, and leaves correct Portuguese as it is.
- A saved note keeps the date it was created.
- Note history keeps versions written by a newer Kolada.

## [0.4.2] - 2026-10-26

### Added
- Windows: AI writing assistant. It fixes typos, spelling and grammar as you type in nine languages, and sums up long notes in one line.

### Fixed
- Windows: the side menu pins again after minimal mode.
- Windows: writing help rests while Kolada is hidden, and ending it in Task Manager keeps it ended.

## [0.4.1] - 2026-10-21

### Added
- Linux: the .tar.gz install updates itself, an AppImage, reminders, and New Note and Search on Kolada's icon.

### Changed
- Mac: typing redraws only what changed, and Kolada opens as fast as an empty Mac window.

### Fixed
- Linux: input methods type each word once.
- Linux: PDF export works where the browser's sandbox can't start.

## [0.4.0] - 2026-10-21

### Added
- Kolada for Linux, as a .deb and a .tar.gz.
- The Mac app catches up with Windows: clean editing, share links, links with ⌘K, reminders and the writing-model choice.
- The Mac app updates itself.
- Word, PDF and web pages dropped on the Mac become notes.

### Fixed
- A folder opened with Kolada on Windows opens as the vault.

## [0.3.1] - 2026-10-15

### Fixed
- Writing help now arrives with updates.

## [0.3.0] - 2026-10-15

### Added
- Notes show their formatting without Markdown symbols.
- Share a note as a link.
- Ctrl+K links words to a note or a page.
- A formatting bar over selected text.
- Seven text sizes.
- Choose a writing model on first run.

### Changed
- The toolbar stays hidden until you need it.
- Related notes start off.

### Fixed
- Emoji draw in colour on Linux.

## [0.2.0] - 2026-10-14

### Changed
- Notsy is now **Kolada**, at [kolada.app](https://kolada.app).
- A new look, with a teal accent and a graphite dark theme.
- The Mac app is signed and notarized.

### Fixed
- Writing help starts right away again.
- Reminders arrive on time.

## [0.1.1] - 2026-10-11

### Added
- A new installer.
- The first Mac beta, for Apple silicon.

## [0.1.0] - 2026-10-10

### Added
- Install from the website, with automatic updates.

## [0.0.1] - 2026-10-10

### Added
- The first release, in the Microsoft Store.

[0.4.2]: https://github.com/bloodyhill/kolada/releases/tag/v0.4.2
[0.4.1]: https://github.com/bloodyhill/kolada/releases/tag/v0.4.1
[0.4.0]: https://github.com/bloodyhill/kolada/releases/tag/v0.4.0
[0.3.1]: https://github.com/bloodyhill/kolada/releases/tag/v0.3.1
[0.3.0]: https://kolada.app
[0.2.0]: https://github.com/bloodyhill/kolada/releases/tag/v0.2.0
[0.1.1]: https://kolada.app
[0.1.0]: https://kolada.app
[0.0.1]: https://apps.microsoft.com/detail/9pjf28mdqqt4
