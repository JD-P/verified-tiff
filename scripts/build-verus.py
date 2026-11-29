#!/usr/bin/env python3
"""Build pinned Verus for native Linux, with a pinned native Z3 solver."""
import argparse
import hashlib
import json
import os
import pathlib
import platform
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

from bootstrap import ROOT, LOCK, TOOLS, fetch, host_target


def run(args, *, cwd=ROOT, env=None):
    print('+', ' '.join(map(str, args)), flush=True)
    subprocess.run(list(map(str, args)), cwd=cwd, env=env, check=True)


def verify_tree(archive, folder):
    """Check every original source file, excluding generated build outputs."""
    with tarfile.open(archive) as source:
        for item in source.getmembers():
            if not item.isfile():
                continue
            relative = pathlib.Path(item.name).parts[1:]
            path = folder.joinpath(*relative)
            expected = hashlib.sha256(source.extractfile(item).read()).digest()
            if not path.is_file() or hashlib.sha256(path.read_bytes()).digest() != expected:
                raise SystemExit(f'Changed pinned source: {path}')


def prepare_verus():
    archive = TOOLS / 'verus-source.tar.gz'
    fetch(f'https://codeload.github.com/verus-lang/verus/tar.gz/{LOCK["verus_commit"]}',
          archive, LOCK['verus_source_sha256'])
    source = TOOLS / 'verus-native-source'
    if not source.exists():
        run(['git', 'init', source])
    # Use an isolated real checkout: upstream build scripts derive version and
    # commit information from Git. Never inherit this project's parent HEAD.
    try:
        head = subprocess.check_output(['git', '-C', str(source), 'rev-parse', 'HEAD'],
                                       text=True, stderr=subprocess.DEVNULL).strip()
    except subprocess.CalledProcessError:
        run(['git', '-C', source, 'fetch', '--depth=1',
             'https://github.com/verus-lang/verus.git', LOCK['verus_commit']])
        run(['git', '-C', source, 'checkout', '--detach', 'FETCH_HEAD'])
        head = subprocess.check_output(['git', '-C', str(source), 'rev-parse', 'HEAD'],
                                       text=True).strip()
    if head != LOCK['verus_commit']:
        raise SystemExit(f'Unexpected Verus checkout: {head}')
    verify_tree(archive, source)
    return source / 'source'


def build_z3(jobs):
    archive = TOOLS / f'z3-{LOCK["z3"]}-source.tar.gz'
    fetch(f'https://codeload.github.com/Z3Prover/z3/tar.gz/refs/tags/z3-{LOCK["z3"]}',
          archive, LOCK['z3_source_sha256'])
    source = TOOLS / 'z3-source'
    if not source.exists():
        with tarfile.open(archive) as data:
            top = data.getmembers()[0].name.split('/')[0]
            data.extractall(TOOLS, filter='data')
        (TOOLS / top).rename(source)
    verify_tree(archive, source)
    build = TOOLS / 'z3-build'
    run(['cmake', '-S', source, '-B', build, '-G', 'Ninja',
         '-DCMAKE_BUILD_TYPE=Release', '-DCMAKE_CXX_FLAGS_RELEASE=-O2 -DNDEBUG',
         '-DZ3_BUILD_LIBZ3_SHARED=OFF', '-DZ3_BUILD_TEST_EXECUTABLES=OFF',
         '-DZ3_ENABLE_EXAMPLE_TARGETS=OFF', '-DZ3_INCLUDE_GIT_HASH=OFF',
         '-DZ3_INCLUDE_GIT_DESCRIBE=OFF'])
    run(['cmake', '--build', build, '--target', 'z3', f'-j{jobs}'])
    return build / 'z3'


def prepare_z3(host, jobs, from_source):
    package = LOCK['z3_native_packages'].get(host)
    if from_source or package is None:
        binary = build_z3(jobs)
        provenance = {'source_archive_sha256': LOCK['z3_source_sha256']}
    else:
        cache = TOOLS / 'z3-apk'
        cache.mkdir(exist_ok=True)
        archive = cache / package['url'].rsplit('/', 1)[1]
        fetch(package['url'], archive, package['sha256'])
        # Verify against the host's trusted Alpine signing keys as well as
        # the recorded SHA-256. Extract locally; do not install system files.
        run(['apk', 'verify', archive])
        with tempfile.TemporaryDirectory(prefix='extract-', dir=cache) as temporary:
            folder = pathlib.Path(temporary)
            run(['apk', 'extract', '--no-chown', '--destination', folder, archive])
            shutil.copy2(folder / 'usr/bin/z3', TOOLS / 'z3-native')
        binary = TOOLS / 'z3-native'
        provenance = {'signed_apk': package}
    version = subprocess.check_output([str(binary), '--version'], text=True).strip()
    if version != f'Z3 version {LOCK["z3"]} - 64 bit':
        raise SystemExit(f'Unexpected native solver: {version}')
    if binary != TOOLS / 'z3-native':
        shutil.copy2(binary, TOOLS / 'z3-native')
    provenance.update(host=host, version=LOCK['z3'],
                      binary_sha256=hashlib.sha256((TOOLS / 'z3-native').read_bytes()).hexdigest())
    (TOOLS / 'z3-native.json').write_text(json.dumps(provenance, indent=2) + '\n')
    print(version, flush=True)


