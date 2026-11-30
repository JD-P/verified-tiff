#!/usr/bin/env python3
"""Resolve glibc IFUNC samples using this host's selected entry points and FDEs.

Only a sample inside the selected function's unwind extent is attributed.
memcpy and memmove share an implementation here and cannot be distinguished.
This supplements, rather than modifies, the original flat CPU profiles.
"""
import collections
import ctypes
import gzip
import hashlib
import json
import pathlib
import re
import subprocess

ROOT = pathlib.Path.cwd()
OUT = ROOT / 'target/remaining-performance'
libc = ctypes.CDLL('libc.so.6')
loader = ctypes.CDLL(None)


class DlInfo(ctypes.Structure):
    _fields_ = [('filename', ctypes.c_char_p), ('base', ctypes.c_void_p),
                ('symbol', ctypes.c_char_p), ('address', ctypes.c_void_p)]


loader.dladdr.argtypes = [ctypes.c_void_p, ctypes.POINTER(DlInfo)]
loader.dladdr.restype = ctypes.c_int
info = DlInfo()
assert loader.dladdr(ctypes.cast(libc.memcpy, ctypes.c_void_p), ctypes.byref(info))
libc_path = pathlib.Path(info.filename.decode())
frames = subprocess.check_output(['readelf', '--debug-dump=frames', libc_path], text=True)
extents = [(int(a, 16), int(b, 16)) for a, b in
           re.findall(r'FDE[^\n]*pc=([0-9a-f]+)\.\.([0-9a-f]+)', frames)]
resolved = {}
for name in ('memcpy', 'memmove', 'memset', 'bzero', 'memcmp', 'strlen'):
    address = ctypes.cast(getattr(libc, name), ctypes.c_void_p)
    assert loader.dladdr(address, ctypes.byref(info))
    assert pathlib.Path(info.filename.decode()).resolve() == libc_path.resolve()
    entry = address.value - info.base
    matches = [(a, b) for a, b in extents if a <= entry < b]
    assert len(matches) == 1
    start, end = matches[0]
    if (start, end) not in resolved:
        resolved[start, end] = dict(names=[], entry=entry, start=start, end=end)
    resolved[start, end]['names'].append(name)

profiles = json.load(gzip.open(OUT / 'profiles.json.gz', 'rt'))
records = []
raw = {}
for record in profiles['records']:
    for engine, profile in record['profiles'].items():
        filename = record['name'] + '-' + record['mode'] + '-' + engine + '.pcs'
        lines = (OUT / filename).read_text().splitlines()
        raw[filename] = '\n'.join(lines) + '\n'
        modules = []
        for line in lines[1:]:
            if line.startswith('module '):
                _, base, start, end, path = line.split(' ', 4)
                if pathlib.Path(path).name == libc_path.name:
                    assert pathlib.Path(path).resolve() == libc_path.resolve()
                    modules.append(tuple(int(v, 16) for v in (base, start, end)))
        assert len(modules) == 1
        base, start, end = modules[0]
        counts = collections.Counter()
        total = 0
        libc_samples = 0
        for line in lines[1:]:
            if line.startswith('module '):
                continue
            total += 1
            pc = int(line, 16)
            if start <= pc < end:
                libc_samples += 1
                offset = pc - base
                name = 'other libc'
                for extent in resolved.values():
                    if extent['start'] <= offset < extent['end']:
                        name = '/'.join(extent['names'])
                        break
                counts[name] += 1
        assert total == profile['samples']
        records.append(dict(name=record['name'], mode=record['mode'], engine=engine,
                            samples=total, libc_samples=libc_samples,
                            functions=[dict(function=n, samples=c, percent=100*c/total)
                                       for n, c in counts.most_common()]))

receipt = dict(method=__doc__, libc_path=str(libc_path),
               libc_sha256=hashlib.sha256(libc_path.read_bytes()).hexdigest(),
               extents=list(resolved.values()), records=records)
(OUT / 'memory-symbols.json').write_text(json.dumps(receipt, indent=2) + '\n')
(OUT / 'raw-pcs.json.gz').write_bytes(gzip.compress(json.dumps(raw, separators=(',', ':')).encode(), mtime=0))
for record in records:
    print(record['name'], record['engine'],
          [(f['function'], round(f['percent'], 1)) for f in record['functions']])
