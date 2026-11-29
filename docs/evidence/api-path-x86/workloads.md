# All 116 measured reader workloads

Times are median milliseconds for the same fresh-handle C client. The ratio is verified time divided by C time. Rows are sorted by that ratio within each API. CPU columns show the two largest flat self-sample shares for each implementation, measured in separate runs. Function names are shortened here. [Methods and direct call timings](../../api-call-performance.md) · [CSV with quartiles, full function names and callback counts](workloads.csv) · [All sampled functions and instruction offsets](profiles.json.gz)

The main and layout groups disable strip chopping. The defaults group uses the libraries’ usual strip-chopping settings. Crops request a centered region up to 128×128 through Begin/Get/End. Native rows visit all segments in the first directory. Open and lookup rows include client open, width and height getters, and close. Lookup also reads the final strip or tile offset.

## TIFFReadScanline

C had the lower median on 12 of 15 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| large-strip-deflate | row 0 | main | 0.0374 | 9.432 | 252.10× | brk 30%, libc.so.6 unresolved 16% | native_stream::Inflater::pull 88%, memcpy/memmove 10% |
| large-strip-deflate | row 0 | defaults | 0.0376 | 9.368 | 248.83× | brk 33%, libc.so.6 unresolved 14% | native_stream::Inflater::pull 87%, memcpy/memmove 12% |
| large-strip-lzw | row 0 | main | 0.421 | 53.21 | 126.37× | memcpy/memmove 97%, LZWDecode 2% | stream::Stream::pull 97%, memcpy/memmove 2% |
| large-strip-lzw | row 0 | defaults | 0.453 | 52.04 | 114.91× | memcpy/memmove 94%, libc.so.6 unresolved 1% | stream::Stream::pull 99%, memcpy/memmove 1% |
| float32-deflate-p3 | all rows | main | 8.945 | 18.62 | 2.08× | fpAcc 52%, inflate_fast 27% | Handle::transform_native 54%, native_stream::Inflater::pull 26% |
| gray-zstd | all rows | main | 0.142 | 0.294 | 2.07× | ZSTD_decompressSequences_bmi2.constprop.0 40%, memcpy/memmove 21% | zstd_sequence_token::read 16%, memcpy/memmove 16% |
| gray-none | all rows | main | 0.0936 | 0.184 | 1.97× | memcpy/memmove 87%, TIFFReadScanline 3% | memcpy/memmove 30%, Handle::prepare_range 23% |
| complex64-lzw | all rows | main | 14.83 | 23.88 | 1.61× | LZWDecode 98%, memcpy/memmove 1% | lz_decode_once 68%, memcpy/memmove 28% |
| gray-deflate | all rows | main | 0.598 | 0.891 | 1.49× | adler32_z 63%, inflate_fast 13% | deflate::process 64%, memcpy/memmove 11% |
| gray-lzw | all rows | main | 1.204 | 1.682 | 1.40× | LZWDecode 94%, memset 2% | lz_decode_once 66%, memcpy/memmove 26% |
| float16-deflate-p3 | all rows | main | 6.791 | 8.372 | 1.23× | fpAcc 57%, inflate_fast 28% | Handle::transform_native 57%, native_stream::Inflater::pull 36% |
| gray16-deflate-p2 | all rows | main | 5.141 | 6.027 | 1.17× | horAcc16 47%, inflate_fast 35% | native_stream::Inflater::pull 58%, Handle::transform_native 31% |
| gray-packbits | all rows | main | 2.951 | 1.163 | 0.39× | PackBitsDecode 98%, memcpy/memmove 0% | native::decode 90%, vt_info 2% |
| large-strip-none | row 0 | defaults | 0.00859 | 0.00316 | 0.37× | allocChoppedUpStripArrays 34%, libc.so.6 unresolved 16% | directory::raw_metadata 16%, directory::assemble 13% |
| large-strip-none | row 0 | main | 1.549 | 0.00303 | 0.0020× | memcpy/memmove 99%, libc.so.6 unresolved 0% | directory::raw_metadata 17%, storage::Source::read 15% |

## TIFFReadEncodedStrip

