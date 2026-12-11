# Core's Rules Over This Tree

What core.nix's tree-reading checks say of this repository as it stood at
its 1582nd main, `041981a0917e4c2413d83608dacf32eea540022c`. The tree was
laid under a top folder `mycelium/` of core's main `5004646f494c` in a copy
pushed nowhere, and each rule built alone over it on 11 December 2026. This
branch is never merged: it is here so each keeper can read its own files'
lines with `git show`.

Each file is one rule's own lines that name a path under `mycelium/`, the
rule's name taken off the front. A path reads as it would in core, so
`mycelium/src/wire.rs` is this repository's `src/wire.rs`. A count below is
of lines that name a path and a line number; the rest of a file is the rule's
own words for each file it lists.

| Rule                                             | Findings | Files |
| ------------------------------------------------ | -------: | ----: |
| `every-assert-says-what-was-wrong`               |      500 |   104 |
| `every-test-function-lives-once`                 |      180 |   136 |
| `stands-alone`                                   |      137 |    25 |
| `every-fixed-wait-says-why`                      |      118 |    27 |
| `every-failed-read-says-why`                     |       79 |    46 |
| `every-timed-step-allows-for-load`               |       68 |    36 |
| `every-test-runs-or-fails`                       |       53 |    32 |
| `every-long-file-says-why`                       |       40 |    40 |
| `stands-alone-waits`                             |       28 |    12 |
| `every-script-meets-shellcheck-at-its-strictest` |       24 |     8 |
| `programs-live-in-their-own-files`               |        8 |     2 |
| `docs-name-what-exists`                          |        4 |     1 |
| `commands-agree`                                 |        4 |     1 |

`every-long-file-says-why` also says `src` holds more than 40 entries.
`commands-agree` says the command breaks four of the terminal kit's rules.
`docs-name-what-exists.txt` holds two lines of core's own as well, which
turn red only because a top folder of this name then exists.

Not here: `formatting` stopped at the first file it has no formatter for
(`.gitignore`, then `LICENSE`), so what it would change was not learnt.
Clippy and cargo's checks were not run, since the crate was in no workspace
of core's there. Thirteen more rules passed.
