# Backlog

Work that is agreed but deliberately not started. Each entry says what it is for, so whoever picks
it up does not have to guess at the request behind it.

## lili-ui-text: what a document engine needs from it

A real text engine tried to adopt lili-ui-text and could not, for two concrete reasons. Neither is
urgent: the app that needs them has a working path and will not swap until they exist.

- **A per-run language mask.** In PowerPoint-style text a run's language decides how neutrals and
  numbers resolve. The crate takes only a string, so a swap would lose that behaviour. An entry
  point taking a per-character or per-run right-to-left language flag is what makes the crate usable
  for real text editing rather than for widget labels.
- **Levels for a wrapped line.** Its layout works on shaped cells line by line: it runs L1 then L2
  per line and computes carets from the levels. The crate answers per logical line split on
  newlines and returns visual strings plus runs, so re-deriving cell order from the runs is exactly
  the re-segmenting the crate's README warns against.

When either lands, say in the README what it is for, not only that it exists.

## Lili3D: the engine layer

The kernel command layer is written on branch `studio-kernel-commands` and has never been compiled,
because the kernel needs solidcore and that cannot build outside a Windows toolchain here. It stays
off main until Hassan's machine has built the kernel branch once.