C had the lower median on 33 of 35 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| webp-lossy-opaque | all segments | main | 4.317 | 31.55 | 7.31× | GetCoeffsFast 19%, TransformDC_C 19% | vp8_filter_plane::filter 34%, native_vp8::render_rgba 16% |
| webp-lossy-odd | all segments | main | 0.539 | 2.837 | 5.26× | DispatchAlpha_SSE2 18%, VP8LColorIndexInverseTransformAlpha 11% | vp8_filter_plane::filter 34%, webp_inverse::inverse 11% |
| webp-lossy | all segments | main | 8.186 | 42.04 | 5.14× | PredictorAdd12_SSE2 17%, DispatchAlpha_SSE2 17% | vp8_filter_plane::filter 29%, webp_inverse::inverse 15% |
| original-lzw-single-strip.tiff | all segments | main | 1.475 | 7.298 | 4.95× | LZWDecode 93%, memset 4% | stream::Stream::pull 91%, memcpy/memmove 7% |
| noise-zstd | all segments | main | 0.149 | 0.667 | 4.47× | memcpy/memmove 74%, ZSTD_createDStream 12% | memset 49%, brk 25% |
| fax-g3 | all segments | main | 0.682 | 2.926 | 4.29× | Fax3Decode1D 60%, _TIFFFax3fillruns 36% | fax_bits::length 57%, fax::process 19% |
| fax-rle | all segments | main | 0.639 | 2.657 | 4.16× | Fax3DecodeRLE 63%, _TIFFFax3fillruns 34% | fax_bits::length 66%, fax::process 13% |
| webp-lossless-opaque | all segments | main | 3.615 | 14.37 | 3.97× | PredictorAdd12_SSE2 61%, DecodeImageData 15% | webp_inverse::inverse 32%, webp_pixels::decode 29% |
| webp-lossless | all segments | main | 3.857 | 14.11 | 3.66× | PredictorAdd12_SSE2 58%, DecodeImageData 18% | webp_inverse::inverse 31%, webp_pixels::decode 31% |
| webp-lossless-odd | all segments | main | 0.265 | 0.913 | 3.45× | PredictorAdd12_SSE2 52%, DecodeImageData 28% | webp_pixels::decode 37%, webp_inverse::inverse 28% |
| jpeg-smooth | all segments | main | 3.728 | 11.61 | 3.11× | jpeg_idct_islow 51%, null_convert 21% | jpeg::JpegSegment::render 27%, memcpy/memmove 21% |
| lerc-float32-strips | all segments | main | 3.186 | 8.739 | 2.74× | BitStuffer2::BitUnStuff 36%, Lerc2::ReadTile 33% | lerc_image::decode_tiles 66%, lerc_checksum::compute 8% |
| original-testfax4.tiff | all segments | main | 2.302 | 6.260 | 2.72× | Fax4Decode 50%, _TIFFFax3fillruns 43% | fax::process 38%, decoder::pack_bilevel 25% |
| fax-g4 | all segments | main | 0.606 | 1.527 | 2.52× | Fax4Decode 55%, _TIFFFax3fillruns 41% | fax_row::row 36%, fax::process 35% |
| jpeg-texture | all segments | main | 28.81 | 69.78 | 2.42× | decode_mcu 73%, jpeg_idct_islow 20% | jpeg_block::block 71%, jpeg_transform::idct 11% |
| noise-lzw | all segments | main | 3.170 | 7.093 | 2.24× | LZWDecode 96%, memcpy/memmove 2% | lz_decode_once 91%, memcpy/memmove 5% |
| float32-deflate-p3 | all segments | main | 8.876 | 19.42 | 2.19× | fpAcc 55%, inflate_fast 26% | Handle::transform_native 51%, native_stream::Inflater::pull 27% |
| noise-deflate | all segments | main | 0.475 | 0.897 | 1.89× | adler32_z 79%, memcpy/memmove 17% | native_stream::Inflater::pull 44%, memcpy/memmove 34% |
| gray-zstd | all segments | main | 0.126 | 0.226 | 1.79× | ZSTD_decompressSequences_bmi2.constprop.0 41%, memcpy/memmove 31% | zstd_sequence_token::read 27%, memcpy/memmove 25% |
| layout-rgb-deflate-32 | all segments | layout | 1.640 | 2.901 | 1.77× | adler32_z 72%, inflate_fast 21% | native_stream::Inflater::pull 64%, memcpy/memmove 16% |
| layout-rgb-deflate-16 | all segments | layout | 2.072 | 3.377 | 1.63× | adler32_z 63%, inflate_fast 25% | deflate::process 71%, memcpy/memmove 10% |
| complex64-lzw | all segments | main | 13.38 | 20.94 | 1.56× | LZWDecode 98%, memcpy/memmove 1% | lz_decode_once 63%, memcpy/memmove 34% |
| rgb-lzw | all segments | main | 3.723 | 5.648 | 1.52× | LZWDecode 98%, memcpy/memmove 2% | lz_decode_once 67%, memcpy/memmove 30% |
| gray-deflate | all segments | main | 0.539 | 0.813 | 1.51× | adler32_z 69%, inflate_fast 21% | deflate::process 70%, memcpy/memmove 13% |
| layout-rgb-deflate-256 | all segments | layout | 1.457 | 2.181 | 1.50× | adler32_z 79%, inflate_fast 18% | native_stream::Inflater::pull 74%, memcpy/memmove 19% |
| rgb-deflate | all segments | main | 1.530 | 2.271 | 1.48× | adler32_z 75%, inflate_fast 20% | native_stream::Inflater::pull 78%, memcpy/memmove 11% |
| layout-rgb-deflate-64 | all segments | layout | 1.528 | 2.255 | 1.48× | adler32_z 70%, inflate_fast 25% | native_stream::Inflater::pull 76%, memcpy/memmove 17% |
| rgb-zstd | all segments | main | 0.308 | 0.449 | 1.46× | ZSTD_decompressSequences_bmi2.constprop.0 45%, memcpy/memmove 40% | memcpy/memmove 53%, memset 17% |
| gray-lzw | all segments | main | 1.200 | 1.568 | 1.31× | LZWDecode 92%, reference unresolved 2% | lz_decode_once 69%, memcpy/memmove 28% |
| rgb-none | all segments | main | 0.228 | 0.277 | 1.22× | memcpy/memmove 96%, TIFFFindField 1% | memcpy/memmove 94%, directory::raw_metadata 1% |
| gray-none | all segments | main | 0.0784 | 0.0940 | 1.20× | memcpy/memmove 91%, TIFFFindField 2% | memcpy/memmove 87%, directory::Striles::get 1% |
| gray16-deflate-p2 | all segments | main | 5.215 | 6.025 | 1.16× | inflate_fast 42%, horAcc16 40% | native_stream::Inflater::pull 61%, Handle::transform_native 33% |
| float16-deflate-p3 | all segments | main | 7.006 | 8.094 | 1.16× | fpAcc 55%, inflate_fast 33% | Handle::transform_native 57%, native_stream::Inflater::pull 37% |
| original-quad-lzw-compat.tiff | all segments | main | 1.716 | 1.430 | 0.83× | LZWDecodeCompat 93%, memset 4% | lz_decode_once 80%, memcpy/memmove 16% |
| gray-packbits | all segments | main | 2.916 | 1.075 | 0.37× | PackBitsDecode 98%, memcpy/memmove 0% | native::decode 93%, memcpy/memmove 6% |

