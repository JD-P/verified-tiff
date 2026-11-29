# Run optimization measurements

Measured 2026-10-22T18:51:20.587794+00:00 on aarch64 (CPU 0). Each workload used 7 shuffled serial batches of at least 100 ms per implementation.

All 116 recorded before/after comparisons are byte-exact, including JPEG. 114 outputs match libtiff exactly; 2 JPEG outputs have a maximum channel error of three or less.

Baseline/final above one means the final reader is faster. Final/libtiff above one means the final reader is slower than libtiff. Aggregates are geometric means of per-workload ratios.

| Population | Count | Baseline/final | Final/libtiff |
| --- | --- | --- | --- |
| Main decode operations | 95 | 1.687× | 3.053× |
| All decode operations | 106 | 1.736× | 2.995× |
| All workloads | 116 | 1.713× | 2.517× |

## Main suite by operation

| Operation | Count | Baseline/final | Final/libtiff |
| --- | --- | --- | --- |
| crop | 18 | 1.822× | 1.956× |
| firstrow | 3 | 1.892× | 1.932× |
| lookup | 1 | 1.030× | 0.003× |
| lookup-lazy | 1 | 1.007× | 0.005× |
| native | 40 | 1.577× | 3.965× |
| open | 1 | 1.042× | 0.002× |
| open-lazy | 1 | 1.035× | 0.293× |
| rgba | 28 | 1.802× | 2.797× |
| scan | 9 | 1.586× | 3.056× |

## All workloads

Times are median milliseconds per operation.

