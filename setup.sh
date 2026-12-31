#!/bin/sh
set -eu
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null 2>&1; then
    echo 'Install Rust from https://rustup.rs and run this script again.' >&2
    exit 1
fi
case "$#" in
    0) exec cargo run --locked -p accord-protocol --example channel ;;
    1) [ "$1" = --advisors ] || exit 2 ;;
    *) exit 2 ;;
esac
[ "$(uname -s)" = Linux ] || { echo 'Advisor setup requires Linux.' >&2; exit 1; }
umask 077
unset PYTHONOPTIMIZE
root=${ACCORD_INSTALL_DIR:-"$HOME/.local/share/accord"}
python3 -B -c 'import sys; sys.path.insert(0,"harness"); from linux_host import private_dir; from pathlib import Path; private_dir(Path(sys.argv[1]))' "$root"
python3 -m venv "$root/venv"
py="$root/venv/bin/python"
"$py" -m pip install --disable-pip-version-check -q -r harness/requirements.txt
cargo build --locked --release --example accord-dispatch --target-dir "$root/build"
broker="$root/build/release/examples/accord-dispatch"
cargo run --locked -p accord-protocol --example channel --target-dir "$root/build"
"$py" -B harness/smoke.py "$broker"
"$py" -B harness/linux_check.py "$broker"
"$py" -B harness/setup_linux.py "$root" "$broker"
