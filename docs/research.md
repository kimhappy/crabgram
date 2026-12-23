# Research

## Test run, 2026-11-09

Command:

```sh
nix develop -c cargo test --workspace --no-fail-fast
```

Result: every suite passes.

The shell sets `MIRIFLAGS = "-Zmiri-deterministic-floats"`, so the harness also runs under Miri. The tests that run cargo or rustc are skipped there, and so are the slow ones.

## Clicks when a control changes (2026-12-23)

- A program loaded each plugin through its LV2 entry points and played a 110 Hz sine at half scale.
- It changed one control at a time: from end to end at once, swept over a quarter of a second, there and back within 5 ms, and bypass off and on.
- It measured the peak of the output after a fourth-order high-pass at 2 kHz, in dBFS.
- The steady output of all seven plugins stayed bit for bit the same, under 40 random settings each.

| Change | Before | After |
| - | - | - |
| Balloon `transpose` -12 to 1 | -3 | -104 |
| Balloon bypass off | -17 | -95 |
| Decab `high_cut` end to end | -28 | -87 |
| Decab `high_shelf` end to end | -28 | -87 |
| Decab `model` | -56 | -105 |
| Panorama `pan` end to end | -48 | -99 |
| Hush `threshold` 0 to -96 dB | -53 | -87 |
| Holdem bypass under a loop | -51 | -88 |
| Segfault bypass under Ring | -54 | -71, as steady playing |

Amps was played at 0.02 of full scale and at its lowest gains, where its distortion hides least: turning bypass off went from -48 to -123, and `high_shelf` from -43 to -114.

## Block form of `Biquad` (2026-12-23)

- The outputs of a block come from its inputs through a triangular matrix whose rows are one shifted impulse response.
- Before, all 16 rows of 16 weights were stored and multiplied, zeros included.
- Now one impulse response is stored, and four outputs are worked out at a time from the inputs up to them.
- The output is bit for bit the same for finite input, except that a zero from subnormal input can change its sign.
- `llvm-mca -mcpu=cortex-a76` on the settled path of `Biquad::process_frame` gave these figures. They are a model, not a run on the device.

| Per filter and block | Before | After |
| - | -: | -: |
| Instructions | 254 | 208 |
| Vector multiply-adds | 72 | 48 |
| Cycles | 167 | 148 |
| Bytes of weights by input | 1024 | 76 |

- `Equalizer` works out the sine and cosine of its fixed bands once. On x86-64-v3, a block with moving sliders went from about 590 to 525 ns.
