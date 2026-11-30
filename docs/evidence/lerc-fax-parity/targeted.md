# Fifteen targeted public reads

Nine shuffled rounds, 200 ms per engine and case, on CPU 2. Each iteration opens a fresh handle and completes the public API operation. All complete outputs match C exactly.

| Fixture | Operation | Before ms | After ms | C ms | After/C |
| --- | --- | ---: | ---: | ---: | ---: |
| fax-g3 | native | 1.768 | 0.654 | 0.696 | 0.938× |
| fax-g3 | rgba | 2.502 | 0.978 | 1.066 | 0.917× |
| fax-g4 | native | 1.470 | 0.384 | 0.611 | 0.629× |
| fax-g4 | rgba | 2.212 | 0.685 | 0.982 | 0.698× |
| fax-rle | native | 1.691 | 0.655 | 0.655 | 1.000× |
| fax-rle | rgba | 2.471 | 0.964 | 0.974 | 0.989× |
| lerc-float-deflate | native | 13.422 | 4.430 | 4.294 | 1.032× |
| lerc-float-plain | native | 9.768 | 2.287 | 3.156 | 0.725× |
| lerc-float-zstd | native | 12.632 | 4.114 | 4.029 | 1.021× |
| lerc-float32-strips | native | 8.533 | 2.293 | 3.172 | 0.723× |
| lerc-float64-tiled | native | 10.202 | 2.392 | 3.439 | 0.696× |
| lerc-int16-tiled | native | 13.857 | 3.521 | 3.327 | 1.058× |
| lerc-uint16-tiled | native | 13.853 | 3.506 | 3.347 | 1.048× |
| original-testfax4.tiff | native | 5.503 | 2.142 | 2.289 | 0.936× |
| original-testfax4.tiff | rgba | 17.639 | 6.137 | 6.717 | 0.914× |

Geometric mean: 0.875× C, from 2.817×. The separate twelve-pair check gives 0.865× C, with a slowest paired ratio of 1.029×.
