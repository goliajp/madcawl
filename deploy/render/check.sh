#!/bin/sh
# Checks an image from build.sh on a Linux host with docker: the image holds the same binary as the host
# (sha256), every page renders the same inside the capped container as that binary does outside it (sha256
# of the .png, the .webp and the .json without its timings), and each limit ends the run with its
# documented exit code and no file at all in its output directory.
#
#   deploy/render/check.sh <madcawl-shell> <image> <font dir> <page list> <out dir>
#
# The font dir must provide the families mapped below: Times (serif), Helvetica (sans-serif) and Menlo
# (monospace). The page list holds one HTML file path a line. The out dir must not exist yet. The font
# dir and the out dir may be given relative to the current directory: the script resolves both to
# absolute paths before mounting them, since `docker run -v` would take a relative one for the name of a
# volume. The image is not built or removed here; the one container the script creates to read the
# binary from the image is labelled `madcawl-render-check` and removed on every exit. The last line is
# PASS (exit 0) or FAIL (exit 1); exit 2 is a setup that could not start, a usage error included.

set -u
if [ $# != 5 ]; then
  echo "usage: $0 <madcawl-shell> <image> <font dir> <page list> <out dir>" >&2
  exit 2
fi
bin=$1 image=$2 fonts=$3 list=$4 out=$5
mem=1g cpus=2 pids=8 max_mem=768 max_cpu=60
families="--family serif=Times --family sans-serif=Helvetica --family monospace=Menlo"
failed=0

fail() {
  echo "FAIL: $*"
  failed=1
}

# the container that `docker create` makes below, removed on every exit once it exists
cid=
trap 'if [ -n "$cid" ]; then docker rm -f "$cid" > /dev/null; fi' EXIT
trap 'exit 2' HUP INT TERM

fonts=$(CDPATH='' cd -- "$fonts" && pwd) || exit 2
mkdir "$out" || exit 2
out=$(CDPATH='' cd -- "$out" && pwd) || exit 2
mkdir "$out/host" "$out/box" "$out/limits" || exit 2
chmod 0777 "$out/box" "$out/limits" || exit 2

# docker run with the caps; $1 is the memory cap, the rest goes to `render`
boxed() {
  cap=$1
  shift
  docker run --rm -i --init --network none --read-only --user 65534:65534 \
    --memory "$cap" --memory-swap "$cap" --cpus "$cpus" --pids-limit "$pids" \
    -v "$fonts:/fonts:ro" -v "$out:/out" "$image" "$@"
}

digest() {
  for ext in png webp; do
    if [ -f "$1.$ext" ]; then sha256sum < "$1.$ext" | cut -c1-64; else echo -; fi
  done
  if [ -f "$1.json" ]; then grep -v -e '^"time_ms"' -e '^"cpu_ms"' "$1.json" | sha256sum | cut -c1-64; else echo -; fi
}

echo "docker $(docker version --format '{{.Server.Version}}')"
echo "image $image $(docker image inspect --format '{{.Size}}' "$image") bytes"
echo "caps --memory $mem --memory-swap $mem --cpus $cpus --pids-limit $pids --network none --read-only --user 65534:65534 --init"
echo "render --max-mem $max_mem --max-cpu $max_cpu"

cid=$(docker create --label madcawl-render-check "$image") || exit 2
docker cp -q "$cid:/madcawl-shell" "$out/image-bin" || exit 2
docker rm "$cid" > /dev/null || exit 2
cid=
hb=$(sha256sum < "$bin" | cut -c1-64)
ib=$(sha256sum < "$out/image-bin" | cut -c1-64)
echo "binary host $hb image $ib"
if [ "$hb" != "$ib" ]; then
  fail "the image does not hold $bin"
  echo FAIL
  exit 1
fi

printf 'page\tscale\texit host\texit box\tpng\twebp\tjson\tsame\n' > "$out/table.tsv"
same=0 all=0
while read -r page; do
  [ -n "$page" ] || continue
  name=$(basename "$page" .html)
  for s in 1 2; do
    args="--width 800 --scale $s --max-mem $max_mem --max-cpu $max_cpu"
    # shellcheck disable=SC2086
    "$bin" render - -o "$out/host/$name-s$s" $args --fonts "$fonts" $families < "$page"
    eh=$?
    # shellcheck disable=SC2086
    boxed "$mem" - -o "/out/box/$name-s$s" $args --fonts /fonts $families < "$page"
    eb=$?
    h=$(digest "$out/host/$name-s$s" | tr '\n' ' ')
    b=$(digest "$out/box/$name-s$s" | tr '\n' ' ')
    all=$((all + 1))
    ok=no
    if [ "$eh" = 0 ] && [ "$eb" = 0 ] && [ "$h" = "$b" ]; then ok=yes; same=$((same + 1)); fi
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$name" "$s" "$eh" "$eb" "$(echo "$h" | tr ' ' '\t' | sed 's/\t$//')" "$ok" >> "$out/table.tsv"
  done
done < "$list"
cat "$out/table.tsv"
echo "same inside and outside: $same of $all"
if [ "$all" = 0 ] || [ "$same" != "$all" ]; then
  fail "$same of $all renders are the same inside and outside"
fi

# a page that takes far more than a second of CPU time and more than a GiB to lay out at width 320
long="$out/long.html"
awk 'BEGIN { printf "<body>"; for (i = 0; i < 360000; i++) print "<p>some words <b>to lay</b> out <a href=#x>in lines</a> of text</p>" }' > "$long"

limit() {
  label=$1 want=$2 cap=$3
  shift 3
  dir="$out/limits/$label"
  mkdir "$dir" || exit 2
  chmod 0777 "$dir" || exit 2
  # shellcheck disable=SC2086
  boxed "$cap" - -o "/out/limits/$label/page" --width 320 --fonts /fonts $families "$@" < "$long"
  got=$?
  echo "== $label: exit $got (documented $want)"
  ls -la "$dir"
  [ "$got" = "$want" ] || fail "$label exited $got, not $want"
  left=$(ls -A "$dir")
  [ -z "$left" ] || fail "$label left files:" "$left"
}
limit max-mem 3 "$mem" --max-mem 16
# the page can pass 1 GiB within its first CPU second on a fast host, so the CPU case gets a cap far above
# what it can reach before the limit; at 1 GiB the cgroup's OOM kill (137) came first on some runs
limit max-cpu 4 4g --max-cpu 1
limit memory.max 137 96m

if [ "$failed" = 0 ]; then echo PASS; else echo FAIL; fi
exit "$failed"
