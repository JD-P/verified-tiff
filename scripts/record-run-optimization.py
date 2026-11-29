#!/usr/bin/env python3
"""Collect successful current-source proof, regression and timing receipts."""
import datetime
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
from importlib.util import spec_from_file_location, module_from_spec

ROOT = pathlib.Path(__file__).resolve().parents[1]
TARGET = ROOT / 'target'
OUT = ROOT / 'docs/evidence/run-optimization'


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_text())


def python_tests(log):
    text = log.read_text()
    assert not re.search(r'^FAILED|^ERROR:|^Traceback', text, re.M), log
    counts = re.findall(r'Ran (\d+) tests? in [^\n]+\n\nOK\b', text)
    assert counts, log
    return sum(map(int, counts))


def main():
    runtime = read(TARGET / 'run-current-validation.json')
    assert runtime['complete'] and not runtime['inputs_changed'] and len(runtime['results']) == 5
    for name,digest in runtime['inputs_sha256'].items():
        assert sha(ROOT / name) == digest, name
    assert runtime['driver_sha256'] == sha(TARGET / 'run-current-validation.py')
    for result in runtime['results']:
        assert result['exit_code'] == 0 and sha(ROOT / result['log']) == result['log_sha256']
    steps = read(ROOT / runtime['step_receipt'])
    assert sha(ROOT / runtime['step_receipt']) == runtime['step_receipt_sha256']
    assert steps['complete'] and not steps['inputs_changed']
    assert steps['inputs_sha256'] == runtime['inputs_sha256'] and steps['driver_sha256'] == runtime['driver_sha256']
    assert len(steps['results']) == len(steps['plan'])
    for result, planned in zip(steps['results'], steps['plan']):
        assert all(result[k] == v for k,v in planned.items()) and result['exit_code'] == 0
        assert sha(ROOT / result['log']) == result['log_sha256']
    proof = read(TARGET / 'verification-summary.json')
    assert proof['success'] and proof['is-verifying-entire-crate'] and proof['errors'] == 0
    for name, digest in proof['core_sources_sha256'].items():
        assert sha(ROOT / name) == digest, name
    for boundary in ['trusted_float', 'trusted_simd']:
        for name, digest in proof[boundary]['source_sha256'].items():
            assert sha(ROOT / name) == digest, name
    gate_log = (TARGET / 'run-proof-gate.log').read_text()
    gates = re.findall(r'^[^\n]*(?:check|gate): (?:correctly )?rejected [^\n]+$', gate_log, re.M)
    assert len(gates) == 173, len(gates)
    parallel = read(TARGET / 'parallel-verification/receipt.json')
    assert parallel['complete'] and len(parallel['results']) == 27
    spec = spec_from_file_location('verification_runner', ROOT / 'scripts/verify-parallel.py')
    runner = module_from_spec(spec); spec.loader.exec_module(runner)
    assert parallel['inputs_sha256'] == runner.inputs()
    for result in parallel['results']:
        assert result['exit_code'] == 0 and sha(ROOT / result['log']) == result['log_sha256']
    assert parallel['results'][0]['positive_receipt_sha256'] == sha(TARGET / 'verification-summary.json')
    run_gates = read(TARGET / 'run-optimization-gates.json')
    assert run_gates['complete'] and len(run_gates['results']) == 45
    for name, digest in run_gates['core_sources_sha256'].items():
        assert sha(ROOT / name) == digest, name
    for result in run_gates['results']:
        assert sha(TARGET / ('reject-run-' + result['name'] + '.log')) == result['log_sha256']
    native_gates = read(TARGET / 'native-gates.json')
    spec = spec_from_file_location('native_gate_runner', ROOT / 'scripts/reject-native-check.py')
    native_runner = module_from_spec(spec); spec.loader.exec_module(native_runner)
    assert set(native_gates['results']) == {*native_runner.changes, 'acceptance'}
    for name, result in native_gates['results'].items():
        log = TARGET / ('reject-native-' + name + '.log')
        assert result['rejected'] and result['inputs'] == native_runner.case_inputs(name)
        assert sha(log) == result['log_sha256'] and native_runner.diagnostic_ok(log.read_text(), result['inputs']['reason'])
    for log in TARGET.glob('reject-*.log'):
        assert not re.search(r'resource limit(?:\s+\(rlimit\))?\s+exceeded', log.read_text(), re.I), log
    tests = TARGET / 'run-tests-optimized.log'
    rust = re.findall(r'test result: ok\. (\d+) passed;', tests.read_text())
    assert rust and 'test result: FAILED' not in tests.read_text()
    extra = TARGET / 'run-workspace-tests.log'
    extra_rust = re.findall(r'test result: ok\. (\d+) passed;', extra.read_text())
    assert extra_rust and 'test result: FAILED' not in extra.read_text()
    # The completed main run uses --workspace; the earlier extra-package run
    # is retained separately and is not double-counted.
    core_methods = python_tests(tests)
    compat_methods = python_tests(TARGET / 'run-compat.log')
    sanitizer_methods = python_tests(TARGET / 'run-sanitizers.log')
    assert core_methods == 98, core_methods
    assert compat_methods == sanitizer_methods == 70, (compat_methods, sanitizer_methods)
    for name in ['run-compat.log','run-sanitizers.log']:
        log = (TARGET / name).read_text()
        assert log.rstrip().endswith('C shim hardening assertions passed'), name
        assert not re.search(r'ERROR: AddressSanitizer|runtime error:|LeakSanitizer.*(?:error|fatal)', log), name
    fuzz = (TARGET / 'run-fuzz.log').read_text()
    assert '20000' in fuzz and 'panicked' not in fuzz
    upstream = (TARGET / 'run-upstream-resumed.log').read_text()
    assert '# TOTAL: 108' in upstream and '# FAIL:  0' in upstream
    corpus = read(TARGET / 'original-corpus.json')
    assert corpus['accepted'] == corpus['total'] == len(corpus['cases']) == 31
    assert all(case['accepted'] and (case['pixels_match'] or
               (case['metadata']['compression'] in [6,7] and case['max_channel_error'] <= 3))
               for case in corpus['cases'])
    results = read(TARGET / 'run-optimization/results.json')
    assert results['metadata']['proof_sha256'] == sha(TARGET / 'verification-summary.json')
    for name, digest in (results['metadata']['source_sha256'] | results['metadata']['benchmark_sha256']).items():
        assert sha(ROOT / name) == digest, name
    for record in results['records']:
        assert record['correctness']['before'] == record['correctness']['after']
    timings = read(TARGET / 'run-optimization/summary.json')
    assert timings['total_workloads'] == len(results['records']) == 116
    assert timings['main_decode_workloads'] == 95 and timings['all_decode_workloads'] == 106
    colors = read(TARGET / 'run-color-check/summary.json')
    assert colors['before_after_exact'] and colors['reference_exact'] and colors['cases'] == 4096
    previous = ROOT / 'docs/evidence/metadata-contracts/summary.json'
    coverage = read(previous)
    c_sources = {name:digest for name,digest in coverage['source_sha256'].items()
                 if name.startswith('compat/') and name.endswith(('.c','.h','.inc'))}
    current_c = {str(p.relative_to(ROOT)) for p in (ROOT / 'compat').rglob('*')
                 if p.is_file() and p.suffix in ['.c','.h','.inc']}
    assert current_c == set(c_sources), 'C source inventory changed; fresh coverage is required.'
    for name,digest in c_sources.items():
        assert sha(ROOT / name) == digest, name
    OUT.mkdir(parents=True, exist_ok=True)
    report = TARGET / 'run-optimization/report.md'
    with report.open('w') as output:
        subprocess.run(['python3', str(ROOT / 'benchmarks/run-optimization-report.py')],
                       cwd=ROOT, stdout=output, check=True)
    copies = {
        'performance-report.md': report,
        'verification.json': TARGET / 'verification.json',
        'verification-summary.json': TARGET / 'verification-summary.json',
        'full-proof-gate.log': TARGET / 'run-proof-gate.log',
        'false-contract.log': TARGET / 'false-contract.log',
        'run-gates.json': TARGET / 'run-optimization-gates.json',
        'native-gates.json': TARGET / 'native-gates.json',
        'parallel-receipt.json': TARGET / 'parallel-verification/receipt.json',
        'runtime-receipt.json': TARGET / 'run-current-validation.json',
        'runtime-driver.py': TARGET / 'run-current-validation.py',
        'runtime-driver.log': TARGET / 'run-current-validation-driver.log',
        'runtime-step-receipt.json': ROOT / runtime['step_receipt'],
        'input-provenance.json': TARGET / 'run-input-provenance.json',
        'core-tests.log': tests, 'compat-tests.log': TARGET / 'run-compat.log',
        'workspace-tests.log': extra,
        'sanitizer-tests.log': TARGET / 'run-sanitizers.log',
        'upstream.log': TARGET / 'run-upstream-resumed.log',
        'corpus.log': TARGET / 'run-corpus.log', 'original-corpus.json': TARGET / 'original-corpus.json',
        'fuzz.log': TARGET / 'run-fuzz.log',
        'results.json': TARGET / 'run-optimization/results.json',
        'timing-summary.json': TARGET / 'run-optimization/summary.json',
        'benchmark.log': TARGET / 'run-benchmark.log',
        'after-build-receipt.json': TARGET / 'run-optimization/after-build-receipt.json',
        'baseline-build-receipt.json': TARGET / 'performance-baseline/build-receipt.json',
        'baseline-proof-provenance.json': TARGET / 'performance-baseline/proof-provenance.json',
        'initial-proof.log': TARGET / 'run-full-proof.log',
        'initial-core-tests.log': TARGET / 'run-tests.log',
        'initial-compat-tests.log': TARGET / 'run-compat-initial.log',
        'interrupted-optimized-tests.log': TARGET / 'run-tests-optimized-interrupted.log',
        'color-reference-policy.json': TARGET / 'run-color-check/summary.json',
        'color-reference-assembly.txt': TARGET / 'run-color-check/reference-assembly.txt',
        'sanitizer-runtime-negative.log': TARGET / 'run-sanitizer-runtime-negative.log',
    }
    # Keep the failed attempts and migration inputs distinct from final passes.
    initial_negatives = TARGET / 'run-archives/20261022T184545Z-negative-diagnostics'
    for name in ['receipt.json', 'run-optimization-gates.json', 'reject-run-optimization.py',
                 'reject-native-check.py', 'reject-webp-simd.py', 'reject-throughput-check.py',
                 '23.log', '26.log', 'reject-native-predictor.log',
                 'reject-throughput-identity.log', 'reject-run-word-byte-store.log',
                 'reject-run-webp-lookahead.log', 'reject-webp-simd-color-position.log',
                 'benchmark-fixture-failure.log']:
        copies['initial-negative-' + name] = initial_negatives / name
    last_negative = ROOT / (TARGET / 'run-last-negative-archive.txt').read_text().strip()
    for name in ['receipt.json', '14.log', 'reject-native-check.py', 'reject-native-predictor.log']:
        copies['intermediate-negative-' + name] = last_negative / name
    for result in steps['results']:
        copies['runtime-step-' + result['key'] + '.log'] = ROOT / result['log']
    for log in TARGET.glob('reject-*.log'):
        copies[log.name] = log
    for name, source in copies.items():
        shutil.copyfile(source, OUT / name)
    summary = dict(utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),
        platform=results['metadata']['uname'], core_proof=proof['verified'], errors=0,
        entire_crate=True, negative_proof_gates=len(gates), rust_tests=sum(map(int, rust)),
        core_python_tests=core_methods, compat_python_tests=compat_methods,
        sanitized_python_tests=sanitizer_methods, fuzz_iterations=20000,
        corpus=corpus, timings=timings,
        numerical_reference_policy=colors,
        input_provenance=read(TARGET / 'run-input-provenance.json'),
        c_coverage={'reused_unchanged_sources':True,'historical_receipt_sha256':sha(previous),
                    'source_sha256':c_sources,'coverage':coverage['coverage']},
        test_environment={'CARGO_BUILD_JOBS':'1','CARGO_PROFILE_DEV_OPT_LEVEL':'3','VTIFF_UPSTREAM_TIMEOUT':'30'},
        sanitizer_environment={'CC':'clang','ASAN_OPTIONS':'detect_leaks=0:halt_on_error=1','UBSAN_OPTIONS':'halt_on_error=1',
            'leak_sanitizer':False,'reason':'Process inspection is unavailable in the execution sandbox.'},
        source_sha256=results['metadata']['source_sha256'],
        trusted_float=proof['trusted_float'], trusted_simd=proof['trusted_simd'],
        evidence_sha256={name:sha(OUT / name) for name in sorted(copies)},
        boundary='Core models and local refinements are checked relative to the existing trusted FP/SIMD contracts. C/FFI composition remains tested; C sanitizers do not instrument Rust.')
    (OUT / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    print('Recorded current-source optimization evidence:', OUT)


if __name__ == '__main__':
    main()
