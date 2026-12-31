#!/bin/sh
# Downloads the TinyASR models from Hugging Face and checks their SHA-256:
#   en-ru-uk.tzf, silero_vad.onnx, tinylid.bin   the default set
#   another language pack with --tinyasr LANG
#
#   ./download-models.sh                       into ./models/tinyasr next to this script
#   ./download-models.sh DIR                   into DIR/tinyasr
#   ./download-models.sh --tinyasr pl [DIR]    also the Polish pack
# Files that are already there with the right checksum are skipped.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
packs_file="$here/tinyasr-packs.txt"
base_url="https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models"

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    else
        shasum -a 256 "$1" | cut -d' ' -f1
    fi
}

fetch_gz() { # name gz-sha unpacked-sha
    path="$tiny_dir/$1"
    if [ -f "$path" ] && [ "$(sha256 "$path")" = "$3" ]; then
        echo "ok        $1"
        return
    fi
    gzpart="$path.gz.part"
    outpart="$path.part"
    rm -f "$gzpart" "$outpart"
    echo "download  $1"
    curl -L --fail --retry 3 -C - -o "$gzpart" "$base_url/$1.gz"
    got=$(sha256 "$gzpart")
    if [ "$got" != "$2" ]; then
        rm -f "$gzpart"
        echo "checksum mismatch for $1.gz: got $got" >&2
        exit 1
    fi
    if ! gunzip -c "$gzpart" > "$outpart"; then
        rm -f "$gzpart" "$outpart"
        echo "cannot unpack $1.gz" >&2
        exit 1
    fi
    got=$(sha256 "$outpart")
    if [ "$got" != "$3" ]; then
        rm -f "$gzpart" "$outpart"
        echo "checksum mismatch for $1: got $got" >&2
        exit 1
    fi
    mv -f "$outpart" "$path"
    rm -f "$gzpart"
    echo "ok        $1"
}

lang=
dir=
if [ "${1:-}" = "--tinyasr" ]; then
    lang=${2:-}
    if [ -z "$lang" ]; then
        echo "usage: $0 [DIR] | --tinyasr LANG [DIR]" >&2
        exit 2
    fi
    dir=${3:-}
elif [ $# -gt 1 ]; then
    echo "usage: $0 [DIR] | --tinyasr LANG [DIR]" >&2
    exit 2
else
    dir=${1:-}
fi
if [ -z "$dir" ]; then
    dir="$here/models"
fi
tiny_dir="$dir/tinyasr"
if [ ! -f "$packs_file" ]; then
    echo "missing $packs_file" >&2
    exit 1
fi

names="en-ru-uk.tzf
silero_vad.onnx
tinylid.bin"
if [ -n "$lang" ]; then
    base=$(printf '%s' "$lang" | tr '[:upper:]' '[:lower:]')
    base=${base%%[-_]*}
    case "$base" in
        nb|nn) base=no ;;
    esac
    cands=$(awk -v base="$base" '
        /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
        $1 ~ /\.tzf$/ {
            name=$1; sub(/\.tzf$/, "", name); n=split(name, a, "-");
            for (i=1;i<=n;i++) if (a[i] == base) { print $1; break }
        }' "$packs_file")
    if [ -z "$cands" ]; then
        codes=$(awk '
            /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
            $1 ~ /\.tzf$/ {
                name=$1; sub(/\.tzf$/, "", name); n=split(name, a, "-");
                for (i=1;i<=n;i++) if (!(a[i] in seen)) { seen[a[i]]=1; printf "%s%s", (count++ ? " " : ""), a[i] }
            }
            END { print "" }' "$packs_file")
        echo "unknown TinyASR language '$lang'. Supported: $codes" >&2
        exit 2
    fi
    if [ "$base" = en ]; then
        has_pref=$(printf '%s\n' "$cands" | grep -cx 'en-ru-uk.tzf' || true)
        if [ "$has_pref" = 1 ]; then
            rest=$(printf '%s\n' "$cands" | grep -vx 'en-ru-uk.tzf' || true)
            if [ -n "$rest" ]; then
                cands=$(printf '%s\n' 'en-ru-uk.tzf')
                cands="$cands
$rest"
            else
                cands='en-ru-uk.tzf'
            fi
        fi
    fi
    mkdir -p "$tiny_dir"
    chosen=
    for name in $cands; do
        entry=$(awk -v n="$name" '$1 == n { print; exit }' "$packs_file")
        set -- $entry
        if [ -n "${3:-}" ] && [ -f "$tiny_dir/$name" ] && [ "$(sha256 "$tiny_dir/$name")" = "$3" ]; then
            chosen=$name
            break
        fi
    done
    if [ -z "$chosen" ]; then
        chosen=$(printf '%s\n' "$cands" | head -n 1)
    fi
    if ! printf '%s\n' "$names" | grep -qx "$chosen"; then
        names="$names
$chosen"
    fi
fi

mkdir -p "$tiny_dir"
printf '%s\n' "$names" | while read -r name; do
    [ -n "$name" ] || continue
    entry=$(awk -v n="$name" '$1 == n { print; exit }' "$packs_file")
    if [ -z "$entry" ]; then
        echo "$name is missing from tinyasr-packs.txt" >&2
        exit 1
    fi
    set -- $entry
    fetch_gz "$1" "$2" "$3"
done
echo "TinyASR files are in $tiny_dir"
