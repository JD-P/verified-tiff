#!/usr/bin/env python3
"""Install isolated, checksum-pinned Linux build/verification tools."""
import argparse
import hashlib
import json
import os
import pathlib
import platform
import subprocess
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
LOCK = json.loads((ROOT / 'toolchain-lock.json').read_text())
TOOLS = ROOT / '.tools'


def host_target():
    machine = {'arm64': 'aarch64', 'amd64': 'x86_64'}.get(
        platform.machine(), platform.machine())
    name = platform.libc_ver()[0]
    musl = name == 'musl' or (not name and list(pathlib.Path('/lib').glob('ld-musl-*.so.1')))
    libc = 'musl' if musl else 'gnu'
    return f'{machine}-unknown-linux-{libc}'


def fetch(url, path, digest):
    if not path.exists():
        print('Downloading', path.name, flush=True)
        tmp = path.with_suffix(path.suffix + '.partial')
        urllib.request.urlretrieve(url, tmp)
        tmp.replace(path)
    with path.open('rb') as stream:
        actual = hashlib.file_digest(stream, 'sha256').hexdigest()
    if actual != digest:
        raise SystemExit(f'Checksum mismatch for {path.name}: {actual}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--build-only', action='store_true',
                        help='install Rust only, without the x86-64 Verus tools')
    mode.add_argument('--verus-from-source', action='store_true',
                      help='build the pinned verifier natively, including on ARM Linux')
    args = parser.parse_args()
    target = host_target()
    hosts = {LOCK['platform']: LOCK['rustup_sha256'], **LOCK['build_hosts']}
    if platform.system() != 'Linux' or target not in hosts:
        raise SystemExit(f'No pinned bootstrap for {platform.system()} {target}.')
    verify = not args.build_only and not args.verus_from_source and target == LOCK['platform']
    TOOLS.mkdir(exist_ok=True)
    print(f'Host: {target}; Rust {LOCK["rust"]}', flush=True)

    if verify:
        version = LOCK['verus']
        archive = TOOLS / 'verus.zip'
        fetch(f'https://github.com/verus-lang/verus/releases/download/release/{version}/verus-{version}-x86-linux.zip',
              archive, LOCK['verus_sha256'])
        if not (TOOLS / 'verus-x86-linux/verus').exists():
            with zipfile.ZipFile(archive) as source:
                for item in source.infolist():
                    if not (TOOLS / item.filename).resolve().is_relative_to(TOOLS.resolve()):
                        raise SystemExit('Unsafe archive path')
                source.extractall(TOOLS)
        for name in ['verus', 'rust_verify', 'z3', 'cargo-verus']:
            (TOOLS / 'verus-x86-linux' / name).chmod(0o755)

    env = dict(os.environ, CARGO_HOME=str(TOOLS / 'cargo'),
               RUSTUP_HOME=str(TOOLS / 'rustup'))
    env['PATH'] = str(TOOLS / 'cargo/bin') + os.pathsep + env['PATH']
    rustup = TOOLS / 'cargo/bin/rustup'
    if not rustup.exists():
        init = TOOLS / f'rustup-init-{target}'
        fetch(f'https://static.rust-lang.org/rustup/archive/{LOCK["rustup"]}/{target}/rustup-init',
              init, hosts[target])
        init.chmod(0o755)
        subprocess.run([str(init), '-y', '--no-modify-path', '--profile', 'minimal',
                        '--default-host', target, '--default-toolchain', LOCK['rust']],
                       env=env, check=True)
    else:
        subprocess.run([str(rustup), 'toolchain', 'install', LOCK['rust'], '--profile', 'minimal'],
                       env=env, check=True)
    if verify:
        subprocess.run([str(TOOLS / 'verus-x86-linux/verus'), '--version'], env=env, check=True)
    subprocess.run(['cargo', 'fetch', '--locked'], cwd=ROOT, env=env, check=True)
    if args.verus_from_source:
        subprocess.run(['python3', str(ROOT / 'scripts/build-verus.py')],
                       cwd=ROOT, env=env, check=True)
    native = TOOLS / f'verus-{target}'
    if verify:
        print('Bootstrap complete. Run bash scripts/verify.sh and bash scripts/test.sh.')
    elif not args.build_only and (native / 'version.json').is_file():
        result = subprocess.check_output([str(native / 'verus'), '--version', '--output-json'],
                                         env=env, text=True)
        if json.loads(result)['verus']['commit'] != LOCK['verus_commit']:
            raise SystemExit('Native verifier has a different commit; rebuild it.')
        print('Native verification tools ready. Run bash scripts/verify.sh.\n'
              'Bootstrap itself does not verify the TIFF decoder.')
    else:
        print('Build toolchain ready. Run bash scripts/build.sh.\n'
              'For native verification, run python3 scripts/build-verus.py\n'
              '(or bootstrap.py --verus-from-source). No decoder proofs were run by this bootstrap.')


if __name__ == '__main__':
    main()
