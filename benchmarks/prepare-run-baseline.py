#!/usr/bin/env python3
"""Rebuild the locally frozen pre-optimization reader and record its inputs.

With a new destination, export the local trusted base (never fetch a PR).
Existing snapshots must still match their recorded sources and proof receipt.
The current checkout's isolated toolchain is shared, not copied or installed.
"""
import argparse
import datetime
import hashlib
import io
import json
import os
import pathlib
import subprocess
import tarfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
BASE = '9a6464383f96f48789d5c3d7e28ab5a95ae9a2b2'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sources(root):
    files = [root / name for name in ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'toolchain-lock.json']]
    for directory in ['src', 'compat', 'trusted-float', 'trusted-simd', 'scripts']:
        files += [p for p in (root / directory).rglob('*') if p.is_file() and '__pycache__' not in p.parts]
    return {str(p.relative_to(root)): sha(p) for p in sorted(files)}


def check_proof(root, proof):
    assert proof['success'] and proof['is-verifying-entire-crate'] and proof['errors'] == 0
    for name, digest in proof['core_sources_sha256'].items():
        assert sha(root / name) == digest, name
    for boundary in ['trusted_float', 'trusted_simd']:
        for name, digest in proof[boundary]['source_sha256'].items():
            assert sha(root / name) == digest, name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--baseline-root', type=pathlib.Path, default=ROOT / 'target/performance-baseline')
    args = parser.parse_args()
    baseline = args.baseline_root.resolve()
    assert baseline != ROOT and (not baseline.is_relative_to(ROOT) or baseline.is_relative_to(ROOT / 'target'))
    if not baseline.exists():
        archive = subprocess.check_output(['git', 'archive', BASE], cwd=ROOT)
        baseline.mkdir(parents=True)
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(baseline, filter='data')
        proof = ROOT / 'docs/evidence/metadata-contracts/verification-summary.json'
        (baseline / 'verification-summary.json').write_bytes(proof.read_bytes())
        (baseline / 'proof-provenance.json').write_text(json.dumps({
            'baseline_full_proof': 'Historical x86-64 full-crate receipt, reused by exact source hashes.',
            'local_git_base': BASE,
            'historical_sha256': sha(proof),
        }, indent=2) + '\n')
    previous = baseline / 'build-receipt.json'
    if previous.exists():
        receipt = json.loads(previous.read_text())
        for name, digest in receipt['sources_sha256'].items():
            assert sha(baseline / name) == digest, name
    check_proof(baseline, json.loads((baseline / 'verification-summary.json').read_text()))
    link = baseline / '.tools'
    if link.is_symlink():
        link.unlink()
    assert not link.exists(), 'Baseline .tools must be a symlink to the pinned local tools.'
    link.symlink_to(os.path.relpath(ROOT / '.tools', baseline), target_is_directory=True)
    before = sources(baseline)
    log = baseline / 'rebuild.log'
    env = dict(os.environ, CARGO_BUILD_JOBS='1')
    with log.open('w') as output:
        subprocess.run(['bash', 'scripts/build-compat.sh'], cwd=baseline, env=env,
                       stdout=output, stderr=subprocess.STDOUT, check=True)
    assert before == sources(baseline), 'Baseline sources changed during build.'
    receipt = dict(utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),
                   host=os.uname().machine, build_command='CARGO_BUILD_JOBS=1 bash scripts/build-compat.sh',
                   exit_code=0, library_sha256=sha(baseline / 'target/compat/libtiff.so.6'),
                   build_log_sha256=sha(log), sources_sha256=before,
                   proof_sha256=sha(baseline / 'verification-summary.json'),
                   proof_provenance=json.loads((baseline / 'proof-provenance.json').read_text()))
    if previous.exists() and not (baseline / 'initial-build-receipt.json').exists():
        (baseline / 'initial-build-receipt.json').write_bytes(previous.read_bytes())
    previous.write_text(json.dumps(receipt, indent=2) + '\n')
    print('Rebuilt and source-checked local baseline:', baseline)


if __name__ == '__main__':
    main()
