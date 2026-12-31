#!/bin/sh
# Downloads the models dictate needs on macOS and Linux and checks their SHA-256:
#   ggml-small.bin           Whisper small, 0.5 GB          (ggerganov/whisper.cpp)
#     or ggml-large-v3-turbo.bin  1.6 GB, more accurate, slower on a CPU
#   ggml-silero-v6.2.0.bin   Silero VAD, 0.9 MB              (ggml-org/whisper-vad)
#
#   ./download-models.sh                 into the folder dictate reads them from
#   ./download-models.sh DIR             anywhere else (then point dictate.ini at it)
#   ./download-models.sh "" turbo        large-v3-turbo instead of small
#                                        (then set model and model_sha256 in dictate.ini)
#   ./download-models.sh --tinyasr LANG [DIR]   TinyASR pack for one language, into DIR/tinyasr
# The default folder is ~/Library/Application Support/dictate/models on macOS and
# ${XDG_DATA_HOME:-~/.local/share}/dictate/models on Linux.
# Files that are already there with the right checksum are skipped.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
packs_file="$here/tinyasr-packs.txt"
base_url="https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models"

default_dir() {
    if [ "$(uname -s)" = "Darwin" ]; then
        echo "$HOME/Library/Application Support/dictate/models"
    else
        echo "${XDG_DATA_HOME:-$HOME/.local/share}/dictate/models"
    fi
}

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    else
        shasum -a 256 "$1" | cut -d' ' -f1
    fi
}

fetch() { # name url sha
    path="$dir/$1"
    if [ -f "$path" ] && [ "$(sha256 "$path")" = "$3" ]; then
        echo "ok        $1"
        return
    fi
    echo "download  $1"
    curl -L --fail --retry 3 -C - -o "$path.part" "$2"
    got=$(sha256 "$path.part")
    if [ "$got" != "$3" ]; then
        rm -f "$path.part"
        echo "checksum mismatch for $1: got $got" >&2
        exit 1
    fi
    mv -f "$path.part" "$path"
    echo "ok        $1"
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

if [ "${1:-}" = "--tinyasr" ]; then
    lang=${2:-}
    if [ -z "$lang" ]; then
        echo "usage: $0 --tinyasr LANG [DIR]" >&2
        exit 2
    fi
    dir=${3:-}
    if [ -z "$dir" ]; then
        dir=$(default_dir)
    fi
    tiny_dir="$dir/tinyasr"
    if [ ! -f "$packs_file" ]; then
        echo "missing $packs_file" >&2
        exit 1
    fi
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
    entry=$(awk -v n="$chosen" '$1 == n { print; exit }' "$packs_file")
    set -- $entry
    fetch_gz "$1" "$2" "$3"
    entry=$(awk '$1 == "silero_vad.onnx" { print; exit }' "$packs_file")
    if [ -z "$entry" ]; then
        echo "silero_vad.onnx is missing from tinyasr-packs.txt" >&2
        exit 1
    fi
    set -- $entry
    fetch_gz "$1" "$2" "$3"
    echo "TinyASR files are in $tiny_dir"
    exit 0
fi

dir=${1:-}
model=${2:-small}
if [ -z "$dir" ]; then
    dir=$(default_dir)
fi

case "$model" in
    small) whisper=ggml-small.bin; whisper_sha=1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b ;;
    turbo) whisper=ggml-large-v3-turbo.bin; whisper_sha=1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69 ;;
    *) echo "unknown model '$model' (small or turbo)" >&2; exit 2 ;;
esac

mkdir -p "$dir"
fetch "$whisper" "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$whisper" "$whisper_sha"
fetch ggml-silero-v6.2.0.bin https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin \
    2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987
echo "Models are in $dir"
if [ "$model" = turbo ]; then
    echo "To use it, set these two lines in dictate.ini and restart dictate:"
    echo "  model = $dir/$whisper"
    echo "  model_sha256 = $whisper_sha"
fi
