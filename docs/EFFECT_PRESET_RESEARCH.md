# Effect preset research and provenance

## Result and scope

The initial library contains sixteen independently authored PirateWave chains inspired by **verified DSP-only Voicelab preset definitions** in the installed Voicemod 3.17.68 application. The investigation recovered shipped configuration data, including explicit DSP/AI classification, named voices, their submodule selections, and parameter arrays. It did not recover the full native DSP algorithms or establish sample-identical behavior.

The bundled JSON contains only PirateWave effect IDs and independently selected settings. No Voicemod executable code, JavaScript, images, models, impulse responses, or recordings are shipped. Voicemod names appear below only to identify the research references. PirateWave names are original descriptions.

## Targets and evidence

Inspection date: 2026-11-29 (America/New_York).

| Artifact | SHA-256 |
| --- | --- |
| Supplied `C:/Program Files/Voicemod V3/Voicemod.exe` | `047ccfe04b2a9b63b95958a59b72c93c87670eb246ff3d34e64ab59842ab1c71` |
| Installed `%LOCALAPPDATA%/VoicemodV3/app/last/Voicemod.exe`, file version 3.17.68 | `4fe9eb647341a851236a3d6b733976cba38987410088a1f59f6bbbe255e52a89` |
| `%LOCALAPPDATA%/VoicemodV3/cache/voicelab-assets-matrix.json` | `129ed026fd04e7b377a02bdd9704819cf3da4d4c66d97da5109fec0d884337a4` |

REA identified the supplied executable as an x86-64 PE. A read-only byte inspection of that executable found `last` and `Local/VoicemodV3/app` near file offset `0x487b2e`; the corresponding installed application was present. This is a static installation relationship, not an observed launcher execution. No Voicemod process was running during the final process check.

The installed application's Qt resource data includes zlib-compressed JavaScript configurations. A bounded local extraction decompressed individual streams, preserving source offsets and decoded hashes. A static Babel AST reader then admitted only literal values, objects, arrays, unary booleans/numbers, `JSON.parse` of literal text, and literal string splitting. It never evaluated the application or its startup code.

REA 6.4.0 independently parsed the nine extracted configuration files as inert JavaScript: 9 parsed files, 0 parse failures, 219,945 text bytes. Evidence:

- Application analysis: `ev_4d78bce4d9890fddd8b4669f0b4bf16ad5a27f95c672ced90957746d92846b19`.
- Summary view: `ev_421ba32d5a7e22cee5f1064446b261f6e7ab5bbdcf05e1efe61518a6dbdb61e7`.
- Extracted directory digest: `2f875ea886183c6b6673e3f6b991ac1bf9ae8c43878fb989272779d0bd1b1d05`.

REA's complete-within-view inventory is not proof of complete program semantics: the semantic graph reported 158 unknowns, and no runtime execution was observed. Raw analysis and extracted proprietary resources remain in ignored `dist/preset-research/`, including `rea-js-evidence.json`; they are not product assets or release contents.

### Source-bound configuration anchors

Offsets are original PE file offsets of the zlib stream, not virtual addresses. Hashes cover the complete decoded JavaScript bytes.

| Config | Stream offset | Decoded bytes | Decoded SHA-256 |
| --- | --- | ---: | --- |
| `powerpitch2` | `0x17612d6` | 11,310 | `fbd1903a73998bbcffb737bfea11416b647de5f0ead03f740242f5426faa60e2` |
| `mics` | `0x141a48d` | 10,444 | `6a548678fcc88a8d225b0c7b3230b509b61ac111a020c9ef28024634e9f8c4a4` |
| `robots` | `0x1971f92` | 32,907 | `dcae9997b83f6327d3e439a0e3a0d44ae6bb9566ae1461e85a24ea50b6ae5d3d` |
| `iconics` (excluded AI) | `0x116ad15` | 25,197 | `dc3ca67377201857158f9814ce6397e9f136cabfacca60dd12dda1daa7577a45` |
| `persona2` (excluded AI) | `0x1763caf` | 28,395 | `c6d6dcc0a483cda5168c917f797ce5fe03f516739e9a43a3d69acc0e7add5ad0` |

These anchors can be reproduced with Python's `zlib.decompress(executable_bytes[offset:])` and `hashlib.sha256(decoded).hexdigest()`, using the matching executable hash above. This does not require executing Voicemod.

### Native-analysis limitation

The MCP Ghidra provider initially lacked `GHIDRA_INSTALL_DIR`. The already installed Ghidra 12.1.4 and JDK 21 were found and selected only in the research CLI process's environment; global configuration was not changed. A native REA search against the 41 MB installed application terminated with `provider_timeout` after 330,000 ms. No successful native decompilation result is claimed. The curated selection instead uses the directly recovered shipped voice configurations and their literal DSP classifications, corroborated by the asset dependency matrix.

## Classification and selection

`powerpitch2`, `mics`, and `robots` each explicitly declare `moduleTech: DSP`. Their entries below resolve to specific parameter arrays through `submodulePresets`. In contrast, `persona2` and `iconics` declare `moduleTech: AI` and are excluded. The asset matrix also lists neural weight resources for AI families; filenames alone were not used to classify any included voice.

Selection deliberately avoids active sample or convolution paths:

- Selected PowerPitch2 voices enable only the first pitch branch. EQ and the second pitch branch are disabled. They do not select external samples.
- The selected Mics entries both use `mics_damage_000` and `mics_convolution_000`, whose enable values are zero; their active tonal operation is EQ.
- The four selected Robots entries all use `robots_vocoder_000` (disabled), zero glitch selection and zero damage amounts. None selects Robotifier style 3, which the asset matrix associates with an external impulse response. L.I.E.S. and CyberGhost disable Robotifier entirely; Fixbit and Bloopy use style 1.

