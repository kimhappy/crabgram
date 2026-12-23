# Issues

## 2026-12-23: the device check passed a bundle that breaks the ontologies

- Broke: `check` accepted a `dgcs:bypass` without its `dgcs:control`. The host ignores such a bypass.
- Why: `sord_validate` exits with zero whatever it finds. It only prints the number of errors.
- Why: `Bypass` let a project leave the switch out.
- Fixed: `check` reads the count and fails unless it is zero.
- Fixed: `Bypass::new` takes the path of the switch, so a bypass always has one.

## 2026-12-23: `Canvas::decode` misread a PNG of another kind

- Broke: an RGB or 16-bit PNG decoded without an error. Its pixels were wrong, and reading some of them panicked.
- Why: `decode` took the bytes as 8-bit RGBA without looking at the color type.
- Fixed: `decode` returns an error unless the PNG is 8-bit RGBA.

## 2026-12-23: the test measures hid NaN

- Broke: `Transition::clicks` was false for a plugin whose output turns NaN.
- Why: `f32::max` drops NaN, so `peak`, `largest_step` and `largest_bend` skipped such samples.
- Fixed: the measures return NaN when a sample is NaN, and `clicks` is true then.

## 2026-12-23: the derives refused values passed through a macro

- Broke: `min = $min` with an integer literal did not compile on an `f32` field.
- Why: `macro_rules!` wraps an `expr` in an invisible group, which the derive did not look into.
- Fixed: the derive and `info!` unwrap the group.

## 2026-12-23: a deploy that broke off could install half a bundle

- Broke: an archive cut off between two files unpacked without an error. The device then swapped it in without its binary. This was reproduced with GNU tar, not on a device.
- Why: the script only tests for `manifest.ttl`, and the archive did not hold it last.
- Fixed: the manifest is the last file of the archive.

## 2026-12-23: some answers to the template gave a broken project

- Broke: a plugin named `Ramp` or `Rstest` did not build. Some crate names and descriptions failed the format check or clippy of the new project.
- Why: the two names clash with imports of the template. The description went into doc comments, and the crate name into a sorted import.
- Fixed: the template refuses the two names, blank descriptions and double underscores. It no longer puts the description or the crate name in those places.

## 2026-12-23: the standalone app blended the whole screen on every frame

- Broke: a frame at double scale took 7 ms, even when nothing moved.
- Why: the parts that stay put were cut at empty rows. The edge meters joined the top bar, so one piece covered the screen.
- Fixed: they are cut into bands of 16 pixels. Opaque pieces are copied. A frame in which nothing moves takes under 2 ms.

## 2026-12-23: the standalone app could play after its window closed

- Broke: a start still queued when the window closed ran the plugin on the devices before the app ended.
- Why: the audio thread stops when it cannot reply, but the reply channel stayed open until the thread ended.
- Fixed: `Audio` closes the replies before it waits for the thread.

## 2026-12-23: a lost audio device could keep a core busy

- Broke: cpal's ALSA loop reports the same error over and over without waiting.
- Why: the error callback returned at once.
- Fixed: the callback rests for 1 ms after each error past the first. This was found by reading cpal, not on a device.

## 2026-12-23: a second `Biquad::move_to` before a block made the filter jump

- Broke: two moves before one block started the block at the first target, which was never heard. That is a click.
- Why: each call took the coefficients of the call before as the start.
- Fixed: the start stays the filter heard last until a block has run. No plugin moved a filter twice in one block.

## 2026-12-23: a deploy after an interrupted swap could lose the installed plugin

- Broke: a deploy stopped between its two moves leaves only the bundle set aside as `.old`. The next deploy deleted that one first. If its archive was then cut short, the device had no plugin left. This was reproduced with a local shell, not on a device.
- Why: the script took every `.old` bundle for a leftover.
- Fixed: a bundle set aside goes back when none is installed. A test runs the script in a shell for each of these states.

## 2026-12-23: a failed deploy printed its whole script

- Broke: a device that was off kept `deploy` waiting for minutes. The error was then the complete `ssh` command line.
- Why: ssh had no connection timeout, and the error of any tool shows its command line.
- Fixed: ssh gives up after 10 seconds. The error names the host and what to try.

## 2026-12-23: the licensing lint took half an hour in CI

- Broke: the `clippy (licensing)` job took 28 minutes. The lint itself took 24 seconds.
- Why: the device shell builds a cross gcc from source for the license library. The Nix cache of the workflow answered `rate limit exceeded`, so every run could build it again.
- Fixed: the job uses the `licensing-lint` shell, which does not need the library. This was checked locally, not in CI.

## 2026-12-23: the ABI check let foreign libraries through in some languages

- Broke: with French, Swedish or Chinese messages, the ABI check accepted a device binary that needs any library.
- Why: `readelf` translates `Shared library:`, which the check looks for. It then found no library to refuse.
- Fixed: `readelf` runs with `LC_ALL=C`.

## 2026-12-23: turning a styled knob in the standalone app could miss frames

- Broke: at double scale, a frame with a turning knob took 22 ms in segfault. A frame has 16 ms.
- Why: the background image was blended over the whole page although nothing shows through it.
- Fixed: an opaque image is copied. The same frame takes 11 ms.
