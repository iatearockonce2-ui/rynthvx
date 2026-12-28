# VOCALOID6 engine (native, pure Rust)

RynthVX renders VOCALOID6 voice packages on-device with a vendored copy of
Freeloid's pure-Rust OpenV6 renderer. It is compiled into the app like any other
Rust dependency (no DLLs, no emulation, no network) and works on iOS.

Voicebanks and models stay user-supplied: nothing from `VOCALOID6/Model` or
`VOCALOID6/Runtime` is bundled or committed.

## Vendored crates

Copied from Freeloid `90a5674` ("Release v1", `https://git.freeloid.com/irratium/freeloid`)
into `native/freeloid/`, keeping the original relative layout:

| Crate | Path | License |
| --- | --- | --- |
| `freeloid-engine-api` | `native/freeloid/engine-api` | MIT |
| `freeloid-g2p` | `native/freeloid/engines/g2p` | MIT AND GPL-3.0-only (CMUdict, OpenSV) |
| `freeloid-engine-v6` | `native/freeloid/engines/v6` | MIT (port of BudweiserLinuxPort / OpenV6) |

They are excluded from the Cargo workspace (`Cargo.toml` `exclude`) and built
only as path dependencies of `rynthvx`. The notice/license files shipped by
each crate are kept next to it.

`freeloid-g2p` embeds `english-g2p.onnx` (1.77 MB), a CMU dictionary and an
OpenSV-derived table; the English G2P therefore works without `G2PAManager_ENG.dll`.
That crate is GPL-3.0-only in part, so binaries built with it inherit GPL-3.0
redistribution obligations even though RynthVX itself is MIT.

Small RynthVX additions to the vendored `engines/v6/src/lib.rs` (worth
upstreaming):

- `VoiceBank::model_paths()` and `VoiceBank::language_id()`;
- `ScoreNote`, `RenderedScoreNote`, `ScoreRender`, `V6Engine::render_score()`
  (samples including the 0.5 s preroll, MIDI pitch frames, surviving notes with
  phoneme tokens and their position rows);
