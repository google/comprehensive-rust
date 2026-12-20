#!/usr/bin/env bash
set -Eeuo pipefail

# Usage: build.sh <book-lang> <dest-dir>
#
# Build the course as of the date specified specified in the
# POT-Creation-Date header of po/$book_lang.po. The output can be
# found in $dest_dir.
#
# The src/ and third_party/ directories are left in a dirty state so
# you can run `mdbook test` and other commands afterwards.
#
# See also TRANSLATIONS.md.

book_lang=${1:?"Usage: $0 <book-lang> <dest-dir>"}
dest_dir=${2:?"Usage: $0 <book-lang> <dest-dir>"}

if [[ ! "$book_lang" =~ ^[A-Za-z0-9][A-Za-z0-9_-]*$ ]]; then
    echo "Invalid book language: $book_lang" >&2
    exit 1
fi

if [[ -z "$dest_dir" || "$dest_dir" == -* ]]; then
    echo "Invalid destination directory: $dest_dir" >&2
    exit 1
fi

if [ "$book_lang" = "en" ]; then
    echo "::group::Building English course"
else
    po_file="po/$book_lang.po"
    if [ ! -f "$po_file" ] || [ -L "$po_file" ]; then
        echo "Invalid translation file: $po_file" >&2
        exit 1
    fi
    pot_creation_date=$({ grep --max-count 1 -- '^"POT-Creation-Date:' "$po_file" || true; } | tr -d '\r' | sed -E 's/".*: (.*)\\n"/\1/')
    pot_creation_date=${pot_creation_date:-now}
    if [[ "$pot_creation_date" != "now" && ! "$pot_creation_date" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}([ T][0-9]{2}:[0-9]{2}(:[0-9]{2})?([+-][0-9]{2}:?[0-9]{2}|Z)?)?$ ]]; then
        echo "Invalid POT-Creation-Date in $po_file: $pot_creation_date" >&2
        exit 1
    fi
    echo "::group::Building $book_lang translation as of $pot_creation_date"

    base_commit=$(git rev-list -n 1 --before="$pot_creation_date" @)
    if [ -z "$base_commit" ]; then
        echo "Failed to find commit before POT-Creation-Date: $pot_creation_date" >&2
        exit 1
    fi

    # Back-date the sources to POT-Creation-Date. The content lives in two
    # directories:
    rm -r src/ third_party/
    # Restore src/, third_party/ and book.toml from the past commit
    git restore --source="$base_commit" -- src/ third_party/ book.toml

    # Sanitize book.toml for mdbook 0.5 compatibility
    sed -i '/multilingual/d' book.toml
    sed -i '/curly-quotes/d' book.toml

    # Set language and adjust site URL.
    # TODO: Clearing the redirects is no longer necessary since we restore book.toml.
    export MDBOOK_BOOK__LANGUAGE=$book_lang
    export MDBOOK_OUTPUT__HTML__SITE_URL=/comprehensive-rust/$book_lang/
    export MDBOOK_OUTPUT__HTML__REDIRECT='{}'

    # Include language-specific Pandoc configuration
    if [ -f ".github/pandoc/$book_lang.yaml" ]; then
        export MDBOOK_OUTPUT__PANDOC__PROFILE__PDF__DEFAULTS=".github/pandoc/$book_lang.yaml"
    fi
fi

# Enable mdbook-pandoc to build PDF version of the course
export MDBOOK_OUTPUT__PANDOC__DISABLED=false

case "$book_lang" in
    ar|bn|fa)
        # Work around a TeX Live 2025 / LuaLaTeX crash in selnolig.lua when
        # Babel HarfBuzz shaping is active for Arabic/Persian/Bengali scripts.
        selnolig_stub_dir=$(mktemp -d)
        trap 'rm -rf "$selnolig_stub_dir"' EXIT
        cat << 'EOF' > "$selnolig_stub_dir/selnolig.sty"
\ProvidesPackage{selnolig}
\endinput
EOF
        export TEXINPUTS="$selnolig_stub_dir:${TEXINPUTS:-}"
        ;;
esac

mdbook build -d "$dest_dir"

mv -- "$dest_dir/pandoc/pdf/comprehensive-rust.pdf" "$dest_dir/html/"
(cd "$dest_dir/exerciser" && zip --recurse-paths ../html/comprehensive-rust-exercises.zip comprehensive-rust-exercises/)

echo "::endgroup::"
