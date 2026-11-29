# Run optimization measurements

Measured 2026-11-29T18:26:20.357040+00:00 on Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (CPU 0). Each workload used 7 shuffled serial batches of at least 100 ms per implementation.

All 116 recorded before/after comparisons are byte-exact, including JPEG. 114 outputs match libtiff exactly. The maximum absolute channel difference from libtiff is 1.

Baseline/final above one means the final reader is faster. Final/libtiff above one means the final reader is slower than libtiff. Aggregates are geometric means of per-workload ratios.

| Population | Count | Baseline/final | Final/libtiff |
| --- | --- | --- | --- |
| Main decode operations | 95 | 1.100× | 1.955× |
| All decode operations | 106 | 1.115× | 1.943× |
| All workloads | 116 | 1.101× | 1.752× |

## Main suite by operation

| Operation | Count | Baseline/final | Final/libtiff |
| --- | --- | --- | --- |
| crop | 18 | 1.165× | 1.343× |
| firstrow | 3 | 0.980× | 4.176× |
| lookup | 1 | 0.964× | 0.002× |
| lookup-lazy | 1 | 0.976× | 0.003× |
| native | 40 | 1.108× | 2.278× |
| open | 1 | 1.005× | 0.002× |
| open-lazy | 1 | 0.855× | 0.567× |
| rgba | 28 | 1.046× | 2.280× |
| scan | 9 | 1.106× | 1.305× |

## All workloads

Times are median milliseconds per operation.

