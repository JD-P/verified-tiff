#!/usr/bin/env bash
set -euo pipefail
source scripts/env.sh
output="$TIFF_ROOT/target/compat"
cc -std=c11 -O2 -g -Wall -Wextra -Werror -Icompat/include compat/tests/api.c -L"$output" -Wl,-rpath,"$output" -ltiff -lpthread -o "$output/api-test"
cc -std=c11 -O2 -g -Wall -Wextra -Werror -Icompat/include "$output/stub_smoke.c" -L"$output" -Wl,-rpath,"$output" -ltiff -o "$output/stub-test"
cc -std=c11 -O2 -g -I.tools/tiff-4.7.1/libtiff compat/tests/dump.c -L"$output" -Wl,-rpath,"$output" -ltiff -o "$output/dump"
.tools/tiff-4.7.1/libtool --mode=link --tag=CC cc -std=c11 -O2 -I.tools/tiff-4.7.1/libtiff compat/tests/dump.c .tools/tiff-4.7.1/libtiff/libtiff.la -o "$output/dump-libtiff"
cc -std=c11 -O2 -g -I.tools/tiff-4.7.1/libtiff compat/tests/dump.c -Wl,-l:libtiff.so.6 -o "$output/prelinked-dump"
cc -std=c11 -O2 -g -Wall -Wextra -Werror -Icompat/include compat/tests/mutate.c -L"$output" -Wl,-rpath,"$output" -ltiff -o "$output/mutate-test"
python3 compat/tests/test.py