## TIFFReadEncodedTile

C had the lower median on 8 of 9 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| lerc-uint16-tiled | all segments | main | 3.285 | 13.44 | 4.09× | Lerc2::ReadTile 39%, BitStuffer2::BitUnStuff 37% | lerc_image::decode_tiles 70%, memset 6% |
| lerc-int16-tiled | all segments | main | 3.372 | 12.91 | 3.83× | Lerc2::ReadTile 42%, BitStuffer2::BitUnStuff 35% | lerc_image::decode_tiles 71%, lerc_bits::decode_into 7% |
| lerc-float64-tiled | all segments | main | 3.311 | 10.30 | 3.11× | BitStuffer2::BitUnStuff 35%, Lerc2::ReadTile 28% | lerc_image::decode_tiles 46%, memset 25% |
| lerc-float-zstd | all segments | main | 4.138 | 12.86 | 3.11× | Lerc2::ReadTile 28%, BitStuffer2::BitUnStuff 23% | lerc_image::decode_tiles 44%, memset 15% |
| lerc-float-plain | all segments | main | 3.056 | 9.479 | 3.10× | Lerc2::ReadTile 34%, BitStuffer2::BitUnStuff 33% | lerc_image::decode_tiles 56%, memset 10% |
| lerc-float-deflate | all segments | main | 4.264 | 12.74 | 2.99× | BitStuffer2::BitUnStuff 28%, Lerc2::ReadTile 24% | lerc_image::decode_tiles 42%, deflate::process 14% |
| webp-lossy-texture | all segments | main | 53.10 | 135.78 | 2.56× | GetCoeffsFast 49%, GetLargeValue 26% | vp8_tree::decode 52%, vp8_coeff::decode 23% |
| webp-lossless-texture | all segments | main | 20.99 | 39.50 | 1.88× | DecodeImageData 83%, VP8LDoFillBitWindow 6% | webp_token::read_token 74%, webp_pixels::decode 11% |
| rgb-tiled-lzw | all segments | main | 3.817 | 2.879 | 0.75× | LZWDecode 99%, memcpy/memmove 0% | lz_decode_once 63%, memcpy/memmove 34% |