def compiler_env(source, host):
    env = dict(os.environ, CARGO_HOME=str(TOOLS / 'cargo'),
               RUSTUP_HOME=str(TOOLS / 'rustup'),
               RUSTUP_TOOLCHAIN=f'{LOCK["rust"]}-{host}',
               VARGO_TOOLCHAIN=f'{LOCK["rust"]}-{host}',
               CARGO_BUILD_JOBS=os.environ.get('CARGO_BUILD_JOBS', '1'))
    env['PATH'] = str(TOOLS / 'cargo/bin') + os.pathsep + env['PATH']
    # Preserve every upstream compiler flag. musl needs dynamic CRT linkage to
    # import rustc_driver; this changes linkage, not verification or erasure.
    config = tomllib.loads((source / '.cargo/config.toml').read_text())
    flags = list(config['build']['rustflags'])
    if host.endswith('-musl'):
        flags += ['-C', 'target-feature=-crt-static']
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    env['VERUS_Z3_PATH'] = str(TOOLS / 'z3-native')
    return env


def pin_vstd_lock(source, env):
    # vstd is an excluded standalone crate. Seed its lock from the pinned
    # compiler workspace, then permit Cargo to add the root and prune unused
    # entries. Every resolved registry package must remain in the pinned set.
    lock = source / 'vstd/Cargo.lock'
    if not lock.exists():
        shutil.copyfile(source / 'Cargo.lock', lock)
    subprocess.run(['cargo', 'metadata', '--offline', '--format-version', '1',
                    '--manifest-path', 'vstd/Cargo.toml'], cwd=source, env=env,
                   stdout=subprocess.DEVNULL, check=True)
    original = tomllib.loads((source / 'Cargo.lock').read_text())['package']
    resolved = tomllib.loads(lock.read_text())['package']
    def identity(package):
        return tuple(package.get(key) for key in ('name', 'version', 'source', 'checksum'))
    allowed = {identity(package) for package in original}
    for package in resolved:
        if package.get('source') and identity(package) not in allowed:
            raise SystemExit(f'Unpinned vstd dependency: {package["name"]} {package["version"]}')


