#!/bin/sh
# The sandbox build env for cargo check (ffmpeg dev + libclang + alsa + cmake).
export LIBCLANG_PATH=/home/z/.venv/lib/python3.12/site-packages/clang/native
export FFMPEG_DIR=/home/z/funcut/ffmpeg-dev
export PKG_CONFIG_PATH=/home/z/funcut/ffmpeg-dev/lib/pkgconfig:/tmp/alsa-dev/lib/pkgconfig
export LD_LIBRARY_PATH=/home/z/funcut/ffmpeg-dev/lib
export BINDGEN_EXTRA_CLANG_ARGS="-I/usr/lib/gcc/x86_64-linux-gnu/14/include"
export PATH="$HOME/.cargo/bin:$HOME/.venv/bin:$PATH"
