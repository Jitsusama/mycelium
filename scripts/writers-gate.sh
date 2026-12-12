#!/usr/bin/env bash
# Mycelium's own main takes no more heads. The crate lives in core.nix
# under mycelium/ since core.nix's merge
# 60c35d9d73de8ec101e927fd7a32739918302902,
# and a head for it is cut from core.nix's main and lands as
# mycelium/AGENTS.md there says. The writers' gate is run from
# core.nix's copy of the crate. This file stands so that whoever
# still runs main's copy of it is told so, and ends 1.
echo "writers-gate: mycelium lands in core.nix now, under mycelium/, since" \
  "core.nix's merge 60c35d9d73de8ec101e927fd7a32739918302902," \
  "and nothing lands on this repository's main any more: cut the head from" \
  "core.nix's main and land it as mycelium/AGENTS.md there says." >&2
exit 1
