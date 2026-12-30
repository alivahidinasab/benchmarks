#!/usr/bin/env bash
# Builds the database image and the five variants, and with `./build.sh steps` also the two steps between default and tuned Rust.
set -euo pipefail
cd "$(dirname "$0")"
export MSYS_NO_PATHCONV=1
b() { local tag=$1; shift; docker build -q -t "claims-bench-$tag" "$@"; }

b pg db
b dotnet-default dotnet
b dotnet-tuned --build-arg DB_OPTIONS="No Reset On Close=true" --build-arg GC_SERVER=0 dotnet
b dotnet-aot-tuned -f dotnet/Dockerfile.aot dotnet
b rust-default rust
b rust-tuned --build-arg BIN=tuned --build-arg PROFILE=tuned --build-arg RUSTFLAGS="-C target-cpu=x86-64-v3" rust

if [ "${1:-}" = steps ]; then
  b rust-step-1 --build-arg BIN=tuned --build-arg CARGO_ARGS=--no-default-features rust   # tuned.rs, but system allocator and normal release build
  b rust-step-2 --build-arg BIN=tuned rust                                                # plus mimalloc; "tuned" adds the build settings
fi
