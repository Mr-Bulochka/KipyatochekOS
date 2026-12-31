#!/bin/sh
# Лёгкий запуск автотестов kOS: только sh/bash, Python 3 и git.
# QEMU, Docker и сборка образа не используются.

set -u

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd) || exit 1
cd "$ROOT" || exit 1

PY=""
for candidate in python python3; do
    if command -v "$candidate" >/dev/null 2>&1 &&
       "$candidate" -c 'import sys; raise SystemExit(0 if sys.version_info[0] == 3 else 1)' >/dev/null 2>&1; then
        PY=$candidate
        break
    fi
done

if [ -z "$PY" ]; then
    echo "tests: нужен Python 3 (python3 или python)" >&2
    exit 2
fi

if ! command -v git >/dev/null 2>&1; then
    echo "tests: нужен git" >&2
    exit 2
fi

PYTHONDONTWRITEBYTECODE=1
PYTHONIOENCODING=utf-8
PYTHONPATH=tests
export PYTHONDONTWRITEBYTECODE PYTHONIOENCODING PYTHONPATH

echo "kOS tests: Python $("$PY" -c 'import sys; print(sys.version.split()[0])'), root: $ROOT"
exec "$PY" tests/run_tests.py
