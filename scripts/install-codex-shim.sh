#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"

prefix="${DOTAMAX_PETS_PREFIX:-${HOME}/.local}"
pet="${DOTAMAX_PETS_PET:-boba}"
anchor="${DOTAMAX_PETS_ANCHOR:-bottom-right}"
width="${DOTAMAX_PETS_WIDTH:-18}"
style="${DOTAMAX_PETS_STYLE:-balanced}"
real_codex_override="${DOTAMAX_PETS_REAL_CODEX:-}"
update_shell=1

usage() {
    cat <<'EOF'
install-codex-shim.sh

Build dotamax-pets and install a user-level codex shim.

Options:
  --prefix PATH       Install prefix. Default: ~/.local
  --real-codex PATH   Explicit real codex executable to wrap
  --pet PET           Pet id or pet folder. Default: boba
  --anchor ANCHOR     bottom-right, bottom-left, top-right, top-left, center
  --width N           Pet width in terminal cells. Default: 18
  --style STYLE       balanced, detail, silhouette. Default: balanced
  --no-shell-profile  Do not add ~/.local/bin to bash/zsh startup files
  -h, --help          Show this help

Environment:
  DOTAMAX_PETS_DISABLE=1 bypasses the pet shim at runtime.
  DOTAMAX_PETS_PET, DOTAMAX_PETS_ANCHOR, DOTAMAX_PETS_WIDTH, and
  DOTAMAX_PETS_STYLE override shim defaults at runtime.
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)
            prefix="${2:?missing value for --prefix}"
            shift 2
            ;;
        --real-codex)
            real_codex_override="${2:?missing value for --real-codex}"
            shift 2
            ;;
        --pet)
            pet="${2:?missing value for --pet}"
            shift 2
            ;;
        --anchor)
            anchor="${2:?missing value for --anchor}"
            shift 2
            ;;
        --width)
            width="${2:?missing value for --width}"
            shift 2
            ;;
        --style)
            style="${2:?missing value for --style}"
            shift 2
            ;;
        --no-shell-profile)
            update_shell=0
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

bin_dir="${prefix}/bin"
state_dir="${XDG_STATE_HOME:-${HOME}/.local/state}/dotamax-pets"
pets_bin="${bin_dir}/dotamax-pets"
shim_path="${bin_dir}/codex"

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo is required to build dotamax-pets" >&2
    exit 1
fi

