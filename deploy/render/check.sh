#!/bin/sh
# Checks an image from build.sh on a Linux host with docker: every page renders the same inside the
# capped container as the same binary does outside it (sha256 of the .png, the .webp and the .json
# without its timings), and each limit ends the run with its exit code and no output file.
#
#   deploy/render/check.sh <madcawl-shell> <image> <font dir> <page list> <out dir>
#
# The page list holds one HTML file path a line. The out dir must not exist yet.

set -u
bin=$1 image=$2 fonts=$3 list=$4 out=$5
mem=1g cpus=2 pids=8 max_mem=768 max_cpu=60
families="--family serif=Times --family sans-serif=Helvetica --family monospace=Menlo"

mkdir "$out" "$out/host" "$out/box" "$out/limits"
chmod 0777 "$out/box" "$out/limits"

# docker run with the caps; $1 is the memory cap, the rest goes to `render`
boxed() {
  cap=$1
  shift
  docker run --rm -i --network none --read-only --user 65534:65534 \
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
echo "caps --memory $mem --memory-swap $mem --cpus $cpus --pids-limit $pids --network none --read-only --user 65534:65534"
echo "render --max-mem $max_mem --max-cpu $max_cpu"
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

# a page that takes far more than a second of CPU time and a few hundred MiB to lay out at width 320
long="$out/long.html"
awk 'BEGIN { printf "<body>"; for (i = 0; i < 360000; i++) print "<p>some words <b>to lay</b> out <a href=#x>in lines</a> of text</p>" }' > "$long"

limit() {
  label=$1 want=$2 cap=$3
  shift 3
  dir="$out/limits/$label"
  mkdir "$dir"
  chmod 0777 "$dir"
  boxed "$cap" - -o "/out/limits/$label/page" --width 320 --fonts /fonts $families "$@" < "$long"
  got=$?
  echo "== $label: exit $got (documented $want)"
  ls -la "$dir"
}
limit max-mem 3 "$mem" --max-mem 16
limit max-cpu 4 "$mem" --max-cpu 1
limit memory.max 137 96m
