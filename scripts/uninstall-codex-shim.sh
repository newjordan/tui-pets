#!/usr/bin/env bash
set -euo pipefail

prefix="${DOTAMAX_PETS_PREFIX:-${HOME}/.local}"
bin_dir="${prefix}/bin"
state_dir="${XDG_STATE_HOME:-${HOME}/.local/state}/dotamax-pets"
pets_bin="${bin_dir}/dotamax-pets"
shim_path="${bin_dir}/codex"
remove_binary=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)
            prefix="${2:?missing value for --prefix}"
            bin_dir="${prefix}/bin"
            pets_bin="${bin_dir}/dotamax-pets"
            shim_path="${bin_dir}/codex"
            shift 2
            ;;
        --remove-binary)
            remove_binary=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
uninstall-codex-shim.sh

Options:
  --prefix PATH     Install prefix. Default: ~/.local
  --remove-binary   Also remove the installed dotamax-pets binary
EOF
            exit 0
            ;;
        *)
            echo "unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

is_dotamax_shim() {
    [[ -f "$1" ]] && grep -a -q 'DOTAMAX_PETS_SHIM=1' "$1" 2>/dev/null
}

if [[ -e "$shim_path" ]]; then
    if is_dotamax_shim "$shim_path"; then
        rm -f "$shim_path"
    else
        echo "refusing to remove non-dotamax codex at $shim_path" >&2
        exit 1
    fi
fi

if [[ -f "${state_dir}/shim-backup" ]]; then
    backup_path="$(cat "${state_dir}/shim-backup")"
    if [[ -e "$backup_path" && ! -e "$shim_path" ]]; then
        mv "$backup_path" "$shim_path"
        echo "restored previous codex executable: $shim_path"
    fi
fi

if [[ "$remove_binary" -eq 1 ]]; then
    rm -f "$pets_bin"
fi

echo "removed dotamax-pets codex shim"
