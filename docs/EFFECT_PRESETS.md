# Effect Presets

Effect Presets save an ordered chain of built-in effects: their settings, order, and
individual enabled states. They work without AI models or additional plugins.

## Apply and customize

1. Open an effect rack and click **Presets…** beside the processor controls.
2. Search by name, description, or effect. Filter **All**, **Built-in**, **My presets**,
   or a category. Select a preset to inspect its effects and saved settings.
3. Choose **Replace chain** or **Add to chain**. Use normal Undo/Redo to reverse the
   entire application in one step. Replacement removes the previous chain, including
   its per-effect shortcut assignments; Undo restores them.
4. Close the library to adjust effects in the normal rack. A bypassed rack stays
   bypassed: enable it to hear the applied chain. Presets do not change routing,
   node gain, mute, device selection, or recording configuration.

The library contains 22 original PirateWave presets informed by effects-based
Voicemod definitions and the six-voice research described below. Built-ins cannot be overwritten or
deleted. Choose **Save a copy** to create a personal version. These are character
approximations, not exact Voicemod sound or preset-file compatibility. See the
[research and limitations](EFFECT_PRESET_RESEARCH.md) for source classifications.

## Create, update, and remove

- Build a chain in a rack and choose **Save chain as preset…**. Enter a name,
  description, and category, then save. Duplicate names receive a numbered suffix.
- To edit a personal preset's effects, apply it, edit the rack, reopen Presets, select
  the personal preset, and choose **Update preset from this chain…**. Review the
  details and click **Update preset**. This explicitly replaces its saved chain.
- **Rename / details…** changes metadata without capturing the current rack.
- **Delete…** asks for confirmation. Deletion never changes chains already used in
  a workspace. Existing workspace chains are independent snapshots, not live links.

Personal presets are shared across workspaces and saved separately in
`effect-presets.json` beside application settings. Built-in presets are bundled into
the executable. Updating the app's built-ins does not modify saved workspace chains.

## Import and export

Use **Import…** to select a `.piratewave-presets.json` file. Imported entries always
become new personal copies with fresh identities; they never replace existing
presets. Name collisions receive numbered suffixes. The complete file must validate
before any entries are added.

Export the highlighted entry with **Export preset…**, check several entries and use
**Export selected**, or choose **Export my presets…** for the entire personal library.
Built-ins may be exported too. Export files contain effect settings only, with no
device identities, shortcuts, AI models, plugin binaries, or audio recordings.

A preset contains 1–16 effects. Applying it must also respect the workspace limit of
128 total effects. Files and personal libraries are limited to 8 MiB and 1,024 entries.
Unsupported versions, extensions, unknown parameters, invalid values, and malformed
files are rejected with an error. Presets cannot save VST or AI node configuration.

If the personal library is corrupt or unreadable, the app preserves it and disables
personal-library changes. Built-ins remain usable. Back up and repair or move the
reported file, then click **Reload personal library**. Failed saves leave the prior
in-memory library intact.

## Development checks

```powershell
cargo test --locked -p piratewave-core -p piratewave-desktop effect_presets
cargo run --release --locked --example effect_presets_check
cargo run --locked --bin piratewave-desktop -- --presets-ui-smoke
```

The speech-render check writes WAVs and peak/RMS/allocation results beneath
`dist/preset-auditions`. It uses the existing `docs/audio/voice-clean.wav` fixture;
it does not open audio devices. The native screenshot fixture writes four views
beneath `dist` using an in-memory library without loading or saving user presets.

### Validation record — 2026-11-29

The feature was checked in a separate clean worktree, excluding the development
checkout's unrelated audio changes. `cargo fmt --all -- --check`,
`cargo test --offline --locked --workspace --all-targets`,
`cargo clippy --offline --locked --workspace --all-targets -- -D warnings`, and the
native desktop build passed. Existing warnings in the vendored VST dependency remain.

Initial release validation: four native screenshots were inspected: built-in browsing, a personal preset at the
minimum window size, metadata editing at 125% scaling, and a simulated corrupt-library
recovery message. Interaction tests also exercise save/update, delete cancellation
and confirmation, replacement/append, and one-step undo/redo.

Initial release validation: all sixteen original chains rendered the bundled 16 kHz speech fixture with zero processing
allocations, no processor faults, finite non-silent output, and peaks below full scale
(observed peaks 0.138–0.794). The separate stability test exercises 8, 44.1, 48, 96, and
384 kHz input, silence, voiced bursts, loud transients, irregular blocks, and resets.
These checks validate PirateWave's implementations; they do not establish an A/B
listening match with Voicemod. See the [research limitations](EFFECT_PRESET_RESEARCH.md).

## Live Test

Click **Test** beside a rack's Presets button, or **Test preset** in the preset library.
The first test uses the system default input and output. Speak into your microphone;
use headphones to avoid feedback. Test runs independently of workspace routes and
starts at -12 dB. Its floating controls offer level and dry comparison, and device
overrides while stopped. Default endpoints are resolved again on each start.

Rack edits, including individual effect toggles, update the live test. During a
preset test, selecting another preset switches the test without applying or saving
it. Structural chain changes crossfade over 50 ms. Stop test, closing its window,
closing the preset library during a preset test, changing workspaces, removing the
tested rack, or opening an audio workbench tool stops the test. Global Stop audio
and Stop sounds also stop it. Audio-device failures stop the session with an error.
The main mix may still be running; stop it first if you want to hear only Test.

The library now contains 22 presets, including Megaphone, Battlefield Radio,
Trash Mic, Voice Enhancer, Tactical Mic, and Deep. Device Voice adds adjustable
high/low cuts, saturation, bit depth, sample hold, gated hiss, crackle and dropouts.
These six are independently authored interpretations. Battlefield Radio is a DSP
interpretation of a source voice officially tagged AI. Exact source chains and
perceptual equivalence are unverified; see [six-voice research](VOICEMOD_SIX_VOICES_RESEARCH.md).
No proprietary models, impulse responses or audio assets are included.

### Test and six-voice validation (December 2, 2026)

The isolated workspace suite passed 349 tests with 12 existing hardware/oracle tests
ignored; formatting and workspace Clippy checks passed. Tests cover audition chain
crossfades, dry mode, enable toggles, live edits, workspace isolation and stop on
source removal/workspace changes. Device Voice checks cover filter response, silence,
reset determinism, block partitioning and parameter extremes. All 22 presets rendered
the speech fixture with zero sample-processing allocations and no clipped samples.
The six new release renders used 0.16-1.73% of realtime on this machine; this is a
fixture benchmark, not a live-device latency guarantee. Native UI smoke covers five
screens, including preset Test controls, without opening audio devices. Listening
comparison and a live microphone/headphone session remain unverified.
