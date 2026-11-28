# The Link's Tests, by Area

The link's tests past those in `../mod.rs`, one file to an area, each a
module of its `tests` that shares its helpers:

- `in_order.rs`: what a worker's end says of its sessions and their
  messages crosses in the order it was said, so the machine that made
  the worker judges each message against the presence its sender had:
  a session's last words go before its end, and its first after its
  presence.
- `listed.rs`: once the other end's Have says where its list begins, a
  link skips only what that list or the other end's second list names,
  never a message cut for being older, and offers an end that sends no
  second list all within reach after a keep.
- `paced.rs`: what a link owes in bulk, a catch-up's messages, keeps to
  the pace its node's links share, and what a session waits on, such as
  a lend's answer, goes between, never behind it; a link owing a few
  messages finishes before one owing many; a handover goes only once
  every message owed has.