def publish(source, host, env):
    built = source / 'target-verus/release'
    destination = TOOLS / f'verus-{host}'
    with tempfile.TemporaryDirectory(prefix=f'verus-{host}-', dir=TOOLS) as temporary:
        folder = pathlib.Path(temporary)
        names = ['verus', 'rust_verify', 'cargo-verus', 'libverus_builtin.rlib',
                 'libverus_builtin_macros.so', 'libverus_state_machines_macros.so',
                 'libvstd.rlib', 'vstd.vir']
        for name in names:
            shutil.copy2(built / name, folder / name)
        shutil.copy2(TOOLS / 'z3-native', folder / 'z3')
        shutil.copytree(source / 'vstd', folder / 'vstd',
                        ignore=shutil.ignore_patterns('target', 'Cargo.lock'))
        (folder / 'verus-root').touch()
        runtime = dict(env, VERUS_Z3_PATH=str(folder / 'z3'))
        version = json.loads(subprocess.check_output(
            [str(folder / 'verus'), '--version', '--output-json'], env=runtime, text=True))
        if (version['verus']['commit'] != LOCK['verus_commit']
                or version['verus']['version'] != LOCK['verus']
                or version['verus']['toolchain'] != f'{LOCK["rust"]}-{host}'):
            raise SystemExit(f'Unexpected native verifier identity: {version}')
        check = ROOT / 'target/native-verus-check'
        check.mkdir(parents=True, exist_ok=True)
        positive = subprocess.run([str(folder / 'verus'), '--num-threads', '1',
                                   '--triggers-mode', 'silent', '--output-json',
                                   '--compile', '-o', str(check / 'vectors'),
                                   str(source.parent / 'examples/vectors.rs')],
                                  env=runtime, text=True, capture_output=True)
        (check / 'positive.json').write_text(positive.stdout)
        (check / 'positive.stderr').write_text(positive.stderr)
        if positive.returncode:
            raise SystemExit(f'Native positive proof failed: {positive.stderr}')
        result = json.loads(positive.stdout)['verification-results']
        if not result['success'] or result['errors'] or result['verified'] < 1:
            raise SystemExit(f'Unexpected native proof result: {result}')
        execution = subprocess.run([str(check / 'vectors')], text=True, capture_output=True)
        (check / 'vectors.stdout').write_text(execution.stdout)
        (check / 'vectors.stderr').write_text(execution.stderr)
        expected = ('7\n\n' + ''.join(f'{x}\n' for x in range(90, -1, -10))
                    + 'Pushed 5 values:\n' + ''.join(f'{x}\n' for x in range(5)))
        if execution.returncode or execution.stdout != expected:
            raise SystemExit(f'Native verified executable failed: {execution}')
        negative = subprocess.run([str(folder / 'verus'), '--num-threads', '1',
                                   '--crate-type', 'lib',
                                   str(ROOT / 'tests/proof_failure/false_contract.rs')],
                                  env=runtime, text=True, capture_output=True)
        diagnostic = negative.stdout + negative.stderr
        (check / 'false-contract.log').write_text(diagnostic)
        if negative.returncode == 0 or 'postcondition not satisfied' not in diagnostic:
            raise SystemExit(f'Native false-contract check failed: {diagnostic}')
        def sha(path):
            return hashlib.sha256(path.read_bytes()).hexdigest()
        version['native_build'] = {
            'host': host, 'source_archive_sha256': LOCK['verus_source_sha256'],
            'compiler_lock_sha256': sha(source / 'Cargo.lock'),
            'vstd_lock_sha256': sha(source / 'vstd/Cargo.lock'),
            'rustflags': runtime['CARGO_ENCODED_RUSTFLAGS'].split('\x1f'),
            'vstd_verified': True, 'positive_verified': result['verified'],
            'native_example_executed': True,
            'false_postcondition_rejected': True,
            'solver': json.loads((TOOLS / 'z3-native.json').read_text()),
            'artifacts_sha256': {name: sha(folder / name) for name in names + ['z3']},
        }
        (folder / 'version.json').write_text(json.dumps(version, indent=2) + '\n')
        if destination.exists():
            backup = pathlib.Path(tempfile.mkdtemp(prefix=destination.name + '-previous-', dir=TOOLS))
            os.replace(destination, backup)
            print(f'Previous native tools retained at {backup}', flush=True)
        os.replace(folder, destination)
    print(f'Native Verus ready: {destination / "verus"}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--stage', choices=['all', 'z3', 'compiler', 'vstd'], default='all')
    parser.add_argument('--z3-jobs', type=int, default=2)
    parser.add_argument('--z3-from-source', action='store_true',
                        help='build Z3 even when a pinned signed native package is available')
    args = parser.parse_args()
    host = host_target()
    if platform.system() != 'Linux' or not host.startswith(('aarch64-unknown-linux-', 'x86_64-unknown-linux-')):
        raise SystemExit(f'Unsupported native build host: {host}')
    if args.z3_jobs < 1:
        parser.error('--z3-jobs must be positive')
    TOOLS.mkdir(exist_ok=True)
    if args.stage in ('all', 'z3'):
        prepare_z3(host, args.z3_jobs, args.z3_from_source)
    if args.stage == 'z3':
        return
    source = prepare_verus()
    env = compiler_env(source, host)
    if args.stage in ('all', 'compiler'):
        run(['rustup', 'component', 'add', '--toolchain', LOCK['rust'],
             'rustc-dev', 'llvm-tools', 'rustfmt'], env=env)
        run(['cargo', 'fetch', '--locked'], cwd=source, env=env)
        run(['cargo', 'build', '--locked', '--release', '-p', 'rust_verify',
             '-p', 'verus', '-p', 'cargo-verus'], cwd=source, env=env)
    if args.stage in ('all', 'vstd'):
        run([TOOLS / 'z3-native', '--version'])
        pin_vstd_lock(source, env)
        # Invoke the already built upstream tool directly. A fresh `cargo run`
        # with fewer workspace roots would rebuild its feature-unified deps.
        run([source / 'target-verus/release/cargo-verus',
             'build', '--locked', '--offline', '--release', '--manifest-path',
             'vstd/Cargo.toml', '--', '--num-threads', '1'],
            cwd=source, env=env)
        folder = source / 'target-verus/release'
        shutil.copy2(TOOLS / 'z3-native', folder / 'z3')
        publish(source, host, env)


if __name__ == '__main__':
    main()
