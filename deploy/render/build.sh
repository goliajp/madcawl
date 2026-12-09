#!/bin/sh
# Builds a container image holding only a Linux `madcawl-shell` and the shared libraries `ldd` lists for
# it; no base image, no shell, no fonts. Run on the Linux host that will run the image, with the binary
# from `cargo build --release -p madcawl-shell`:
#
#   deploy/render/build.sh target/release/madcawl-shell madcawl-render
#
# Run it with the fonts mounted read-only, an output directory the user 65534 can write, the page on
# stdin, and the caps on the container as well as on the process:
#
#   docker run --rm -i --network none --read-only --user 65534:65534 \
#     --memory 512m --memory-swap 512m --cpus 1 --pids-limit 8 \
#     -v /srv/fonts:/fonts:ro -v /srv/out:/out \
#     madcawl-render - -o /out/page --width 800 --scale 2 --fonts /fonts \
#     --family serif=Times --family sans-serif=Helvetica --family monospace=Menlo \
#     --max-mem 384 --max-cpu 20 < page.html
#
# Exit status: 0 wrote /out/page.png, .webp and .json; 1 failed; 2 a usage error; 3 `--max-mem` was
# reached; 4 `--max-cpu` was reached; 137 the process was killed outright, by the container's memory cap
# (`--memory`, the cgroup's memory.max) or by the CPU limit's hard backstop two seconds after `--max-cpu`.
# Only 0 leaves the three files. 3 and 4 leave nothing; 137 can leave `page.*.<pid>.tmp` files if the
# kill came while they were being written, which the caller removes. Keep `--max-mem` well below
# `--memory`, so that the process's own limit is the one reached and the cap is only the outer bound.

set -eu
bin=$1
tag=${2:-madcawl-render}
here=$(cd "$(dirname "$0")" && pwd)
ctx=$(mktemp -d)
trap 'rm -rf "${ctx:?}"' EXIT
mkdir -p "$ctx/rootfs"
cp "$bin" "$ctx/rootfs/madcawl-shell"
# each line of ldd is `name => /path (addr)` or `/path (addr)` for the loader; vdso has no file
ldd "$bin" | awk '{ for (i = 1; i <= NF; i++) if ($i ~ /^\//) print $i }' | while read -r lib; do
  cp -L --parents "$lib" "$ctx/rootfs/"
done
cp "$here/Dockerfile" "$ctx/Dockerfile"
docker build -q -t "$tag" "$ctx"
