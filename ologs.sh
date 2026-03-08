#!/usr/bin/env bash
set -euo pipefail

# ---------------------------------------------------------------------------
# ologs interactive helper
# Builds the binary if needed, then walks you through each command.
# ---------------------------------------------------------------------------

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="$SCRIPT_DIR/target/debug/ologs"

# Build if binary is missing or source is newer.
if [[ ! -f "$BIN" ]] || find "$SCRIPT_DIR/src" -newer "$BIN" -name "*.rs" | grep -q .; then
    echo "Building ologs…"
    cargo build --manifest-path "$SCRIPT_DIR/Cargo.toml" 2>&1
    echo ""
fi

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

prompt() { read -r -p "$1: " "$2"; }

pick_file() {
    local var="$1" default="$2"
    local candidates
    candidates=$(find "$SCRIPT_DIR" -maxdepth 1 -name "*.olog" -o -name "*.json" -o -name "*.toml" 2>/dev/null | sort)
    if [[ -n "$candidates" ]]; then
        echo ""
        echo "Available olog files:"
        select f in $candidates "enter path manually"; do
            if [[ "$REPLY" == "$(echo "$candidates" | wc -l | tr -d ' ')+1" ]] || \
               [[ "$f" == "enter path manually" ]]; then
                prompt "  File path" "$var"
                return
            fi
            [[ -n "$f" ]] && { printf -v "$var" '%s' "$f"; return; }
        done
    else
        prompt "  File path" "$var"
    fi
}

pick_output() {
    local var="$1"
    prompt "  Output file (leave blank for stdout)" "$var"
}

pick_url() {
    local var="$1"
    read -r -p "  OpenSearch URL [http://localhost:9200]: " "$var"
    [[ -z "${!var}" ]] && printf -v "$var" '%s' "http://localhost:9200"
}

run_cmd() { echo ""; echo "▶ $BIN $*"; echo ""; "$BIN" "$@"; }

# ---------------------------------------------------------------------------
# Command handlers
# ---------------------------------------------------------------------------

do_check() {
    pick_file FILE "validations.olog"
    run_cmd check "$FILE"
}

do_dot() {
    pick_file FILE "validations.olog"
    pick_output OUT
    [[ -n "$OUT" ]] && run_cmd dot "$FILE" --output "$OUT" || run_cmd dot "$FILE"
}

do_sql() {
    pick_file FILE "validations.olog"
    pick_output OUT
    [[ -n "$OUT" ]] && run_cmd sql "$FILE" --output "$OUT" || run_cmd sql "$FILE"
}

do_convert() {
    pick_file FILE "validations.olog"
    echo "  Format:"
    select FMT in json toml; do [[ -n "$FMT" ]] && break; done
    pick_output OUT
    [[ -n "$OUT" ]] && run_cmd convert "$FILE" --format "$FMT" --output "$OUT" \
                    || run_cmd convert "$FILE" --format "$FMT"
}

do_new() {
    prompt "  Name/title for the olog (leave blank for default)" NAME
    pick_output OUT
    if [[ -n "$NAME" && -n "$OUT" ]]; then
        run_cmd new --name "$NAME" --output "$OUT"
    elif [[ -n "$NAME" ]]; then
        run_cmd new --name "$NAME"
    elif [[ -n "$OUT" ]]; then
        run_cmd new --output "$OUT"
    else
        run_cmd new
    fi
}

do_coq() {
    pick_file FILE "validations.olog"
    pick_output OUT
    [[ -n "$OUT" ]] && run_cmd coq "$FILE" --output "$OUT" || run_cmd coq "$FILE"
}

do_query() {
    pick_file FILE "validations.olog"
    pick_url URL
    prompt "  Type label to query (leave blank to pick interactively)" TYPE
    prompt "  Soundness module to import (e.g. soundness_v2_3; leave blank to skip)" SOUND
    pick_output OUT
    ARGS=(query "$FILE" --url "$URL")
    [[ -n "$TYPE"  ]] && ARGS+=(--type "$TYPE")
    [[ -n "$SOUND" ]] && ARGS+=(--soundness "$SOUND")
    [[ -n "$OUT"   ]] && ARGS+=(--output "$OUT")
    run_cmd "${ARGS[@]}"
}

do_soundness() {
    pick_file FILE "validations.olog"
    pick_url URL
    prompt "  Type to scan (leave blank for auto)" TYPE
    prompt "  Call aspect label (leave blank for auto-detect)" CALL
    prompt "  Requirement aspect label (leave blank for auto-detect)" REQ
    pick_output OUT
    ARGS=(soundness "$FILE" --url "$URL")
    [[ -n "$TYPE" ]] && ARGS+=(--type "$TYPE")
    [[ -n "$CALL" ]] && ARGS+=(--call-aspect "$CALL")
    [[ -n "$REQ"  ]] && ARGS+=(--req-aspect "$REQ")
    [[ -n "$OUT"  ]] && ARGS+=(--output "$OUT")
    run_cmd "${ARGS[@]}"
}

do_search() {
    echo ""
    echo "  Search action:"
    select ACTION in "mapping  – print index mappings" \
                     "push     – create indices and upload schema" \
                     "pull     – retrieve schema from cluster" \
                     "drop     – delete all indices for an olog"; do
        [[ -n "$ACTION" ]] && break
    done
    case "$REPLY" in
        1)  pick_file FILE "validations.olog"
            pick_output OUT
            [[ -n "$OUT" ]] && run_cmd search mapping "$FILE" --output "$OUT" \
                             || run_cmd search mapping "$FILE"
            ;;
        2)  pick_file FILE "validations.olog"
            pick_url URL
            prompt "  Name to store olog under (leave blank to use filename)" NAME
            ARGS=(search push "$FILE" --url "$URL")
            [[ -n "$NAME" ]] && ARGS+=(--name "$NAME")
            run_cmd "${ARGS[@]}"
            ;;
        3)  pick_url URL
            prompt "  Olog name to retrieve" NAME
            pick_output OUT
            ARGS=(search pull "$NAME" --url "$URL")
            [[ -n "$OUT" ]] && ARGS+=(--output "$OUT")
            run_cmd "${ARGS[@]}"
            ;;
        4)  pick_file FILE "validations.olog"
            pick_url URL
            run_cmd search drop "$FILE" --url "$URL"
            ;;
    esac
}

# ---------------------------------------------------------------------------
# Main menu
# ---------------------------------------------------------------------------

echo ""
echo "╔══════════════════════════════╗"
echo "║        ologs helper          ║"
echo "╚══════════════════════════════╝"
echo ""

while true; do
    echo ""
    echo "Command:"
    select CMD in \
        "check      – validate an olog file" \
        "coq        – generate Coq structural .v file" \
        "query      – interactive OpenSearch query → Coq data file" \
        "soundness  – generate soundness certificate template" \
        "search     – OpenSearch index management" \
        "dot        – render as Graphviz DOT" \
        "sql        – generate SQL schema" \
        "convert    – convert between json / toml" \
        "new        – print example .olog file" \
        "quit"; do
        [[ -n "$CMD" ]] && break
    done

    case "$REPLY" in
        1)  do_check      ;;
        2)  do_coq        ;;
        3)  do_query      ;;
        4)  do_soundness  ;;
        5)  do_search     ;;
        6)  do_dot        ;;
        7)  do_sql        ;;
        8)  do_convert    ;;
        9)  do_new        ;;
        10) echo "Bye."; exit 0 ;;
    esac

    echo ""
    read -r -p "Back to menu? [Y/n]: " AGAIN
    [[ "$AGAIN" =~ ^[Nn] ]] && { echo "Bye."; exit 0; }
done
