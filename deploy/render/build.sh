#!/bin/sh
# Builds a container image holding only a Linux `madcawl-shell` and the shared libraries `ldd` lists for
# it; no base image, no shell, no fonts. Run on the Linux host that will run the image, with the binary
# from `cargo build --release -p madcawl-shell`:
#
#   deploy/render/build.sh <madcawl-shell> [<tag>]
#   deploy/render/build.sh target/release/madcawl-shell madcawl-render
#
# The binary may be dynamically linked (the image then holds the libraries `ldd` lists, which must all be
# found on this host) or statically linked (`ldd` reports "not a dynamic executable" or "statically
# linked"; the image then holds the binary alone).
#
# Run it with the fonts mounted read-only, an output directory the user 65534 can write, the page on
# stdin, the caps on the container as well as on the process, and `--init` so that Ctrl-C ends it:
#
#   docker run --rm -i --init --network none --read-only --user 65534:65534 \
#     --memory 512m --memory-swap 512m --cpus 1 --pids-limit 8 \
#     -v /srv/fonts:/fonts:ro -v /srv/out:/out \
#     madcawl-render - -o /out/page --width 800 --scale 2 --fonts /fonts \
#     --family serif=Times --family sans-serif=Helvetica --family monospace=Menlo \
#     --max-mem 384 --max-cpu 20 < page.html
#
# Exit status: 0 wrote /out/page.png, .webp and .json; 1 failed; 2 a usage error; 3 `--max-mem` was
# reached; 4 `--max-cpu` was reached; 137 the process was killed outright, by the container's memory cap
# (`--memory`, the cgroup's memory.max) or by the CPU limit's hard backstop two seconds after `--max-cpu`.
# Only 0 leaves the three files, and `/out/page.json` is the sign that all three are whole: they are
# written under temporary names and renamed `.png`, `.webp`, then `.json`. 3 and 4 leave nothing. 137 can
# leave `page.*.<pid>.tmp` files, or a `page.png` or `page.webp` without `page.json` when the kill came
# between the renames; the caller then removes every file under the prefix. Keep `--max-mem` well below
# `--memory`, so that the process's own limit is the one reached and the cap is only the outer bound.

set -eu
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
  echo "usage: $0 <madcawl-shell> [<tag>]" >&2
  exit 2
fi
bin=$1
tag=${2:-madcawl-render}
here=$(cd "$(dirname "$0")" && pwd)
ctx=$(mktemp -d)
trap 'rm -rf "${ctx:?}"' EXIT
mkdir -p "$ctx/rootfs"
cp "$bin" "$ctx/rootfs/madcawl-shell"
# ldd also says "not a dynamic executable" of a Mach-O, a script or another architecture's ELF; only an ELF
# for this host's machine may be taken as static
elf() { od -An -tx1 -j "$2" -N "$3" "$1" | tr -d ' \n'; }
if [ "$(elf "$bin" 0 4)" != 7f454c46 ] || [ "$(elf "$bin" 18 2)" != "$(elf /bin/sh 18 2)" ]; then
  echo "build.sh: $bin is not an ELF executable for this host" >&2
  exit 1
fi
if ! libs=$(ldd "$bin" 2>&1); then
  case $libs in
    *"not a dynamic executable"*) libs= ;;
    *)
      echo "build.sh: ldd $bin: $libs" >&2
      exit 1
      ;;
  esac
fi
case $libs in
  *"statically linked"*) libs= ;;
esac
if printf '%s\n' "$libs" | grep 'not found'; then
  echo "build.sh: $bin needs libraries this host does not have" >&2
  exit 1
fi
# each line of ldd is `name => /path (addr)` or `/path (addr)` for the loader; vdso has no file
printf '%s\n' "$libs" | awk '{ for (i = 1; i <= NF; i++) if ($i ~ /^\//) print $i }' | while read -r lib; do
  cp -L --parents "$lib" "$ctx/rootfs/"
done
cp "$here/Dockerfile" "$ctx/Dockerfile"
docker build -q -t "$tag" "$ctx"
