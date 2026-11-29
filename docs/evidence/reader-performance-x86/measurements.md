# Reader benchmark on x86-64

Measured 2026-11-29T11:21:26.906961+00:00 on Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (CPU 0). Each workload used 7 shuffled serial batches of at least 100 ms per implementation.

All 116 recorded before/after comparisons are byte-exact, including JPEG. 114 outputs match libtiff exactly. 2 JPEG outputs have a maximum channel error of 1.

Baseline/final above one means the final reader is faster. Final/libtiff above one means the final reader is slower than libtiff. Aggregates are geometric means of per-workload ratios.

| Population | Count | Baseline/final | Final/libtiff |
| --- | --- | --- | --- |
| Main decode operations | 95 | 1.180× | 2.157× |
| All decode operations | 106 | 1.198× | 2.172× |
| All workloads | 116 | 1.189× | 1.931× |

## Main suite by operation

| Operation | Count | Baseline/final | Final/libtiff |
| --- | --- | --- | --- |
| crop | 18 | 1.159× | 1.574× |
| firstrow | 3 | 1.169× | 3.893× |
| lookup | 1 | 1.001× | 0.002× |
| lookup-lazy | 1 | 0.993× | 0.003× |
| native | 40 | 1.183× | 2.547× |
| open | 1 | 0.991× | 0.002× |
| open-lazy | 1 | 0.973× | 0.479× |
| rgba | 28 | 1.146× | 2.358× |
| scan | 9 | 1.316× | 1.466× |

## All workloads

Times are median milliseconds per operation.