- `V6Engine::language_ids()` (the package's `Languages` bitmask, in engine ids).

## Voice package format

A package is a directory with two small text files; model files are either
inside it or pointed to by `model_directory`:

```yaml
# v6.yaml
format_version: 1
bank_id: ADACHIREI            # must match a key in bank.json (any stable id works)
language_id: 0                # 0 Japanese, 1 English, 4 Chinese (package default)
model_directory: C:/Program Files/Common Files/VOCALOID6/Model/Adachi Rei V6 for VOCALOID
```

```json
{"Components\\ADACHIREI":{"PModelName":"Adachi_Rei_V6","TModelName":"Adachi_Rei_V6","NPIdx":0,"Languages":19}}
```

- `Languages` is a bitmask: bit 0 Japanese, bit 1 English, bit 4 Chinese
  (`19` = all three). Optional fields seen in Freeloid packages: `TIdxs1…`,
  `ParamExp`, `ParamDyn`, `PModelName`/`TModelName`.
- `model_directory` is relative to the package directory when not absolute.
- Models resolve inside the model directory as `<TModelName>.vtb2` (timbre),
  `<PModelName>.vpit` (pitch; falls back to `VOCALOID6.vpit`) and
  `<TModelName>.vtmg` (timing; falls back to `VOCALOID6.vtmg`). A bank with no
  own `.vtmg` (e.g. `asa`) needs `VOCALOID6.vtmg` in the same directory.
- Display name comes from `character.txt` (`Name=`) or `character.yaml`
  (`name:`), falling back to the folder name. Artwork comes from `character.yaml`
  images/portraits, falling back to `icon.png`, `standing.png`, `banner.png`,
  `portrait.png`, `logo.png` (`icon.png` is the square icon, the portrait is the
  full-body image).

### Raw VOCALOID6 model folders (no `v6.yaml` / `bank.json` needed)

Folders installed by the VOCALOID6 editor (`C:\Program Files\Common Files\VOCALOID6\Model\*`)
are plain folders of `<name>.vtb2`, `<name>.vpit` and `<name>.vtmg` files and do
not contain a package. RynthVX recognizes any folder with at least one `.vtb2`
file as a raw VOCALOID6 model folder and describes it from the files present:

- Every `.vtb2` file becomes one voice (`<TModelName>` = file stem,
  `PModelName` = matching `.vpit` stem when present, otherwise `VOCALOID6`
  with the shared `VOCALOID6.vpit` from the folder or its parent `Model`
  folder). A missing own `.vtmg` uses the shared `VOCALOID6.vtmg` from the
  folder or its parent; without either file the voice is reported in scan
  warnings instead of being listed.
- `bank_id` is derived from the folder name (plus a hash suffix for folders
  with several models), `language_id` defaults to 0 (Japanese) and `Languages`
  is `19` (Japanese, English, Chinese), so any per-track language override
  works.
- The voice name comes from `character.txt` / `character.yaml` in the raw
  folder, otherwise the folder name; with several models the stem is appended
  as `Name (Stem)` so entries stay unique.
- On first scan RynthVX materializes a small package under
  `Library/Application Support/RynthVX/vocaloid6-packages` on iOS
  (`%LOCALAPPDATA%\RynthVX\vocaloid6-packages` on Windows; set
  `RYNTHVX_V6_PACKAGE_DIR` to override). It contains the generated `v6.yaml`,
  `bank.json`, `character.txt`, hard links to the model files (copied when
  hard links are unavailable, e.g. iCloud/external storage on iOS), and any
  `character.yaml` / artwork files found beside the models. The raw folder is
  never modified. A stamp file makes later scans reuse the package and rebuild
  it only when the raw model files change.
- Add the folder containing the raw voicebanks (for example the `Model`
  folder copied to the iPad, or individual voice folders) to Manage Voices, or
  pass it directly to `rynthvx-v6`.

An explicit package folder like `freeloid\test\AdachiRei\` (with `v6.yaml` +
`bank.json`, optionally pointing at models elsewhere through
`model_directory`) also still works.

## Track and score mapping

- Phrase grid: 120 BPM, 480 ticks per quarter (960 ticks/s), anchored at the
  first active note; output origin = anchor − 0.5 s preroll; 44.1 kHz mono.
- Each phrase is rendered by the engine's own G2P (`phonemize_score`): the
  package/track language is used for every note; lyrics may use kana, romaji,
  English, pinyin, `-`/`ー`/`!con`/`+` continuations (normalized to the
  engine's `+`) and VOCALOID6-style decorations. Manual note phonemes are
  passed as engine phoneme tokens unchanged.
- Track `languageOverride`/`language` naming Japanese, English or Mandarin
  selects that engine language when the package's `Languages` mask allows it;
  otherwise the package default (`v6.yaml` `language_id`) is used.
- The engine is monophonic: overlapping notes are clipped at the next onset and
  simultaneous onsets are reported as note errors, as in the V7 adapter.
- Rest and breath notes are dropped by the engine (breaths are not forwarded
  yet). Pitch comes from the engine's pitch model: MIDI-number frames every
  5 ms restricted to sung spans.
- Vibrato, expression coordinates, Tone Shift and AI retakes are disabled in the
  UI for this family, matching V7.

## Command line

```
cargo run --release --bin rynthvx-v6 -- <package-or-model-directory> <output.wav>
cargo run --release --bin rynthvx-v6 -- --list <package-or-model-directory>
```

Both accept a package directory or a raw VOCALOID6 model folder (or a folder
containing them). The render command builds a 5-note あいうえお demo phrase
(`Project` tempo 120 BPM) through the same `Planner` and `Vocaloid6Renderer`
used by the editor.

## Known limits / follow-ups

- No pitch-curve or controller forwarding yet (engine defaults for vibrato and
  AI parameters; `Dynamics`/`Expression`/`S5Air`/`S5Character` curves ignored).
- One language per phrase (no per-note language switching).
- A lyric the G2P cannot convert fails the whole phrase with a message naming
  the note, rather than muting just that note.
- Output is quiet: the CLI test render peaked at −18 dBFS (RMS −31.8 dBFS);
  no normalization is applied yet.
- The render cache identity hashes the package configuration and model file
  names/sizes, not model contents (voicebanks are hundreds of MB).
- No ZIP archive import UI yet; the vendored crate has
  `install_voice_archive_with_status` if we want it.
- Raw model folders default to Japanese (`language_id: 0`) and report all
  three languages as supported; installed folders carry no language metadata
  to read. Artwork and character names are only picked up when the raw folder
  ships `character.yaml` / `character.txt` / icon files.
- A raw folder with several `.vtb2` files lists one catalog entry per model,
  but selecting that folder directly (outside the catalog) picks the first
  model alphabetically.
