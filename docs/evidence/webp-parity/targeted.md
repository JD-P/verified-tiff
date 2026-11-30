# Eighteen targeted public reads

9 shuffled rounds, 200 ms per engine and case, pinned to CPU 2. A fresh
handle and the complete operation are included. Every output matches C exactly.

| Fixture | Operation | Before ms | After ms | C ms | After/C |
| --- | --- | ---: | ---: | ---: | ---: |
| webp-lossless | crop | 1.780 | 0.395 | 0.660 | 0.597× |
| webp-lossless | native | 14.607 | 3.804 | 3.971 | 0.958× |
| webp-lossless | rgba | 17.065 | 5.422 | 5.553 | 0.976× |
| webp-lossless-odd | crop | 0.977 | 0.223 | 0.516 | 0.433× |
| webp-lossless-odd | native | 0.920 | 0.206 | 0.274 | 0.752× |
| webp-lossless-odd | rgba | 1.081 | 0.293 | 0.516 | 0.569× |
| webp-lossless-opaque | crop | 1.818 | 0.394 | 0.603 | 0.653× |
| webp-lossless-opaque | native | 14.899 | 3.378 | 3.789 | 0.891× |
| webp-lossless-opaque | rgba | 16.402 | 4.045 | 4.742 | 0.853× |
| webp-lossy | crop | 2.748 | 0.776 | 1.363 | 0.569× |
| webp-lossy | native | 23.784 | 6.456 | 8.369 | 0.771× |
| webp-lossy | rgba | 26.066 | 8.151 | 9.625 | 0.847× |
| webp-lossy-odd | crop | 1.676 | 0.472 | 0.734 | 0.643× |
| webp-lossy-odd | native | 1.679 | 0.446 | 0.563 | 0.792× |
| webp-lossy-odd | rgba | 1.822 | 0.541 | 0.658 | 0.822× |
| webp-lossy-opaque | crop | 2.442 | 0.568 | 0.581 | 0.977× |
| webp-lossy-opaque | native | 20.334 | 4.602 | 4.503 | 1.022× |
| webp-lossy-opaque | rgba | 19.559 | 5.143 | 5.171 | 0.994× |

Geometric mean: 0.764× C time, from 2.983×. The speedup over the rebuilt baseline is 3.90×. The slowest ratio is 1.022×.

## Independent adjacent-pair check

Twelve balanced adjacent C/verified pairs per case, 300 ms per engine. These results retain the original nine-round and full-suite measurements.

| Fixture | Operation | Median paired after/C | Pair Q1 | Pair Q3 |
| --- | --- | ---: | ---: | ---: |
| webp-lossless | crop | 0.582× | 0.576× | 0.595× |
| webp-lossless | native | 0.928× | 0.888× | 0.944× |
| webp-lossless | rgba | 0.995× | 0.924× | 1.071× |
| webp-lossless-odd | crop | 0.413× | 0.387× | 0.418× |
| webp-lossless-odd | native | 0.748× | 0.718× | 0.785× |
| webp-lossless-odd | rgba | 0.567× | 0.554× | 0.573× |
| webp-lossless-opaque | crop | 0.643× | 0.625× | 0.660× |
| webp-lossless-opaque | native | 0.852× | 0.817× | 0.900× |
| webp-lossless-opaque | rgba | 0.854× | 0.828× | 0.881× |
| webp-lossy | crop | 0.559× | 0.547× | 0.565× |
| webp-lossy | native | 0.797× | 0.791× | 0.831× |
| webp-lossy | rgba | 0.843× | 0.821× | 0.857× |
| webp-lossy-odd | crop | 0.598× | 0.555× | 0.612× |
| webp-lossy-odd | native | 0.800× | 0.764× | 0.816× |
| webp-lossy-odd | rgba | 0.833× | 0.782× | 0.860× |
| webp-lossy-opaque | crop | 0.997× | 0.977× | 1.049× |
| webp-lossy-opaque | native | 0.979× | 0.929× | 1.017× |
| webp-lossy-opaque | rgba | 0.982× | 0.968× | 1.005× |

Geometric mean paired ratio: 0.755×; slowest median pair: 0.997×.
