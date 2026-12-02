# System tests

Scripts too slow for every push: a whole model, built, blocked and meshed,
seconds each. `./system.sh` at the root runs every `*.lua` here, and every
tutorial script under `docs/tutorials/`.

A script passes when it gets to the end, so it checks what it claims with
`assert`. It runs in a scratch copy of this directory: put the data it reads
(a `.gcad`, a `.msh`) beside it, and write wherever you like.

Fast checks of one call of the API belong in
`crates/gecko-lua/tests/scripts/`, which `cargo test` runs on every push.
