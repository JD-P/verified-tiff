#!/usr/bin/env bash
set -euo pipefail
# Restore the ordinary default artifact after the sanitizer suite as well.
taskset -c 0,1 bash scripts/build-compat.sh > target/webp-parity/restore-default.log 2>&1
python3 target/webp-parity/quiet-command.py python3 -u benchmarks/webp-parity.py --reader target/webp-entropy/reader-after --reference target/reader-benchmark/reference --before-lib target/webp-parity/fresh-before-lib --after-lib target/webp-parity/lib --cpu 2 --rounds 9 --ms 200 --output target/webp-parity/final-18.json > target/webp-parity/final-18.log 2>&1
python3 target/webp-parity/quiet-command.py python3 -u benchmarks/full-image-gap.py --all --before target/webp-parity/reader-before --after target/webp-parity/reader-after --reference target/reader-benchmark/reference --before-defaults target/webp-parity/defaults-before --after-defaults target/webp-parity/defaults-after --reference-defaults target/run-optimization/libtiff-defaults --cpu 2 --rounds 7 --ms 100 --output target/webp-parity/release.json.gz > target/webp-parity/full-benchmark.log 2>&1
python3 benchmarks/webp-parity-report.py target/webp-parity/release.json.gz --output target/webp-parity/performance.json --csv target/webp-parity/workloads.csv > target/webp-parity/report.log
