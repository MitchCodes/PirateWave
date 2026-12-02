# Six Voicemod voice references

Research date: 2026-12-02. This report separates identified reference voices from independently designed DSP approximations. **Exact native processing graphs, parameter mappings, and defaults for these six voices were not recovered.** The proposed settings below are engineering starting points, not decoded Voicemod settings or a claim of equivalent sound.

## Identity and classification evidence

The official public voice pages embed serialized `VoiceItem` records. The records below match each exact requested name and ID; they are not similarly named Voicelab module presets. Their `publicInfo` tags are more specific evidence than the generic page title that calls many voices “AI.” Nevertheless, tags are publisher metadata, not a runtime dependency trace.

| Requested voice / official source | ID | Observed metadata and implications |
| --- | --- | --- |
| [Megaphone](https://tuna.voicemod.net/voice/cee37739-818e-4f65-bd28-c42d14346b79) | `cee37739-818e-4f65-bd28-c42d14346b79` | Tags `vc42`, `hot`; category `devices`. Amplified projection described. DSP-only classification not established; `vc42` alone is not sufficient to infer an algorithm. |
| [Battlefield Radio](https://tuna.voicemod.net/voice/f3c846df-e681-4481-a934-e6d2bb2d66ce) | `f3c846df-e681-4481-a934-e6d2bb2d66ce` | Tags **`AI`, `vc42`**; category `devices`. Description specifies static and clipping. Do not advertise this reference as verified non-AI. A DSP radio approximation can reproduce device coloration without reproducing an AI voice identity. |
| [Trash Mic](https://tuna.voicemod.net/voice/613ffed8-746a-4a84-8be1-ca7b0b393b5f) | `613ffed8-746a-4a84-8be1-ca7b0b393b5f` | Tag **`dsp`**; category `devices`. Description explicitly identifies crackle and hiss. Also corroborated by the official voice directory and installed application logs. |
| [Voice Enhancer](https://tuna.voicemod.net/voice/cce9c495-a29b-44de-ad9a-b9147bd37636) | `cce9c495-a29b-44de-ad9a-b9147bd37636` | Tag `noisesupression` (publisher spelling); category `devices`. Description identifies clarity and balance. No explicit DSP-only classification. The same ID occurs in installed frontend constants. |
| [Tactical Mic](https://tuna.voicemod.net/voice/912bb8d7-c931-4846-ac5e-e75c1f3fd477) | `912bb8d7-c931-4846-ac5e-e75c1f3fd477` | No classification tags; category `Voice Enhancer`. Description explicitly offers immersive reverb, bitcrushed texture, or clean mode. A single fixed radio filter does not represent this whole feature. |
| [Deep](https://tuna.voicemod.net/voice/909b8c30-925f-447e-9bfd-fc6902367845) | `909b8c30-925f-447e-9bfd-fc6902367845` | Tag **`dsp`**; category `deep`. Lower, weightier voice described; pitch/formant amounts are not published in recovered metadata. |

## Installed-artifact and runtime findings

The supplied launcher and actual installed application hashes were rechecked and match the earlier investigation:

| Artifact | SHA-256 |
| --- | --- |
| `C:/Program Files/Voicemod V3/Voicemod.exe` | `047ccfe04b2a9b63b95958a59b72c93c87670eb246ff3d34e64ab59842ab1c71` |
| `%LOCALAPPDATA%/VoicemodV3/app/last/Voicemod.exe`, version 3.17.68 | `4fe9eb647341a851236a3d6b733976cba38987410088a1f59f6bbbe255e52a89` |

Source-offset/hash anchors and REA evidence for the previously extracted module configurations are documented in [the initial research report](EFFECT_PRESET_RESEARCH.md). Those matching-artifact results can be reused. They prove the available DSP building blocks, **not** the six top-level voice graphs. In particular, `Mics_Preset_TrashMic` is a module preset and was not proven to be the implementation of the top-level Trash Mic ID.

The module preset does provide useful evidence about device degradation: damage mix 100, distortion control 50, sample volume 50, noise/glitch selectors 1, noise gate enabled; convolution enabled with selector 0; EQ controls bass 75/mids 50/treble 70; full wet mix. These are source control-domain values, not dB/Hz. Their physical mappings are unknown. The asset matrix lists microphone IR files for selectors 1–7, but does not resolve selector 0 in that mapping. No asset identity should be invented for that value.

The separate DeviceMaker module includes convolution, distortion, EQ, echo, background/noise samples, and beeps. Its WWII Megaphone module preset uses IR selector 4 (`devices_IR_Megaphone_01.dat`) and echo; its Backpack Radio module preset uses IR selector 3 (`devices_IR_Radio_04.dat`), distortion, EQ, background/noise samples and beeps. These are **related module examples**, not substitutes for the exact Megaphone or Battlefield Radio voices. No IR, sample, proprietary source, model, or executable is copied into the product.

Native strings establish that voice-parameter queries and public parameter filtering exist (`VoiceParametersQuery::execute`, `VoiceService::loadVoiceParameters`, `GetVoiceParameters`). They do not reveal the six chains. A REA/Ghidra native analysis was attempted with process-local Ghidra/JDK configuration. It did not return usable results and was cancelled; no native decompilation conclusion is claimed. Opaque cache payloads were not decrypted or bypassed.

Normal application launch initialized audio streams and loaded Clean Mic. The visible library showed exact Megaphone, Trash Mic, Voice Enhancer, Tactical Mic, and Deep names; it also showed Battlefield Radio 2, which was not substituted for the requested Battlefield Radio. Clean Mic remained selected. No voice, parameter, monitoring, or device control was changed during inspection. Computer Use was stopped by the user's Escape key before selecting reference voices. The owned application process and its children were subsequently closed; the owned native analysis session also ended. There was no observed per-voice runtime graph or slider inspection.

## Independent DSP design recommendations

Everything in this section is **inferred design**, to be tuned against references and speech tests. Physical-unit ranges below are authored for PirateWave; they are not translations of Voicemod's 0–100 controls. Set output trims by loudness-matched comparison, preserve headroom, and retain dry speech intelligibility.

| Voice target | Suggested chain and starting ranges |
| --- | --- |
| Megaphone | High-pass 300–500 Hz; low-pass 3–4.5 kHz; broad presence peak 1–2 kHz, +3–7 dB, Q 0.7–1.5; driven soft clipping 6–15 dB with output compensation; compressor 3:1–5:1; optional short reflection 40–90 ms at 5–12% wet. Use resonant filtering to approximate horn coloration. Exact reference IR, delay, or AI participation remains unknown. |
| Battlefield Radio | High-pass 350–600 Hz; low-pass 2.5–3.5 kHz; compression 4:1–8:1; clipping drive 8–18 dB; synthetic band-limited static approximately −45 to −32 dBFS while speech is active; sparse short crackle/dropouts, kept low enough for intelligibility. An optional 8–12 kHz sample-hold stage can add communications texture, but its presence in the source is unverified. This recreates a radio effect, not any AI identity the official voice may use. |
| Trash Mic | High-pass 100–250 Hz; low-pass 4–7 kHz; irregular resonant peaks; clipping drive 12–24 dB; synthetic hiss −42 to −28 dBFS gated by a speech envelope; sparse 1–8 ms impulses/dropouts. Optional 7–11-bit quantization and 8–16 kHz sample hold provide another degradation control. Crackle/hiss are directly described; quantization and dropout details are inference. |
| Voice Enhancer | High-pass 65–100 Hz; gentle downward expansion around −50 to −38 dBFS; compressor 2:1–3:1, threshold −24 to −16 dBFS, attack 5–15 ms/release 80–180 ms; presence +1–3 dB around 2–4 kHz; optional de-essing. A gate/expander reduces pauses but is not equivalent to noise suppression under speech; label that limitation honestly unless a real denoiser is implemented. |
| Tactical Mic | Shared high-pass 100–200 Hz, low-pass 5–8 kHz, compressor 3:1–4:1, mild presence boost. Expose clean / gritty / room variants: clean bypasses coloration; gritty adds 9–12-bit quantization and 12–20 kHz sample hold at 10–30% wet; room adds 0.15–0.35 s short reverb at 5–15% wet. Mode behaviors are supported by the publisher description; numeric choices are independent. |
| Deep | Pitch shift −3 to −6 semitones, initially −4; optional independently controlled formant shift −1 to −3 semitones (ratio about 0.94–0.84); high-pass 55–80 Hz; gentle low shelf +1–3 dB and compression 2:1–3:1. A pitch shifter without formant control is a narrower approximation and can sound artificial; do not imply that formant behavior was recovered from this voice. |

Reusable processors that materially improve these approximations: cascaded high/low-pass plus resonant EQ for device coloration; independently seeded procedural hiss/crackle/dropout generation with an envelope gate; separate bit-depth quantization and sample-rate reduction; formant-aware pitch processing; and optional short reverb. These avoid distributing proprietary samples or IRs. A generated FIR/horn-resonance model may replace device convolution, but cannot be presented as the source IR. Noise texture and coloration should not be silently omitted just because the original module examples use assets.

## Reference previews and validation limits

Official published MP3 previews were retrieved for analysis and retained only in ignored `dist/six-voice-research/`, alongside page HTML and `public-voices.json`. The content-storage URL suffixes are also the verified downloaded SHA-256 values:

| Voice | Preview content hash |
| --- | --- |
| Megaphone | `d856c784bbf5951b3199790e3a1f09dfbfbd16c95de70b2f626599731fcfc980` |
| Battlefield Radio | `df21612149eb61fc47b58e3f4c12257cb07e84efa57388dd9fdb9e29fb8995aa` |
| Trash Mic | `5bfde9d6cb61243838b6da0c78431daa4cc3a57b37db4ab14c7bc0a9720ae6a5` |
| Voice Enhancer | `e303a92e08cc8fca7b85521c87e90f55e830cd1f2ef2e8467b0c3254c2c4862b` |
| Tactical Mic | `02f9c401f98e8a6bd42c079ad7af54c5aec7a4c1cc131152a3f66c6d3e945809` |
| Deep | `78cdd012fd334449aa5cc1d772d4a15ffd1eaf5ce233d8c59fed6c3d5befc4a9` |

This investigation did **not** complete a listening comparison, a dry/processed matched-input experiment, or perceptual equivalence testing. Public previews establish reference availability; they do not establish transfer functions, native defaults, or a dry-source baseline. Follow-up validation should render the same permitted speech fixture through each PirateWave chain, check silence/noise behavior and peak headroom, and compare reference character at matched loudness. Test consonant clarity, latency, stereo consistency, deterministic resets, and sample-rate independence. Exact reconstruction remains an unmet research claim; ship these as independently designed approximations with that limitation clear.