Controls and array order are observed configuration facts. Their physical transfer functions, the native execution order, and hidden implementation details remain unknown. PirateWave's serial processing order is an original design, not a recovered Voicemod routing graph.

## Bundled presets and reference mapping

All chains end with PirateWave's limiter at -2 dBFS and 65 ms release. This is an original output guard, not a recovered Voicemod setting. Pitch shifts use PirateWave's existing algorithm and do not claim formant preservation. Robotifier/robotic-style approximations use PirateWave's synthesized vocoder, resonator, and flanger; these are deliberately not labeled exact matches.

| PirateWave preset | Verified Voicemod reference | Observed source settings | PirateWave interpretation and limitation |
| --- | --- | --- | --- |
| Abyssal Voice | PowerPitch2 / Extreme Low | First pitch -9, style 1, mix 100; second branch off | -9 semitones, full wet; same transposition intent, different pitch algorithm |
| Dark Giant | PowerPitch2 / Super Low | First pitch -5, style 1, mix 100; second branch off | -5 semitones, full wet |
| Low Narrator | PowerPitch2 / Low | First pitch -2, style 1, mix 100; second branch off | -2 semitones, full wet |
| Bright Character | PowerPitch2 / High | First pitch +2, style 1, mix 100; second branch off | +2 semitones, full wet |
| Pocket Sprite | PowerPitch2 / Super High | First pitch +5, style 1, mix 100; second branch off | +5 semitones, full wet |
| Helium Character | PowerPitch2 / Extreme High | First pitch +9, style 1, mix 100; second branch off | +9 semitones, full wet |
| Bright Automaton | PowerPitch2 / Robo Up | First pitch +5, style 0; second branch off | +5 pitch into a partially wet 180 Hz robot vocoder and light 360 Hz resonance; original approximation of the robotic style |
| Bass Automaton | PowerPitch2 / Robo Down | First pitch -5, style 0; second branch off | -5 pitch into a partially wet 85 Hz robot vocoder and 170 Hz resonance |
| Tin Toy High | PowerPitch2 / Cartoon Up | First pitch +5, style 2; second branch off | +5 pitch, high-pass, light hard saturation, bright EQ; approximation of the deliberately inexpensive cartoon timbre |
| Tin Toy Low | PowerPitch2 / Cartoon Down | First pitch -5, style 2; second branch off | -5 pitch, warm saturation, mid-focused EQ |
| Crisp Microphone | Mics / Super Crisp | EQ bass/mids/treble 40/40/90; damage and convolution off | Shelves/bell at -1.5/-1.5/+4 dB; EQ direction retained, proprietary normalized-value mapping not assumed |
| Warm Clear Microphone | Mics / Deep And Clear | EQ bass/mids/treble 80/40/80; damage and convolution off | +3/-1.5/+3 dB, matching the broad smile-shaped tonal intent |
| Workshop Bot | Robots / Fixbit | Resonator modulation 6/84, mix 40; Robotifier style 1, modulation 34, amount 29; vocoder off | Moderate 190 Hz tuned resonance and a slow moving comb filter; no glitch/audio samples |
| Bubble Circuit | Robots / Bloopy | Resonator modulation 10/10, mix 40; Robotifier style 1, modulation 78, amount 92; brighter Vibes; vocoder off | Brighter 420 Hz resonance, faster/deeper flanger, high lift; source modulation percentages are not treated as hertz |
| Hollow Machine | Robots / L.I.E.S. | Resonator modulation 50/85, mix 80; Tone/Robotifier/Vocoder off | Stronger 145 Hz tuned feedback resonance with subtle EQ |
| Spectral Circuit | Robots / CyberGhost | Resonator modulation 34/100, mix 50; Tone style 1, color 53, tone 100; Robotifier/Vocoder off | Partly wet upward pitch, bright 620 Hz resonance and high shelf; Tone's proprietary transfer function is not reproduced |

### Exclusions

- Persona OG, Persona2, and Iconics: explicitly AI/model-based.
- Mixed user voices: not included merely because one selected module is DSP; no claim is made about their complete chains.
- Sample-backed robot variants, device/telephone filters, helmets, masks, and convolution Spaces: omitted because their defining timbre may depend on proprietary samples or IRs, or because matching them would require new DSP beyond this feature.
- PowerPitch2's dual-branch harmonies: excluded because the current preset format represents a serial rack, not two independently panned parallel pitch paths.
- Background voices: depend on recordings; excluded.
- Unresolved native or remotely supplied voices: excluded rather than assigned a guessed non-AI classification.

## Validation and listening limits

The core `effect_presets::tests::bundled_library_is_distinct_portable_and_stable_on_audio` test parses and validates every bundled chain, exercises silence/loud/transient content at 8, 44.1, 48, 96, and 384 kHz, and checks finite, bounded output. Presets have distinct IDs/names and use only registered built-ins. The final feature validation report covers render, speech-fixture, and UI checks separately.

The recovered selected configuration entries contain `previewUrl: https://XXXXXXX`, a literal placeholder rather than a usable recording. No source audio was downloaded, no microphone/device routing was changed, and no A/B listening comparison against running Voicemod is claimed. Listening equivalence therefore remains **unverified**. The shipped claim is similarity of intended DSP character supported by recovered controls and original PirateWave tuning, not sonic identity. A future A/B qualification can run the same dry speech through each named reference and its mapped PirateWave preset without changing these provenance claims.