| Group | Fixture | Task | Baseline ms | Final ms | libtiff ms | Baseline/final | Final/libtiff |
| --- | --- | --- | --- | --- | --- | --- | --- |
| main | gray-none | native | 0.114325 | 0.101066 | 0.0816385 | 1.131× | 1.238× |
| main | gray-none | scan | 0.265885 | 0.189514 | 0.101459 | 1.403× | 1.868× |
| main | gray-none | rgba | 1.61873 | 1.45569 | 0.69695 | 1.112× | 2.089× |
| main | rgb-none | native | 0.368065 | 0.307912 | 0.260086 | 1.195× | 1.184× |
| main | rgb-none | rgba | 2.38051 | 1.54652 | 1.0329 | 1.539× | 1.497× |
| main | rgb-none | crop | 0.059273 | 0.0466746 | 0.130323 | 1.270× | 0.358× |
| main | gray-packbits | native | 2.02462 | 1.13734 | 3.08456 | 1.780× | 0.369× |
| main | gray-packbits | scan | 1.91131 | 1.1976 | 3.06206 | 1.596× | 0.391× |
| main | gray-packbits | rgba | 3.59934 | 2.80952 | 3.74358 | 1.281× | 0.750× |
| main | gray-lzw | native | 2.46213 | 1.63954 | 1.22727 | 1.502× | 1.336× |
| main | gray-lzw | scan | 2.31883 | 1.70302 | 1.22999 | 1.362× | 1.385× |
| main | gray-lzw | rgba | 3.56863 | 3.05516 | 1.86927 | 1.168× | 1.634× |
| main | rgb-lzw | native | 7.73258 | 5.78659 | 3.90721 | 1.336× | 1.481× |
| main | rgb-lzw | rgba | 9.71512 | 7.24742 | 4.71882 | 1.340× | 1.536× |
| main | rgb-lzw | crop | 0.999193 | 0.744193 | 0.574302 | 1.343× | 1.296× |
| main | gray-deflate | native | 1.3501 | 0.857078 | 0.557909 | 1.575× | 1.536× |
| main | gray-deflate | scan | 1.50063 | 0.922985 | 0.629799 | 1.626× | 1.466× |
| main | gray-deflate | rgba | 2.7482 | 2.47666 | 1.226 | 1.110× | 2.020× |
| main | rgb-deflate | native | 3.84268 | 2.56101 | 1.74091 | 1.500× | 1.471× |
| main | rgb-deflate | rgba | 5.24586 | 3.62266 | 2.28276 | 1.448× | 1.587× |
| main | rgb-deflate | crop | 0.878593 | 0.597109 | 0.230728 | 1.471× | 2.588× |
| main | gray-zstd | native | 0.294403 | 0.231701 | 0.134392 | 1.271× | 1.724× |
| main | gray-zstd | scan | 0.406526 | 0.289879 | 0.148748 | 1.402× | 1.949× |
| main | gray-zstd | rgba | 1.64299 | 1.58629 | 0.725763 | 1.036× | 2.186× |
| main | rgb-zstd | native | 1.94747 | 0.46439 | 0.320913 | 4.194× | 1.447× |
| main | rgb-zstd | rgba | 2.3583 | 1.6462 | 0.990068 | 1.433× | 1.663× |
| main | rgb-zstd | crop | 0.0786167 | 0.0604867 | 0.0669888 | 1.300× | 0.903× |
| main | noise-lzw | native | 10.0002 | 7.33389 | 3.04522 | 1.364× | 2.408× |
| main | noise-deflate | native | 1.32089 | 0.964067 | 0.507859 | 1.370× | 1.898× |
| main | noise-zstd | native | 0.747565 | 0.653808 | 0.144785 | 1.143× | 4.516× |
| main | jpeg-smooth | native | 14.4914 | 11.3342 | 3.9145 | 1.279× | 2.895× |
| main | jpeg-smooth | rgba | 16.7492 | 12.3655 | 4.72606 | 1.355× | 2.616× |
| main | jpeg-texture | native | 73.4199 | 72.0112 | 32.375 | 1.020× | 2.224× |
| main | jpeg-texture | rgba | 68.7693 | 68.2519 | 31.9433 | 1.008× | 2.137× |
| main | rgb-tiled-lzw | native | 3.75836 | 2.90193 | 3.83374 | 1.295× | 0.757× |
| main | rgb-tiled-lzw | rgba | 5.71917 | 4.28144 | 4.59055 | 1.336× | 0.933× |
| main | rgb-tiled-lzw | crop | 0.250435 | 0.192762 | 0.27452 | 1.299× | 0.702× |
| main | gray16-deflate-p2 | native | 6.34063 | 6.06761 | 5.35613 | 1.045× | 1.133× |
| main | gray16-deflate-p2 | scan | 10.4187 | 9.69512 | 5.40039 | 1.075× | 1.795× |
| main | float32-deflate-p3 | native | 21.9749 | 20.4571 | 9.01725 | 1.074× | 2.269× |
| main | float32-deflate-p3 | scan | 24.1303 | 21.6338 | 9.32484 | 1.115× | 2.320× |
| main | float16-deflate-p3 | native | 9.00574 | 8.21653 | 6.8266 | 1.096× | 1.204× |
| main | float16-deflate-p3 | scan | 12.703 | 11.571 | 7.00372 | 1.098× | 1.652× |
| main | complex64-lzw | native | 28.5862 | 21.6107 | 14.2397 | 1.323× | 1.518× |
| main | complex64-lzw | scan | 29.3139 | 22.6354 | 14.3757 | 1.295× | 1.575× |
| main | fax-rle | native | 2.9084 | 2.76728 | 0.65601 | 1.051× | 4.218× |
| main | fax-rle | rgba | 3.77858 | 3.75247 | 1.04041 | 1.007× | 3.607× |
| main | fax-g3 | native | 5.45195 | 5.35502 | 0.709607 | 1.018× | 7.546× |
| main | fax-g3 | rgba | 6.11816 | 5.92699 | 1.05817 | 1.032× | 5.601× |
| main | fax-g4 | native | 2.69561 | 2.60295 | 0.629656 | 1.036× | 4.134× |
| main | fax-g4 | rgba | 3.345 | 3.36997 | 1.02487 | 0.993× | 3.288× |
| main | webp-lossless | native | 16.4572 | 15.2228 | 4.03574 | 1.081× | 3.772× |
| main | webp-lossless | rgba | 18.9181 | 17.6438 | 5.68401 | 1.072× | 3.104× |
| main | webp-lossless | crop | 1.99953 | 1.87144 | 0.662739 | 1.068× | 2.824× |
| main | webp-lossy | native | 46.9522 | 46.0504 | 8.3302 | 1.020× | 5.528× |
| main | webp-lossy | rgba | 49.6351 | 50.1433 | 9.67652 | 0.990× | 5.182× |
| main | webp-lossy | crop | 5.76943 | 5.59465 | 1.40268 | 1.031× | 3.989× |
| main | lerc-float-plain | native | 13.9991 | 13.6899 | 3.18892 | 1.023× | 4.293× |
| main | lerc-float-deflate | native | 19.0663 | 16.9297 | 4.46217 | 1.126× | 3.794× |
| main | lerc-float-zstd | native | 16.8286 | 16.7162 | 4.04182 | 1.007× | 4.136× |
| main | cmyk-deflate | rgba | 11.1135 | 9.67541 | 4.18336 | 1.149× | 2.313× |
| main | cmyk-deflate | crop | 1.20504 | 0.882077 | 0.304879 | 1.366× | 2.893× |
| main | lab-deflate | rgba | 45.9806 | 44.7367 | 33.0278 | 1.028× | 1.355× |
| main | lab-deflate | crop | 1.52025 | 1.22457 | 0.768125 | 1.241× | 1.594× |
| main | large-strip-none | firstrow | 0.00317527 | 0.00318476 | 1.52575 | 0.997× | 0.002× |
| main | large-strip-none | crop | 0.0508816 | 0.0510094 | 16.793 | 0.997× | 0.003× |
| main | large-strip-lzw | firstrow | 54.9427 | 51.8099 | 0.448821 | 1.060× | 115.436× |
| main | large-strip-lzw | crop | 90.0584 | 86.8689 | 13.6175 | 1.037× | 6.379× |
| main | large-strip-deflate | firstrow | 14.778 | 9.77377 | 0.0399122 | 1.512× | 244.882× |
| main | large-strip-deflate | crop | 26.2089 | 15.0304 | 5.32075 | 1.744× | 2.825× |
| main | many-strips | open | 0.00228909 | 0.00231089 | 1.41752 | 0.991× | 0.002× |
| main | many-strips | lookup | 0.00289294 | 0.00288932 | 1.42145 | 1.001× | 0.002× |
| main | many-strips | open-lazy | 0.00226615 | 0.00233021 | 0.00486978 | 0.973× | 0.479× |
| main | many-strips | lookup-lazy | 0.00287557 | 0.00289499 | 1.05475 | 0.993× | 0.003× |
| main | original-lzw-single-strip.tiff | native | 7.85322 | 7.76723 | 1.50496 | 1.011× | 5.161× |
| main | original-lzw-single-strip.tiff | rgba | 92.9221 | 83.9249 | 14.2907 | 1.107× | 5.873× |
| main | original-testfax4.tiff | native | 15.1422 | 14.9445 | 2.33886 | 1.013× | 6.390× |
| main | original-testfax4.tiff | rgba | 27.442 | 22.7521 | 6.69682 | 1.206× | 3.397× |
| main | original-quad-lzw-compat.tiff | native | 1.96221 | 1.4612 | 1.78188 | 1.343× | 0.820× |
| main | original-quad-lzw-compat.tiff | rgba | 2.3008 | 1.69252 | 1.92938 | 1.359× | 0.877× |
| main | webp-lossy-opaque | native | 34.7766 | 36.5534 | 4.58554 | 0.951× | 7.971× |
| main | webp-lossy-opaque | rgba | 37.5412 | 37.6677 | 5.46218 | 0.997× | 6.896× |
| main | webp-lossy-opaque | crop | 4.51764 | 4.53652 | 0.579179 | 0.996× | 7.833× |
| main | webp-lossy-texture | native | 155.386 | 140.965 | 54.878 | 1.102× | 2.569× |
| main | webp-lossy-texture | rgba | 144.187 | 144.308 | 55.2015 | 0.999× | 2.614× |
| main | webp-lossy-texture | crop | 8.87106 | 8.83242 | 3.25856 | 1.004× | 2.711× |
| main | webp-lossy-odd | native | 3.22812 | 3.14462 | 0.57096 | 1.027× | 5.508× |
| main | webp-lossy-odd | rgba | 4.23665 | 3.71831 | 0.698514 | 1.139× | 5.323× |
| main | webp-lossy-odd | crop | 3.60912 | 3.5435 | 0.769884 | 1.019× | 4.603× |
| main | webp-lossless-opaque | native | 17.8614 | 16.7191 | 4.02242 | 1.068× | 4.156× |
| main | webp-lossless-opaque | rgba | 18.4059 | 16.6024 | 4.76204 | 1.109× | 3.486× |
| main | webp-lossless-opaque | crop | 2.02791 | 1.94365 | 0.63386 | 1.043× | 3.066× |
| main | webp-lossless-texture | native | 41.8854 | 42.2538 | 22.298 | 0.991× | 1.895× |
| main | webp-lossless-texture | rgba | 44.9191 | 43.1537 | 24.3816 | 1.041× | 1.770× |
| main | webp-lossless-texture | crop | 3.90909 | 4.92017 | 2.27053 | 0.795× | 2.167× |
| main | webp-lossless-odd | native | 1.01264 | 0.964543 | 0.273955 | 1.050× | 3.521× |
| main | webp-lossless-odd | rgba | 1.26245 | 1.26778 | 0.581815 | 0.996× | 2.179× |
| main | webp-lossless-odd | crop | 1.80833 | 1.52286 | 0.60768 | 1.187× | 2.506× |
| main | lerc-float64-tiled | native | 14.7085 | 14.3957 | 3.28524 | 1.022× | 4.382× |
| main | lerc-uint16-tiled | native | 17.3437 | 16.674 | 3.40609 | 1.040× | 4.895× |
| main | lerc-int16-tiled | native | 16.2574 | 17.0027 | 3.61502 | 0.956× | 4.703× |
| main | lerc-float32-strips | native | 12.2009 | 12.2579 | 3.13785 | 0.995× | 3.906× |
| layout | layout-rgb-deflate-16 | native | 4.95933 | 3.50945 | 1.96462 | 1.413× | 1.786× |
| layout | layout-rgb-deflate-16 | crop | 0.586196 | 0.4321 | 0.249861 | 1.357× | 1.729× |
| layout | layout-rgb-deflate-32 | native | 4.16175 | 2.9573 | 1.67751 | 1.407× | 1.763× |
| layout | layout-rgb-deflate-32 | crop | 0.97421 | 0.678106 | 0.224032 | 1.437× | 3.027× |
| layout | layout-rgb-deflate-64 | native | 3.47768 | 2.33789 | 1.57694 | 1.488× | 1.483× |
| layout | layout-rgb-deflate-64 | crop | 0.855973 | 0.587206 | 0.214434 | 1.458× | 2.738× |
| layout | layout-rgb-deflate-256 | native | 3.34147 | 2.29085 | 1.51754 | 1.459× | 1.510× |
| layout | layout-rgb-deflate-256 | crop | 2.42717 | 1.57979 | 0.511965 | 1.536× | 3.086× |
| defaults | large-strip-none | firstrow | 0.00321892 | 0.00324667 | 0.00890186 | 0.991× | 0.365× |
| defaults | large-strip-none | crop | 0.0530232 | 0.0531366 | 0.0327729 | 0.998× | 1.621× |
| defaults | large-strip-lzw | firstrow | 53.3295 | 50.2595 | 0.439295 | 1.061× | 114.409× |
| defaults | large-strip-lzw | crop | 88.9201 | 86.6188 | 13.3284 | 1.027× | 6.499× |
| defaults | large-strip-deflate | firstrow | 14.6111 | 9.49658 | 0.0365267 | 1.539× | 259.990× |
| defaults | large-strip-deflate | crop | 24.2419 | 15.0905 | 5.17385 | 1.606× | 2.917× |

## Slowdowns above 10% (1)

| Group | Fixture | Task | Final/baseline |
| --- | --- | --- | --- |
| main | webp-lossless-texture | crop | 1.259× |

## Peak RSS growth above 0.5 MiB (0)

None in this run.

RSS is the median of three separate file-backed process samples, including caller buffers. Timing uses fresh handles and warm memory callbacks. Input loading, output allocation, hashing and process startup are excluded. Large partial compressed reads retain validation-before-exposure, so their first-row work differs from libtiff. OJPEG and SGILog/LogLuv have correctness coverage only in this run.

Results SHA-256 `516aa4e1b93c4de64b57d7b343c7755c50095071f5c82b44a0bff65cf0f28703`.

Full-proof receipt SHA-256 `e733dee4cc67043829d521dc9d78bed2ecdb71711d378d6995c3e621b175c958`.
