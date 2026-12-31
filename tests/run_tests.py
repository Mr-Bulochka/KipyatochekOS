"""Параллельный запуск unittest-тестов kOS: каждый тест-метод в своём процессе."""

from __future__ import annotations

import os
import subprocess
import sys
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TESTS_DIR = Path(__file__).resolve().parent
ROOT = TESTS_DIR.parent


def collect_test_ids() -> list[str]:
    loader = unittest.TestLoader()
    suite = loader.discover(start_dir=str(TESTS_DIR), pattern="test_*.py", top_level_dir=str(TESTS_DIR))
    ids: list[str] = []

    def walk(item) -> None:
        if isinstance(item, unittest.TestSuite):
            for child in item:
                walk(child)
        else:
            ids.append(item.id())

    walk(suite)
    return ids


def run_one(test_id: str, env: dict[str, str]) -> tuple[str, int, str]:
    res = subprocess.run(
        [sys.executable, "-m", "unittest", test_id],
        cwd=str(ROOT),
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    return test_id, res.returncode, (res.stdout or "") + (res.stderr or "")


def main() -> int:
    ids = collect_test_ids()
    if not ids:
        print("tests: не найдено ни одного теста", file=sys.stderr)
        return 2

    jobs = min(8, os.cpu_count() or 4)
    env = os.environ.copy()
    env["PYTHONPATH"] = str(TESTS_DIR)
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    env["PYTHONIOENCODING"] = "utf-8"

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = [pool.submit(run_one, test_id, env) for test_id in ids]
        results = [future.result() for future in futures]

    failed = 0
    for test_id, returncode, output in results:
        if returncode == 0:
            print(f"{test_id} ... ok")
        else:
            failed += 1
            print(f"{test_id} ... FAIL")
            print(output.rstrip())
    total = len(results)
    summary = "OK" if failed == 0 else f"FAILED ({failed} failed)"
    print(f"\nRan {total} tests in parallel (jobs={jobs}): {summary}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