## TIFFReadRGBAImageOriented

C had the lower median on 25 of 28 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| webp-lossy-opaque | full image | main | 5.019 | 32.29 | 6.43× | TransformDC_C 13%, GetCoeffsFast 13% | vp8_filter_plane::filter 38%, native_vp8::render_rgba 10% |
| original-lzw-single-strip.tiff | full image | main | 14.67 | 82.63 | 5.63× | put1bitbwtile 81%, benchmark main 9% | memset 48%, memcpy/memmove 23% |
| webp-lossy-odd | full image | main | 0.633 | 3.324 | 5.25× | DispatchAlpha_SSE2 19%, putRGBUAcontig8bittile 17% | vp8_filter_plane::filter 27%, alloc::vec::Vec<[u8; 4]>::resize 12% |
| webp-lossy | full image | main | 9.721 | 46.92 | 4.83× | PredictorAdd12_SSE2 17%, putRGBUAcontig8bittile 16% | vp8_filter_plane::filter 29%, webp_inverse::inverse 11% |
| fax-rle | full image | main | 1.015 | 3.843 | 3.79× | put1bitbwtile 37%, Fax3DecodeRLE 37% | fax_bits::length 46%, fax::process 12% |
| webp-lossless-opaque | full image | main | 4.741 | 16.28 | 3.43× | PredictorAdd12_SSE2 58%, DecodeImageData 16% | webp_inverse::inverse 25%, webp_spans::colors 24% |
| original-testfax4.tiff | full image | main | 6.519 | 21.69 | 3.33× | put1bitbwtile 61%, _TIFFFax3fillruns 18% | decoder::packed_rgba_row 25%, memcpy/memmove 22% |
| fax-g3 | full image | main | 1.147 | 3.665 | 3.19× | Fax3Decode1D 44%, put1bitbwtile 29% | fax_bits::length 42%, fax::process 14% |
| webp-lossless | full image | main | 5.570 | 17.03 | 3.06× | PredictorAdd12_SSE2 41%, putRGBUAcontig8bittile 27% | webp_spans::colors 31%, webp_inverse::inverse 21% |
| webp-lossy-texture | full image | main | 54.06 | 147.43 | 2.73× | GetCoeffsFast 51%, GetLargeValue 24% | vp8_tree::decode 50%, vp8_coeff::decode 26% |
| jpeg-smooth | full image | main | 4.311 | 11.33 | 2.63× | jpeg_idct_islow 45%, putRGBcontig8bittile 19% | jpeg::JpegSegment::render 28%, memcpy/memmove 20% |
| fax-g4 | full image | main | 0.978 | 2.409 | 2.46× | Fax4Decode 42%, put1bitbwtile 29% | fax_row::row 22%, fax::process 21% |
| webp-lossless-odd | full image | main | 0.487 | 1.160 | 2.38× | PredictorAdd12_SSE2 30%, DecodeImageData 26% | webp_spans::colors 37%, webp_inverse::inverse 32% |
| cmyk-deflate | full image | main | 4.164 | 9.344 | 2.24× | putRGBcontig8bitCMYKtile 47%, adler32_z 40% | Handle::rgba 37%, native_stream::Inflater::pull 26% |
| jpeg-texture | full image | main | 29.49 | 65.43 | 2.22× | decode_mcu 68%, jpeg_idct_islow 23% | jpeg_block::block 71%, jpeg_transform::idct 12% |
| gray-none | full image | main | 0.649 | 1.422 | 2.19× | putgreytile 86%, memcpy/memmove 8% | decoder::rgba_row 55%, memcpy/memmove 25% |
| gray-zstd | full image | main | 0.694 | 1.503 | 2.17× | putgreytile 83%, ZSTD_decompressSequences_bmi2.constprop.0 6% | decoder::rgba_row 57%, memcpy/memmove 19% |
| gray-deflate | full image | main | 1.097 | 2.141 | 1.95× | putgreytile 47%, adler32_z 37% | decoder::rgba_row 39%, deflate::process 31% |
| webp-lossless-texture | full image | main | 25.13 | 45.33 | 1.80× | DecodeImageData 69%, VP8LDoFillBitWindow 9% | webp_token::read_token 67%, webp_pixels::decode 12% |
| gray-lzw | full image | main | 1.758 | 3.112 | 1.77× | LZWDecode 62%, putgreytile 30% | lz_decode_once 35%, decoder::rgba_row 32% |
| rgb-zstd | full image | main | 0.969 | 1.573 | 1.62× | putRGBcontig8bittile 68%, ZSTD_decompressSequences_bmi2.constprop.0 18% | decoder::rgba_row 45%, memcpy/memmove 28% |
| rgb-deflate | full image | main | 2.172 | 3.376 | 1.55× | adler32_z 55%, putRGBcontig8bittile 28% | native_stream::Inflater::pull 47%, decoder::rgba_row 24% |
| rgb-lzw | full image | main | 4.713 | 7.246 | 1.54× | LZWDecode 82%, putRGBcontig8bittile 14% | lz_decode_once 51%, memcpy/memmove 32% |
| rgb-none | full image | main | 0.972 | 1.483 | 1.53× | putRGBcontig8bittile 75%, memcpy/memmove 16% | decoder::rgba_row 51%, memcpy/memmove 33% |
| lab-deflate | full image | main | 33.71 | 43.75 | 1.30× | TIFFXYZToRGB 75%, putcontig8bitCIELab8 11% | color::lab 83%, Handle::rgba 8% |
| rgb-tiled-lzw | full image | main | 4.641 | 4.115 | 0.89× | LZWDecode 83%, putRGBcontig8bittile 16% | lz_decode_once 41%, memcpy/memmove 26% |
| original-quad-lzw-compat.tiff | full image | main | 1.981 | 1.640 | 0.83× | LZWDecodeCompat 87%, putRGBcontig8bittile 7% | lz_decode_once 69%, memcpy/memmove 17% |
| gray-packbits | full image | main | 3.476 | 2.406 | 0.69× | PackBitsDecode 86%, putgreytile 14% | native::decode 42%, decoder::rgba_row 37% |

