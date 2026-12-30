# Research

## Block form of `Biquad`

A settled filter computes a block from its inputs and its state. The weights are one impulse response, shifted by a sample per row. `Biquad` stores it once and computes four outputs at a time. A full matrix of weights gives the same output bit for bit, apart from the sign of some zeros.

`llvm-mca -mcpu=cortex-a76` on `Biquad::process_block`. This is a model, not a run on the device.

| Per filter and block | Full matrix | One impulse response |
| - | -: | -: |
| Instructions | 254 | 208 |
| Vector multiply-adds | 72 | 48 |
| Cycles | 167 | 148 |
| Bytes of weights by input | 1024 | 76 |

## Modelling a block on the device

1. Run the device build under qemu and record every instruction of one block.
2. Give the trace to `llvm-mca`, once for Cortex-A55 and once for Cortex-A76.

The model leaves out cache misses and wrong branch guesses. It ranks variants; it does not give device times.

- A `Ramp` that stores the share of one frame needs no division.
- A shortcut for a settled ramp in `Ramp::value` made a block slower on the A55 model, so there is none.
- Clamping is inlined into the read of a control, so that its constant range folds into the code.

## resvg versions

550 rendered scenes against 0.48. Versions 0.49 and 0.50 change up to 9 color values of a scene by 1 of 255. Version 0.51 changes about two scenes in three by up to 5 of 255 and adds five crates.
