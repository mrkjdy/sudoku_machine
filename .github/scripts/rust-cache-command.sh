#!/usr/bin/env bash

# rust-cache queries rustc -vV before listing installed toolchains. An empty
# list keeps the active compiler in the key without hashing other toolchains.
if [[ ${1:-} == rustup && ${2:-} == toolchain && ${3:-} == list ]]; then
  exit 0
fi

exec "$@"