## TIFFRGBAImageGet

C had the lower median on 21 of 25 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| webp-lossy-opaque | center crop | main | 0.569 | 4.028 | 7.08× | GetCoeffsFast 14%, TransformDC_C 14% | vp8_filter_plane::filter 41%, native_vp8::render_rgba 11% |
| large-strip-lzw | center crop | defaults | 13.46 | 59.71 | 4.43× | LZWDecode 76%, memset 12% | stream::Stream::pull 84%, memcpy/memmove 16% |
| webp-lossy-odd | center crop | main | 0.726 | 3.206 | 4.41× | DispatchAlpha_SSE2 15%, VP8YuvToRgba32_SSE2 12% | vp8_filter_plane::filter 31%, webp_inverse::inverse 13% |
| large-strip-lzw | center crop | main | 13.91 | 60.42 | 4.34× | LZWDecode 76%, memcpy/memmove 10% | stream::Stream::pull 86%, memcpy/memmove 13% |
| webp-lossy | center crop | main | 1.369 | 5.081 | 3.71× | PredictorAdd12_SSE2 23%, DispatchAlpha_SSE2 12% | vp8_filter_plane::filter 31%, webp_inverse::inverse 11% |
| webp-lossless-opaque | center crop | main | 0.574 | 1.807 | 3.15× | PredictorAdd12_SSE2 56%, DecodeImageData 15% | webp_pixels::decode 30%, webp_inverse::inverse 29% |
| webp-lossless | center crop | main | 0.632 | 1.789 | 2.83× | PredictorAdd12_SSE2 43%, DecodeImageData 12% | webp_inverse::inverse 33%, webp_pixels::decode 28% |
| webp-lossy-texture | center crop | main | 3.364 | 8.629 | 2.57× | GetCoeffsFast 58%, GetLargeValue 25% | vp8_tree::decode 58%, vp8_coeff::decode 21% |
| layout-rgb-deflate-32 | center crop | layout | 0.221 | 0.420 | 1.91× | adler32_z 66%, inflate_fast 19% | native_stream::Inflater::pull 62%, memcpy/memmove 12% |
| webp-lossless-odd | center crop | main | 0.506 | 0.953 | 1.88× | PredictorAdd12_SSE2 28%, DecodeImageData 18% | webp_pixels::decode 33%, webp_spans::colors 30% |
| large-strip-deflate | center crop | main | 5.081 | 9.484 | 1.87× | adler32_z 66%, memset 18% | native_stream::Inflater::pull 88%, memcpy/memmove 9% |
| layout-rgb-deflate-256 | center crop | layout | 0.510 | 0.948 | 1.86× | adler32_z 77%, inflate_fast 15% | native_stream::Inflater::pull 81%, memcpy/memmove 11% |
| large-strip-deflate | center crop | defaults | 5.210 | 9.388 | 1.80× | adler32_z 67%, memset 16% | native_stream::Inflater::pull 89%, memcpy/memmove 10% |
| large-strip-none | center crop | defaults | 0.0330 | 0.0589 | 1.79× | putgreytile 30%, memcpy/memmove 29% | memcpy/memmove 23%, decoder::rgba_row 20% |
| webp-lossless-texture | center crop | main | 1.419 | 2.532 | 1.78× | DecodeImageData 80%, VP8LDoFillBitWindow 6% | webp_token::read_token 75%, webp_pixels::decode 13% |
| layout-rgb-deflate-16 | center crop | layout | 0.249 | 0.427 | 1.71× | adler32_z 62%, inflate_fast 22% | deflate::process 69%, deflate_bits::Huff::build 10% |
| cmyk-deflate | center crop | main | 0.296 | 0.442 | 1.50× | adler32_z 67%, inflate_fast 16% | native_stream::Inflater::pull 66%, Handle::rgba 12% |
| rgb-lzw | center crop | main | 0.539 | 0.728 | 1.35× | LZWDecode 87%, memset 6% | lz_decode_once 70%, memcpy/memmove 28% |
| rgb-deflate | center crop | main | 0.212 | 0.285 | 1.34× | adler32_z 68%, inflate_fast 16% | native_stream::Inflater::pull 77%, memcpy/memmove 9% |
| layout-rgb-deflate-64 | center crop | layout | 0.219 | 0.276 | 1.26× | adler32_z 69%, inflate_fast 17% | native_stream::Inflater::pull 74%, memcpy/memmove 11% |
| lab-deflate | center crop | main | 0.759 | 0.914 | 1.20× | TIFFXYZToRGB 49%, adler32_z 18% | color::lab 59%, native_stream::Inflater::pull 25% |
| rgb-zstd | center crop | main | 0.0617 | 0.0579 | 0.94× | ZSTD_decompressSequences_bmi2.constprop.0 22%, memcpy/memmove 22% | memcpy/memmove 24%, decoder::rgba_row 22% |
| rgb-tiled-lzw | center crop | main | 0.276 | 0.195 | 0.71× | LZWDecode 85%, brk 5% | lz_decode_once 61%, memcpy/memmove 26% |
| rgb-none | center crop | main | 0.121 | 0.0457 | 0.38× | memset 43%, memcpy/memmove 25% | memcpy/memmove 23%, decoder::rgba_row 19% |
| large-strip-none | center crop | main | 16.58 | 0.0529 | 0.0032× | memcpy/memmove 54%, memset 40% | memcpy/memmove 24%, decoder::rgba_row 20% |

## TIFFClientOpenExt

C had the lower median on 0 of 2 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| many-strips | lazy open + dimensions | main | 0.00473 | 0.00237 | 0.50× | libc.so.6 unresolved 28%, TIFFFindField 24% | directory::raw_metadata 14%, directory::assemble 11% |
| many-strips | open + dimensions | main | 1.428 | 0.00227 | 0.0016× | TIFFReadDirEntryLong8ArrayWithLimit.part.0 70%, memcpy/memmove 20% | directory::raw_metadata 16%, storage::Source::read 12% |

## TIFFGetStrileOffsetWithErr

C had the lower median on 0 of 2 workloads.

| Fixture | Request | Group | C ms | Verified ms | Verified/C | C samples | Verified samples |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| many-strips | lazy open + final offset | main | 1.007 | 0.00281 | 0.0028× | memset 92%, brk 6% | directory::raw_metadata 13%, storage::Source::read 10% |
| many-strips | open + final offset | main | 1.434 | 0.00288 | 0.0020× | TIFFReadDirEntryLong8ArrayWithLimit.part.0 69%, memcpy/memmove 20% | directory::raw_metadata 15%, directory::assemble 11% |
