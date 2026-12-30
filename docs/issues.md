# Issues

Traps worth knowing. Ordinary fixed bugs are not listed.

## Host and device

- **A preset change is not an activation.** State cleared only on activation survives it. Clear on `Context::is_reset`.
- **`sord_validate` exits with zero on errors.** `check` reads its count.
- **`readelf` translates its output.** With another language the ABI check found nothing to refuse. It runs with `LC_ALL=C`.
- **A cut-off `tar` archive can unpack without an error.** The manifest is the last member, and its presence proves the archive whole.

## Signals

- **`f32::max` drops NaN.** A measure built on it calls a broken output silent. The measures of `testing` return NaN.

## Macros and tests

- **`macro_rules!` wraps an `expr` in an invisible group.** The derives and `info!` unwrap it.
- **`#[track_caller]` has no effect through a closure.** A failure then points into crabgram instead of at the test.
- **The `testing` feature is off in `cargo doc`.** Pass `--features crabgram/testing` in a project.

## Standalone app

- **winit sends no `Resized` on Wayland** for a size the app asked for. The app reads the size itself.
- **winit reports a finger as a touch**, never as the mouse.
- **cpal's ALSA loop repeats an error without waiting.** The error callback rests for 1 ms.
- **A device that cannot be read has no channels.** Settings are fitted only to a device that was read.
