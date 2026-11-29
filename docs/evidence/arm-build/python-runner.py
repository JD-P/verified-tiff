"""Run existing CLI tests against the native release executable, unchanged expectations."""
import importlib
import pathlib
import sys
import unittest

root = pathlib.Path.cwd()
sys.path.insert(0, str(root / 'tests'))
binary = root / 'target/release/verified-tiff'
names = sys.argv[1:] or [
    'extended', 'integration', 'lzw_tail', 'lzw_legacy', 'alpha',
    'deflate', 'jpeg', 'fax', 'float64', 'webp', 'logluv', 'upstream',
]
for name in names:
    module = importlib.import_module(name)
    module.BIN = binary
    if name == 'corpus':
        module.run()
    else:
        result = unittest.TextTestRunner(verbosity=2).run(
            unittest.defaultTestLoader.loadTestsFromModule(module))
        if not result.wasSuccessful():
            raise SystemExit(1)