| Group | Fixture | Task | Baseline ms | Final ms | libtiff ms | Baseline/final | Final/libtiff |
| --- | --- | --- | --- | --- | --- | --- | --- |
| main | gray-none | native | 0.0940013 | 0.0942787 | 0.0773742 | 0.997× | 1.218× |
| main | gray-none | scan | 0.188351 | 0.192898 | 0.108198 | 0.976× | 1.783× |
| main | gray-none | rgba | 1.39943 | 1.37291 | 0.678752 | 1.019× | 2.023× |
| main | rgb-none | native | 0.284559 | 0.283936 | 0.231278 | 1.002× | 1.228× |
| main | rgb-none | rgba | 1.44605 | 1.4916 | 0.965683 | 0.969× | 1.545× |
| main | rgb-none | crop | 0.0445486 | 0.0436903 | 0.117855 | 1.020× | 0.371× |
| main | gray-packbits | native | 1.08118 | 1.07582 | 2.92164 | 1.005× | 0.368× |
| main | gray-packbits | scan | 1.13437 | 1.12218 | 2.94418 | 1.011× | 0.381× |
| main | gray-packbits | rgba | 2.37396 | 2.37255 | 3.55515 | 1.001× | 0.667× |
| main | gray-lzw | native | 1.57155 | 1.56339 | 1.15235 | 1.005× | 1.357× |
| main | gray-lzw | scan | 1.63278 | 1.61349 | 1.16292 | 1.012× | 1.387× |
| main | gray-lzw | rgba | 2.88228 | 2.84715 | 1.74519 | 1.012× | 1.631× |
| main | rgb-lzw | native | 5.63684 | 5.66056 | 3.74123 | 0.996× | 1.513× |
| main | rgb-lzw | rgba | 6.8537 | 6.73439 | 4.44777 | 1.018× | 1.514× |
| main | rgb-lzw | crop | 0.703871 | 0.707632 | 0.533566 | 0.995× | 1.326× |
| main | gray-deflate | native | 0.838977 | 0.830642 | 0.530878 | 1.010× | 1.565× |
| main | gray-deflate | scan | 0.891957 | 0.886232 | 0.624565 | 1.006× | 1.419× |
| main | gray-deflate | rgba | 2.10959 | 2.10158 | 1.09591 | 1.004× | 1.918× |
| main | rgb-deflate | native | 2.29532 | 2.2399 | 1.51526 | 1.025× | 1.478× |
| main | rgb-deflate | rgba | 3.38619 | 3.40465 | 2.16154 | 0.995× | 1.575× |
| main | rgb-deflate | crop | 0.5588 | 0.285343 | 0.205515 | 1.958× | 1.388× |
| main | gray-zstd | native | 0.242294 | 0.230108 | 0.130596 | 1.053× | 1.762× |
| main | gray-zstd | scan | 0.303454 | 0.29423 | 0.153687 | 1.031× | 1.914× |
| main | gray-zstd | rgba | 1.84178 | 1.67054 | 0.74067 | 1.103× | 2.255× |
| main | rgb-zstd | native | 0.498549 | 0.462716 | 0.329266 | 1.077× | 1.405× |
| main | rgb-zstd | rgba | 1.57997 | 1.6701 | 0.956874 | 0.946× | 1.745× |
| main | rgb-zstd | crop | 0.0592784 | 0.0602508 | 0.0663091 | 0.984× | 0.909× |
| main | noise-lzw | native | 7.21811 | 9.14662 | 3.30229 | 0.789× | 2.770× |
| main | noise-deflate | native | 1.01329 | 1.02749 | 0.53027 | 0.986× | 1.938× |
| main | noise-zstd | native | 0.707973 | 0.676051 | 0.193673 | 1.047× | 3.491× |
| main | jpeg-smooth | native | 11.5786 | 11.1334 | 4.12632 | 1.040× | 2.698× |
| main | jpeg-smooth | rgba | 13.8731 | 11.6678 | 4.74588 | 1.189× | 2.459× |
| main | jpeg-texture | native | 70.2881 | 82.7444 | 29.7942 | 0.849× | 2.777× |
| main | jpeg-texture | rgba | 67.0095 | 67.4677 | 30.7573 | 0.993× | 2.194× |
| main | rgb-tiled-lzw | native | 2.86946 | 3.02212 | 3.72742 | 0.949× | 0.811× |
| main | rgb-tiled-lzw | rgba | 4.10175 | 4.09217 | 4.57315 | 1.002× | 0.895× |
| main | rgb-tiled-lzw | crop | 0.1956 | 0.190044 | 0.276788 | 1.029× | 0.687× |
| main | gray16-deflate-p2 | native | 6.3003 | 5.87869 | 5.24767 | 1.072× | 1.120× |
| main | gray16-deflate-p2 | scan | 9.55304 | 6.14055 | 5.3536 | 1.556× | 1.147× |
| main | float32-deflate-p3 | native | 20.2604 | 21.8934 | 8.68753 | 0.925× | 2.520× |
| main | float32-deflate-p3 | scan | 21.5585 | 19.5027 | 8.9205 | 1.105× | 2.186× |
| main | float16-deflate-p3 | native | 8.12537 | 8.19049 | 7.33057 | 0.992× | 1.117× |
| main | float16-deflate-p3 | scan | 11.8042 | 8.37622 | 7.28183 | 1.409× | 1.150× |
| main | complex64-lzw | native | 21.2731 | 21.8327 | 14.7549 | 0.974× | 1.480× |
| main | complex64-lzw | scan | 21.4061 | 21.7619 | 14.6738 | 0.984× | 1.483× |
| main | fax-rle | native | 2.89465 | 2.93808 | 0.687565 | 0.985× | 4.273× |
| main | fax-rle | rgba | 3.46755 | 3.58256 | 0.995671 | 0.968× | 3.598× |
| main | fax-g3 | native | 5.34711 | 2.82161 | 0.72064 | 1.895× | 3.915× |
| main | fax-g3 | rgba | 5.77669 | 3.63555 | 1.0219 | 1.589× | 3.558× |
| main | fax-g4 | native | 2.91352 | 1.72861 | 0.669308 | 1.685× | 2.583× |
| main | fax-g4 | rgba | 4.21614 | 3.19129 | 1.20782 | 1.321× | 2.642× |
| main | webp-lossless | native | 20.6793 | 18.3181 | 6.07588 | 1.129× | 3.015× |
| main | webp-lossless | rgba | 20.0425 | 17.1329 | 5.94162 | 1.170× | 2.884× |
| main | webp-lossless | crop | 1.92628 | 1.95584 | 0.701845 | 0.985× | 2.787× |
| main | webp-lossy | native | 46.2821 | 43.6435 | 8.46549 | 1.060× | 5.155× |
| main | webp-lossy | rgba | 48.0578 | 45.5286 | 9.43511 | 1.056× | 4.825× |
| main | webp-lossy | crop | 5.41017 | 5.00687 | 1.36065 | 1.081× | 3.680× |
| main | lerc-float-plain | native | 13.2925 | 9.70588 | 3.07629 | 1.370× | 3.155× |
| main | lerc-float-deflate | native | 16.23 | 12.9119 | 4.29338 | 1.257× | 3.007× |
| main | lerc-float-zstd | native | 16.1707 | 12.7578 | 4.1035 | 1.268× | 3.109× |
| main | cmyk-deflate | rgba | 12.0488 | 16.772 | 5.67219 | 0.718× | 2.957× |
| main | cmyk-deflate | crop | 0.838165 | 0.470102 | 0.29694 | 1.783× | 1.583× |
| main | lab-deflate | rgba | 64.2119 | 63.2661 | 45.5058 | 1.015× | 1.390× |
| main | lab-deflate | crop | 1.22496 | 0.899652 | 0.776973 | 1.362× | 1.158× |
| main | large-strip-none | firstrow | 0.00315593 | 0.00314728 | 1.48138 | 1.003× | 0.002× |
| main | large-strip-none | crop | 0.0546708 | 0.0566596 | 16.0507 | 0.965× | 0.004× |
| main | large-strip-lzw | firstrow | 49.5745 | 53.8493 | 0.42698 | 0.921× | 126.117× |
| main | large-strip-lzw | crop | 86.2309 | 60.2712 | 13.1243 | 1.431× | 4.592× |
| main | large-strip-deflate | firstrow | 11.8897 | 11.6569 | 0.0429036 | 1.020× | 271.701× |
| main | large-strip-deflate | crop | 19.6074 | 13.0787 | 6.97587 | 1.499× | 1.875× |
| main | many-strips | open | 0.00230137 | 0.00228883 | 1.36669 | 1.005× | 0.002× |
| main | many-strips | lookup | 0.00281753 | 0.00292154 | 1.41182 | 0.964× | 0.002× |
| main | many-strips | open-lazy | 0.0030987 | 0.00362479 | 0.00639309 | 0.855× | 0.567× |
| main | many-strips | lookup-lazy | 0.00320406 | 0.00328189 | 1.15978 | 0.976× | 0.003× |
| main | original-lzw-single-strip.tiff | native | 7.66566 | 7.48258 | 1.52825 | 1.024× | 4.896× |
| main | original-lzw-single-strip.tiff | rgba | 80.2845 | 80.5567 | 13.4772 | 0.997× | 5.977× |
| main | original-testfax4.tiff | native | 14.2708 | 5.80527 | 2.26311 | 2.458× | 2.565× |
| main | original-testfax4.tiff | rgba | 27.6551 | 18.9811 | 6.71284 | 1.457× | 2.828× |
| main | original-quad-lzw-compat.tiff | native | 1.43298 | 1.4735 | 1.74289 | 0.973× | 0.845× |
| main | original-quad-lzw-compat.tiff | rgba | 1.66401 | 1.6816 | 2.09294 | 0.990× | 0.803× |
| main | webp-lossy-opaque | native | 34.8985 | 32.5855 | 4.4685 | 1.071× | 7.292× |
| main | webp-lossy-opaque | rgba | 35.2733 | 32.3468 | 5.09194 | 1.090× | 6.353× |
| main | webp-lossy-opaque | crop | 4.44588 | 4.05031 | 0.564121 | 1.098× | 7.180× |
| main | webp-lossy-texture | native | 139.645 | 131.072 | 50.875 | 1.065× | 2.576× |
| main | webp-lossy-texture | rgba | 140.256 | 138.452 | 52.9518 | 1.013× | 2.615× |
| main | webp-lossy-texture | crop | 10.6784 | 9.27026 | 3.50318 | 1.152× | 2.646× |
| main | webp-lossy-odd | native | 3.07709 | 2.85077 | 0.560604 | 1.079× | 5.085× |
| main | webp-lossy-odd | rgba | 3.67266 | 4.19913 | 0.682446 | 0.875× | 6.153× |
| main | webp-lossy-odd | crop | 3.46808 | 3.24703 | 0.735472 | 1.068× | 4.415× |
| main | webp-lossless-opaque | native | 15.2058 | 14.4928 | 3.671 | 1.049× | 3.948× |
| main | webp-lossless-opaque | rgba | 16.9503 | 16.1161 | 4.5286 | 1.052× | 3.559× |
| main | webp-lossless-opaque | crop | 1.90658 | 1.82064 | 0.59369 | 1.047× | 3.067× |
| main | webp-lossless-texture | native | 40.2199 | 39.4416 | 21.7608 | 1.020× | 1.813× |
| main | webp-lossless-texture | rgba | 44.6886 | 43.9907 | 24.728 | 1.016× | 1.779× |
| main | webp-lossless-texture | crop | 2.46393 | 2.44948 | 1.42004 | 1.006× | 1.725× |
| main | webp-lossless-odd | native | 0.945668 | 0.912369 | 0.269325 | 1.036× | 3.388× |
| main | webp-lossless-odd | rgba | 1.10651 | 1.05713 | 0.50574 | 1.047× | 2.090× |
| main | webp-lossless-odd | crop | 0.972703 | 0.949565 | 0.504981 | 1.024× | 1.880× |
| main | lerc-float64-tiled | native | 13.3362 | 9.88959 | 3.28107 | 1.349× | 3.014× |
| main | lerc-uint16-tiled | native | 16.3752 | 13.3794 | 3.30139 | 1.224× | 4.053× |
| main | lerc-int16-tiled | native | 15.4903 | 12.6704 | 3.32549 | 1.223× | 3.810× |
| main | lerc-float32-strips | native | 11.7936 | 8.25648 | 3.22297 | 1.428× | 2.562× |
| layout | layout-rgb-deflate-16 | native | 3.42107 | 3.44343 | 1.92857 | 0.994× | 1.785× |
| layout | layout-rgb-deflate-16 | crop | 0.429939 | 0.421071 | 0.245222 | 1.021× | 1.717× |
| layout | layout-rgb-deflate-32 | native | 3.18511 | 2.99469 | 1.67083 | 1.064× | 1.792× |
| layout | layout-rgb-deflate-32 | crop | 0.666964 | 0.401634 | 0.224685 | 1.661× | 1.788× |
| layout | layout-rgb-deflate-64 | native | 2.33021 | 2.28683 | 1.54062 | 1.019× | 1.484× |
| layout | layout-rgb-deflate-64 | crop | 0.581864 | 0.29161 | 0.207499 | 1.995× | 1.405× |
| layout | layout-rgb-deflate-256 | native | 2.1082 | 2.09314 | 1.45818 | 1.007× | 1.435× |
| layout | layout-rgb-deflate-256 | crop | 1.56977 | 0.920932 | 0.492359 | 1.705× | 1.870× |
| defaults | large-strip-none | firstrow | 0.00320534 | 0.00332822 | 0.00871682 | 0.963× | 0.382× |
| defaults | large-strip-none | crop | 0.0522724 | 0.0570112 | 0.032307 | 0.917× | 1.765× |
| defaults | large-strip-lzw | firstrow | 50.2704 | 53.9799 | 0.443238 | 0.931× | 121.785× |
| defaults | large-strip-lzw | crop | 85.2106 | 60.4864 | 14.099 | 1.409× | 4.290× |
| defaults | large-strip-deflate | firstrow | 9.52034 | 9.25636 | 0.0372127 | 1.029× | 248.742× |
| defaults | large-strip-deflate | crop | 14.8586 | 9.70841 | 5.07 | 1.530× | 1.915× |

## Slowdowns above 10% (5)

| Group | Fixture | Task | Final/baseline |
| --- | --- | --- | --- |
| main | noise-lzw | native | 1.267× |
| main | jpeg-texture | native | 1.177× |
| main | cmyk-deflate | rgba | 1.392× |
| main | many-strips | open-lazy | 1.170× |
| main | webp-lossy-odd | rgba | 1.143× |

## Peak RSS growth above 0.5 MiB (0)

None in this run.

RSS is the median of three separate file-backed process samples, including caller buffers. Timing uses fresh handles and warm memory callbacks. Input loading, caller output allocation, hashing and process startup are outside the timer. Large partial compressed reads retain validation-before-exposure, so their first-row work differs from libtiff. No OJPEG or SGILog/LogLuv timing is included.

The results SHA-256 is `b471e50d29dbed81c22c597a7aaa425a5763b65a967683a54d04ddbeb2a3c342`.

The full-proof receipt SHA-256 is `86e07b467d3650860fd1b06b08b70dc1835eea86275b66e2e88716ddc25d99bc`.
