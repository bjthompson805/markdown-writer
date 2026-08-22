# markdown-writer

A lightweight Markdown and reStructuredText viewer that toggles into a
plain-text Markdown writer. No browser engine, no background processes —
open a file, it renders; press `Ctrl+E` and it becomes an editor.

- **Fast startup** — native GUI (`eframe`/`egui` over OpenGL), no embedded
  browser or webview
- **Local only** — reads and writes only the file you give it; no network
  access, no file watching, no daemon
- **Two modes, one window** — `Ctrl+E` (or the corner button) toggles
  between a read-only rendered view and a plain-text editor over the same
  in-memory document
- **Not just Markdown to view** — `.md`/`.markdown`/`.mkd` render as
  CommonMark and can be edited; `.rst`/`.rest` are converted through a
  built-in reStructuredText importer and stay view-only (see
  [Supported reStructuredText](#supported-restructuredtext))
- **Cross-platform** — Linux, macOS, and Windows (see [Status](#status))

## Usage

```
markdown-writer path/to/file.md
```

Opens the file in read-only View mode, exactly like a viewer. Press
`Ctrl+E` (or click the button in the top-right corner) to switch into
Write mode and start editing; press it again to switch back and see the
rendered result.

Run with no arguments to start a blank, untitled document directly in
Write mode:

```
markdown-writer
```

## Keyboard shortcuts

| Shortcut         | Action                              |
|------------------|--------------------------------------|
| `Ctrl+E`         | Toggle View / Write mode              |
| `Ctrl+S`         | Save (Save As if the document is untitled) |
| `Ctrl+Shift+S`   | Save As                               |
| `Ctrl+Z`         | Undo                                   |
| `Ctrl+Shift+Z` / `Ctrl+Y` | Redo                          |
| `Ctrl+R`         | Reload the current file from disk     |

Undo/redo, save dialogs, and the unsaved-changes prompt on close only
apply in Write mode, and only for editable documents (see below).

## Installing

Installers are built with [`cargo-packager`](https://docs.rs/cargo-packager).
It writes one output directory per invocation, so to keep each format in
its own `target/dist/<format>/` subdirectory rather than all mixed
together, run it once per format - whichever of these apply to your OS,
from the project root:

```
cargo install cargo-packager --locked

cargo packager --release --formats nsis --out-dir target/dist/nsis        # Windows: .exe
cargo packager --release --formats wix --out-dir target/dist/wix          # Windows: .msi
cargo packager --release --formats deb --out-dir target/dist/deb          # Linux: .deb
cargo packager --release --formats pacman --out-dir target/dist/pacman    # Linux: PKGBUILD + tarball
cargo packager --release --formats dmg --out-dir target/dist/dmg          # macOS: .dmg
```

There's no AppImage (deliberately excluded). `.rpm` isn't a
`cargo-packager` format, so it's built separately - see [RPM
(Fedora/RHEL/openSUSE)](#rpm-fedorarhelopensuse) below.

The pacman output isn't an installable package by itself - it's a
`PKGBUILD` recipe plus a source tarball, meant to be built with `makepkg`:

```
cd target/dist/pacman
makepkg -si   # builds markdown-writer-0.1.0-1-x86_64.pkg.tar.zst and installs it
```

Drop the `-si` (install + resolve deps automatically) to just build the
package without installing it.

**No separate `-debug` package:** `cargo packager` always writes
`options=(!lto)` into the generated `PKGBUILD` with no config knob to add
anything else to it. On a system with `debug` enabled in
`/etc/makepkg.conf` (Arch's own default), `makepkg` auto-generates a
`markdown-writer-debug` package alongside the real one, regardless of
whether the binary actually has debug symbols to split out (the release
profile here already strips them - see `[profile.release]` in
`Cargo.toml` - so that package would otherwise ship nearly empty). Patch
the generated `PKGBUILD` before running `makepkg` to opt out for this
package specifically, without touching your system-wide makepkg.conf:

```
sed -i 's/^options=(!lto)$/options=(!lto !debug)/' target/dist/pacman/PKGBUILD
```

### RPM (Fedora/RHEL/openSUSE)

Built with [`cargo-generate-rpm`](https://docs.rs/cargo-generate-rpm)
instead, since `cargo-packager` doesn't support this format. It packages
the release binary directly (no spec file or `rpmbuild` needed) using the
`[package.metadata.generate-rpm]` config in `Cargo.toml`:

```
cargo install cargo-generate-rpm --locked
cargo build --release
strip -s target/release/markdown-writer
cargo generate-rpm --output target/dist/rpm
```

Each installer registers the app as an "Open with" option for
`.md`/`.markdown`/`.mkd`/`.rst`/`.rest` files (via each OS's native file
association mechanism) and installs the app icon. None of them force the
app to become the *default* handler for those extensions — that's a
per-user choice made through the OS's own "Open with" / "Default apps" UI.

**Building the Windows installer from WSL:** don't install a Linux/mingw
cross-toolchain for this. WSL can run Windows executables directly, so if
Rust is installed on the Windows side (via `rustup` there, not inside WSL),
just invoke its `cargo.exe`/`cargo-packager.exe` from within WSL instead of
the Linux `cargo`:

```
cargo.exe install cargo-packager --locked
cargo.exe packager --release --formats nsis --out-dir target/dist/nsis
cargo.exe packager --release --formats wix --out-dir target/dist/wix
```

This runs as a genuine Windows process against the MSVC toolchain, so NSIS
and WiX (which `cargo-packager` downloads on demand) work natively - no
Wine, no cross-compiling `winresource`'s icon embedding, no `windres`.

## Building from source

Requires a Rust toolchain (stable). From the project root:

```
cargo build --release
cargo test
```

The release binary lands at `target/release/markdown-writer` (or
`markdown-writer.exe` on Windows).

## Supported Markdown

Standard CommonMark via [`egui_commonmark`](https://github.com/lampsitter/egui_commonmark)
in View mode: headings, lists, tables, code blocks with syntax
highlighting, blockquotes, links, and local images. Block-level raw HTML
(`<div>`, `<img>`, `<hr>`, `<br>`) is handled on a best-effort basis;
inline raw HTML mixed into a paragraph (e.g. `<kbd>` badges) is not, since
the underlying renderer has no hook for it. Remote images aren't fetched —
this app makes no network requests by design.

Write mode is a plain-text editor over the same Markdown source — there is
no live syntax highlighting yet (a bundled but not-yet-wired-up iA Writer
Mono font in Italic/Bold/BoldItalic sits under `assets/fonts/` ready for
that).

## Supported reStructuredText

`src/importers/rst.rs` is a hand-rolled, best-effort RST → CommonMark
converter (not a full docutils/Sphinx implementation). It handles the
common subset: section titles (over/underline adornment), bullet and
ordered lists, literal blocks (`::`), `code-block`/`note`/`warning`
directives, and inline markup (strong, emphasis, literal, named
hyperlinks). Tables and cross-references aren't supported.

Since this conversion only runs one way, `.rst`/`.rest` files are
**view-only** — the mode-toggle shortcut and button are unavailable for
them. Adding another read/write format follows the pattern for other
importers: drop a converter in `src/importers/` that produces CommonMark
text, and register its extension in `src/importers/mod.rs` and in
`can_edit` (`src/mode.rs`) if it should stay view-only like RST.

## Font

Write mode uses [iA Writer Mono](https://github.com/iaolo/iA-Fonts),
bundled under the SIL Open Font License 1.1 (`assets/fonts/OFL.txt`). The
font is copyright Information Architects Inc. and based on IBM Plex,
copyright IBM Corp.

## Status

| Platform | Status |
|----------|--------|
| Linux    | Working — `.deb` and Pacman via `cargo packager`, `.rpm` via `cargo-generate-rpm` |
| macOS    | Working — `.dmg` via `cargo packager` |
| Windows  | Working — `.exe`/`.msi` via `cargo packager` |

## License

MIT — see [LICENSE](LICENSE).