| Group | Fixture | Task | Baseline ms | Final ms | libtiff ms | Baseline/final | Final/libtiff |
| --- | --- | --- | --- | --- | --- | --- | --- |
| main | gray-none | native | 4.81936 | 4.4407 | 1.79995 | 1.085× | 2.467× |
| main | gray-none | scan | 3.38502 | 3.11478 | 2.79213 | 1.087× | 1.116× |
| main | gray-none | rgba | 26.5231 | 15.4679 | 11.3947 | 1.715× | 1.357× |
| main | rgb-none | native | 11.0743 | 10.9207 | 4.02722 | 1.014× | 2.712× |
| main | rgb-none | rgba | 38.5642 | 30.5252 | 12.4611 | 1.263× | 2.450× |
| main | rgb-none | crop | 1.35679 | 1.19146 | 1.99808 | 1.139× | 0.596× |
| main | gray-packbits | native | 22.5804 | 22.4297 | 3.98932 | 1.007× | 5.622× |
| main | gray-packbits | scan | 21.2567 | 21.834 | 4.18177 | 0.974× | 5.221× |
| main | gray-packbits | rgba | 44.0967 | 34.0308 | 13.5363 | 1.296× | 2.514× |
| main | gray-lzw | native | 76.9576 | 32.1544 | 15.7417 | 2.393× | 2.043× |
| main | gray-lzw | scan | 74.81 | 31.5518 | 15.9132 | 2.371× | 1.983× |
| main | gray-lzw | rgba | 98.8965 | 47.5926 | 25.2336 | 2.078× | 1.886× |
| main | rgb-lzw | native | 196.419 | 103.499 | 44.441 | 1.898× | 2.329× |
| main | rgb-lzw | rgba | 229.044 | 127.685 | 53.3458 | 1.794× | 2.394× |
| main | rgb-lzw | crop | 47.618 | 13.9614 | 6.86843 | 3.411× | 2.033× |
| main | gray-deflate | native | 45.9841 | 18.7857 | 6.02639 | 2.448× | 3.117× |
| main | gray-deflate | scan | 42.4419 | 14.9711 | 6.51991 | 2.835× | 2.296× |
| main | gray-deflate | rgba | 66.4488 | 27.3141 | 15.3389 | 2.433× | 1.781× |
| main | rgb-deflate | native | 78.0896 | 35.361 | 16.2298 | 2.208× | 2.179× |
| main | rgb-deflate | rgba | 110.584 | 61.1857 | 23.7753 | 1.807× | 2.573× |
| main | rgb-deflate | crop | 19.2894 | 7.90379 | 3.01341 | 2.441× | 2.623× |
| main | gray-zstd | native | 10.9583 | 10.8334 | 1.83599 | 1.012× | 5.901× |
| main | gray-zstd | scan | 10.5227 | 10.0808 | 2.6203 | 1.044× | 3.847× |
| main | gray-zstd | rgba | 34.0773 | 21.5436 | 11.4417 | 1.582× | 1.883× |
| main | rgb-zstd | native | 27.318 | 27.542 | 3.50913 | 0.992× | 7.849× |
| main | rgb-zstd | rgba | 51.0278 | 42.9977 | 12.1193 | 1.187× | 3.548× |
| main | rgb-zstd | crop | 2.92556 | 2.66814 | 1.96985 | 1.096× | 1.354× |
| main | noise-lzw | native | 222.193 | 94.3707 | 29.4966 | 2.354× | 3.199× |
| main | noise-deflate | native | 63.2734 | 15.1358 | 3.96859 | 4.180× | 3.814× |
| main | noise-zstd | native | 14.989 | 12.7196 | 2.81739 | 1.178× | 4.515× |
| main | jpeg-smooth | native | 271.851 | 162.106 | 38.5531 | 1.677× | 4.205× |
| main | jpeg-smooth | rgba | 291.8 | 171.603 | 46.5563 | 1.700× | 3.686× |
| main | jpeg-texture | native | 850.64 | 401.25 | 144.576 | 2.120× | 2.775× |
| main | jpeg-texture | rgba | 871.161 | 414.329 | 152.959 | 2.103× | 2.709× |
| main | rgb-tiled-lzw | native | 179.46 | 57.5908 | 34.3343 | 3.116× | 1.677× |
| main | rgb-tiled-lzw | rgba | 198.83 | 79.5349 | 44.2865 | 2.500× | 1.796× |
| main | rgb-tiled-lzw | crop | 15.2809 | 5.7749 | 4.13365 | 2.646× | 1.397× |
| main | gray16-deflate-p2 | native | 147.23 | 75.1416 | 22.7424 | 1.959× | 3.304× |
| main | gray16-deflate-p2 | scan | 255.662 | 175.371 | 24.8172 | 1.458× | 7.067× |
| main | float32-deflate-p3 | native | 245.16 | 189.328 | 83.7165 | 1.295× | 2.262× |
| main | float32-deflate-p3 | scan | 291.995 | 191.635 | 74.6894 | 1.524× | 2.566× |
| main | float16-deflate-p3 | native | 107.944 | 80.8132 | 37.8626 | 1.336× | 2.134× |
| main | float16-deflate-p3 | scan | 240.975 | 197.601 | 42.7159 | 1.220× | 4.626× |
| main | complex64-lzw | native | 654.872 | 368.66 | 137.003 | 1.776× | 2.691× |
| main | complex64-lzw | scan | 1255 | 396.525 | 145.875 | 3.165× | 2.718× |
| main | fax-rle | native | 58.2473 | 35.9753 | 7.40172 | 1.619× | 4.860× |
| main | fax-rle | rgba | 65.6663 | 40.0162 | 9.662 | 1.641× | 4.142× |
| main | fax-g3 | native | 82.6926 | 46.3532 | 6.68104 | 1.784× | 6.938× |
| main | fax-g3 | rgba | 102.727 | 62.2007 | 9.72232 | 1.652× | 6.398× |
| main | fax-g4 | native | 75.5216 | 34.9725 | 6.88652 | 2.159× | 5.078× |
| main | fax-g4 | rgba | 93.0559 | 47.6776 | 10.4138 | 1.952× | 4.578× |
| main | webp-lossless | native | 270.074 | 247.773 | 50.6883 | 1.090× | 4.888× |
| main | webp-lossless | rgba | 292.798 | 258.042 | 76.1201 | 1.135× | 3.390× |
| main | webp-lossless | crop | 29.3309 | 27.6848 | 7.23482 | 1.059× | 3.827× |
| main | webp-lossy | native | 449.813 | 445.359 | 74.3222 | 1.010× | 5.992× |
| main | webp-lossy | rgba | 477.724 | 447.391 | 101.312 | 1.068× | 4.416× |
| main | webp-lossy | crop | 59.0191 | 58.1555 | 12.5526 | 1.015× | 4.633× |
| main | lerc-float-plain | native | 158.053 | 163.408 | 28.2141 | 0.967× | 5.792× |
| main | lerc-float-deflate | native | 227.407 | 198.286 | 36.6737 | 1.147× | 5.407× |
| main | lerc-float-zstd | native | 205.821 | 199.973 | 37.0241 | 1.029× | 5.401× |
| main | cmyk-deflate | rgba | 389.451 | 101.522 | 47.7297 | 3.836× | 2.127× |
| main | cmyk-deflate | crop | 26.5616 | 9.69478 | 4.01632 | 2.740× | 2.414× |
| main | lab-deflate | rgba | 547.175 | 314.237 | 303.54 | 1.741× | 1.035× |
| main | lab-deflate | crop | 24.6951 | 11.5202 | 8.15378 | 2.144× | 1.413× |
| main | large-strip-none | firstrow | 0.0451331 | 0.0424371 | 35.7765 | 1.064× | 0.001× |
| main | large-strip-none | crop | 1.32755 | 1.15448 | 60.496 | 1.150× | 0.019× |
| main | large-strip-lzw | firstrow | 1066.55 | 525.162 | 15.5969 | 2.031× | 33.671× |
| main | large-strip-lzw | crop | 1640.36 | 948.136 | 167.01 | 1.730× | 5.677× |
| main | large-strip-deflate | firstrow | 327.13 | 104.307 | 0.578012 | 3.136× | 180.457× |
| main | large-strip-deflate | crop | 496.321 | 158.543 | 52.0859 | 3.131× | 3.044× |
| main | many-strips | open | 0.0327413 | 0.0314352 | 15.3015 | 1.042× | 0.002× |
| main | many-strips | lookup | 0.0397197 | 0.038578 | 15.176 | 1.030× | 0.003× |
| main | many-strips | open-lazy | 0.0330321 | 0.0319037 | 0.108946 | 1.035× | 0.293× |
| main | many-strips | lookup-lazy | 0.0399357 | 0.0396577 | 7.24254 | 1.007× | 0.005× |
| main | original-lzw-single-strip.tiff | native | 53.4042 | 48.3024 | 9.42522 | 1.106× | 5.125× |
| main | original-lzw-single-strip.tiff | rgba | 349.961 | 291.067 | 77.3755 | 1.202× | 3.762× |
| main | original-testfax4.tiff | native | 371.834 | 78.5067 | 15.7408 | 4.736× | 4.987× |
| main | original-testfax4.tiff | rgba | 455.914 | 148.405 | 39.1358 | 3.072× | 3.792× |
| main | original-quad-lzw-compat.tiff | native | 49.3733 | 22.7916 | 10.4221 | 2.166× | 2.187× |
| main | original-quad-lzw-compat.tiff | rgba | 51.5641 | 23.545 | 12.1261 | 2.190× | 1.942× |
| main | webp-lossy-opaque | native | 276.05 | 274.181 | 39.5295 | 1.007× | 6.936× |
| main | webp-lossy-opaque | rgba | 304.028 | 284.869 | 48.4716 | 1.067× | 5.877× |
| main | webp-lossy-opaque | crop | 34.1366 | 33.0645 | 5.69328 | 1.032× | 5.808× |
| main | webp-lossy-texture | native | 1157.18 | 784.922 | 218.92 | 1.474× | 3.585× |
| main | webp-lossy-texture | rgba | 1161.99 | 791.517 | 269.003 | 1.468× | 2.942× |
| main | webp-lossy-texture | crop | 70.8523 | 48.9079 | 15.784 | 1.449× | 3.099× |
| main | webp-lossy-odd | native | 28.3217 | 28.3442 | 4.20417 | 0.999× | 6.742× |
| main | webp-lossy-odd | rgba | 30.4408 | 28.4116 | 6.4878 | 1.071× | 4.379× |
| main | webp-lossy-odd | crop | 28.2312 | 27.4936 | 6.25866 | 1.027× | 4.393× |
| main | webp-lossless-opaque | native | 239.766 | 226.478 | 43.829 | 1.059× | 5.167× |
| main | webp-lossless-opaque | rgba | 261.805 | 239.47 | 53.1394 | 1.093× | 4.506× |
| main | webp-lossless-opaque | crop | 28.9319 | 27.3217 | 6.35263 | 1.059× | 4.301× |
| main | webp-lossless-texture | native | 7852.86 | 321.605 | 168.602 | 24.418× | 1.907× |
| main | webp-lossless-texture | rgba | 7956.97 | 324.97 | 222.083 | 24.485× | 1.463× |
| main | webp-lossless-texture | crop | 486.272 | 19.7554 | 12.6644 | 24.615× | 1.560× |
| main | webp-lossless-odd | native | 16.6723 | 15.2114 | 3.28054 | 1.096× | 4.637× |
| main | webp-lossless-odd | rgba | 18.9077 | 15.5842 | 5.56981 | 1.213× | 2.798× |
| main | webp-lossless-odd | crop | 16.7252 | 14.8049 | 5.37592 | 1.130× | 2.754× |
| main | lerc-float64-tiled | native | 175.788 | 173.549 | 33.7712 | 1.013× | 5.139× |
| main | lerc-uint16-tiled | native | 175.064 | 176.91 | 28.7938 | 0.990× | 6.144× |
| main | lerc-int16-tiled | native | 172.686 | 170.178 | 28.8388 | 1.015× | 5.901× |
| main | lerc-float32-strips | native | 176.268 | 173.737 | 36.1551 | 1.015× | 4.805× |
| layout | layout-rgb-deflate-16 | native | 129.206 | 50.787 | 18.125 | 2.544× | 2.802× |
| layout | layout-rgb-deflate-16 | crop | 15.9814 | 5.6664 | 2.73199 | 2.820× | 2.074× |
| layout | layout-rgb-deflate-32 | native | 80.6241 | 38.37 | 16.8068 | 2.101× | 2.283× |
| layout | layout-rgb-deflate-32 | crop | 19.1226 | 8.49366 | 2.65301 | 2.251× | 3.202× |
| layout | layout-rgb-deflate-64 | native | 76.7643 | 34.8552 | 16.1617 | 2.202× | 2.157× |
| layout | layout-rgb-deflate-64 | crop | 17.9949 | 7.44408 | 2.89215 | 2.417× | 2.574× |
| layout | layout-rgb-deflate-256 | native | 74.0885 | 33.3826 | 15.6421 | 2.219× | 2.134× |
| layout | layout-rgb-deflate-256 | crop | 52.7091 | 18.3534 | 7.21616 | 2.872× | 2.543× |
| defaults | large-strip-none | firstrow | 0.0444892 | 0.0426416 | 0.152582 | 1.043× | 0.279× |
| defaults | large-strip-none | crop | 1.33627 | 1.18931 | 0.990004 | 1.124× | 1.201× |
| defaults | large-strip-lzw | firstrow | 1061.72 | 523.309 | 15.8129 | 2.029× | 33.094× |
| defaults | large-strip-lzw | crop | 1600.34 | 946.523 | 156.785 | 1.691× | 6.037× |
| defaults | large-strip-deflate | firstrow | 326.824 | 104.393 | 0.582505 | 3.131× | 179.214× |
| defaults | large-strip-deflate | crop | 499.427 | 159.556 | 52.6755 | 3.130× | 3.029× |

## Slowdowns above 10% (0)

None in this run.

## Peak RSS growth above 0.5 MiB (0)

None in this run.

RSS is the median of three separate file-backed process samples, including caller buffers. Timing uses fresh handles and warm memory callbacks; input loading, output allocation, hashing and process startup are excluded. Large partial compressed reads retain validation-before-exposure, so their first-row work differs from libtiff. No OJPEG or SGILog/LogLuv timing is included.

Results SHA-256: `036f7d5feab2975f2fca9b81f1ae1c4fcbd02ee5ef0a6511b72f04db562245c7`.

Full-proof receipt SHA-256: `3915ad6114fc6496a44e5eb31b96f28f0ede26db1d7495828618dfa3d5bb6ff8`.