resolve_executable() {
    local value="$1"
    local resolved

    if [[ "$value" == */* ]]; then
        [[ -x "$value" ]] || return 1
        readlink -f "$value" 2>/dev/null || printf '%s\n' "$value"
        return 0
    fi

    resolved="$(command -v "$value" 2>/dev/null)" || return 1
    [[ -x "$resolved" ]] || return 1
    readlink -f "$resolved" 2>/dev/null || printf '%s\n' "$resolved"
}

same_path() {
    local left="$1"
    local right="$2"
    local left_real
    local right_real

    [[ "$left" == "$right" ]] && return 0
    left_real="$(readlink -f "$left" 2>/dev/null || printf '%s\n' "$left")"
    right_real="$(readlink -f "$right" 2>/dev/null || printf '%s\n' "$right")"
    [[ "$left_real" == "$right_real" ]]
}

is_dotamax_shim() {
    [[ -f "$1" ]] && grep -a -q 'DOTAMAX_PETS_SHIM=1' "$1" 2>/dev/null
}

find_real_codex() {
    local saved
    local shim_real=""
    local old_ifs
    local dir
    local candidate
    local candidate_real

    if [[ -n "$real_codex_override" ]]; then
        resolve_executable "$real_codex_override"
        return
    fi

    if [[ -f "${state_dir}/real-codex" ]]; then
        saved="$(cat "${state_dir}/real-codex")"
        if [[ -x "$saved" ]]; then
            readlink -f "$saved" 2>/dev/null || printf '%s\n' "$saved"
            return
        fi
    fi

    if [[ -e "$shim_path" ]]; then
        shim_real="$(readlink -f "$shim_path" 2>/dev/null || true)"
    fi

    old_ifs="$IFS"
    IFS=:
    for dir in $PATH; do
        [[ -n "$dir" ]] || dir="."
        candidate="${dir}/codex"
        [[ -x "$candidate" ]] || continue
        is_dotamax_shim "$candidate" && continue

        candidate_real="$(readlink -f "$candidate" 2>/dev/null || printf '%s\n' "$candidate")"
        [[ -n "$shim_real" && "$candidate_real" == "$shim_real" ]] && continue
        [[ "$candidate_real" == "$pets_bin" ]] && continue

        printf '%s\n' "$candidate_real"
        IFS="$old_ifs"
        return 0
    done
    IFS="$old_ifs"
    return 1
}

quote() {
    printf '%q' "$1"
}

add_path_to_shell_profiles() {
    local rc
    local wrote=0

    case ":${PATH}:" in
        *":${bin_dir}:"*) return 0 ;;
    esac

    for rc in "${HOME}/.bashrc" "${HOME}/.zshrc"; do
        if [[ "$rc" == "${HOME}/.zshrc" && ! -e "$rc" ]]; then
            continue
        fi

        if [[ ! -e "$rc" ]]; then
            : > "$rc"
        fi

        if ! grep -q 'dotamax-pets codex shim' "$rc" 2>/dev/null; then
            {
                printf '\n# dotamax-pets codex shim\n'
                printf 'case ":$PATH:" in *":%s:"*) ;; *) export PATH="%s:$PATH" ;; esac\n' "$bin_dir" "$bin_dir"
            } >> "$rc"
            wrote=1
        fi
    done

    if [[ "$wrote" -eq 1 ]]; then
        echo "updated shell profile PATH for future terminals"
    fi
}

mkdir -p "$bin_dir" "$state_dir"

real_codex_path="$(find_real_codex)" || {
    echo "could not find the real codex executable" >&2
    echo "rerun with --real-codex /path/to/codex" >&2
    exit 1
}

if [[ -e "$shim_path" ]] && ! is_dotamax_shim "$shim_path"; then
    backup_path="${shim_path}.before-dotamax-pets.$(date +%Y%m%d%H%M%S)"
    mv "$shim_path" "$backup_path"
    printf '%s\n' "$backup_path" > "${state_dir}/shim-backup"

    if same_path "$real_codex_path" "$shim_path"; then
        real_codex_path="$backup_path"
    fi
fi

cargo build --manifest-path "${repo_root}/Cargo.toml" --release
install -m 0755 "${repo_root}/target/release/dotamax-pets" "$pets_bin"
printf '%s\n' "$real_codex_path" > "${state_dir}/real-codex"

pets_bin_q="$(quote "$pets_bin")"
real_codex_q="$(quote "$real_codex_path")"
pet_q="$(quote "$pet")"
anchor_q="$(quote "$anchor")"
width_q="$(quote "$width")"
style_q="$(quote "$style")"

cat > "$shim_path" <<EOF
#!/usr/bin/env bash
# DOTAMAX_PETS_SHIM=1
set -euo pipefail

real_codex=${real_codex_q}
pets_bin=${pets_bin_q}
pet=\${DOTAMAX_PETS_PET:-${pet_q}}
anchor=\${DOTAMAX_PETS_ANCHOR:-${anchor_q}}
width=\${DOTAMAX_PETS_WIDTH:-${width_q}}
style=\${DOTAMAX_PETS_STYLE:-${style_q}}

if [[ "\${DOTAMAX_PETS_DISABLE:-0}" == "1" || "\${TERM:-}" == "dumb" || ! -x "\$pets_bin" ]]; then
    exec "\$real_codex" "\$@"
fi

exec "\$pets_bin" --session --anchor "\$anchor" --width "\$width" --style "\$style" "\$pet" -- "\$real_codex" "\$@"
EOF

chmod 0755 "$shim_path"

if [[ "$update_shell" -eq 1 ]]; then
    add_path_to_shell_profiles
fi

cat <<EOF
installed dotamax-pets codex shim
  pet runtime: $pets_bin
  codex shim:  $shim_path
  real codex:  $real_codex_path

If this terminal still resolves the old codex command, run:
  hash -r
EOF
