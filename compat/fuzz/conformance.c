/* Differential, coverage-guided conformance target.
 *
 * Inputs beginning with TIFF_MODEL_MAGIC are typed TIFF recipes.  The pinned
 * oracle writer serializes those recipes after every mutation, rebuilding IFD
 * offsets, strile tables and compressed payload framing/checksums.  Inputs
 * beginning with TIFF_RAW_MAGIC preserve imported and malformed TIFFs.  Both
 * readers are RTLD_LOCAL so their identical public symbols cannot interpose. */
#include "common.h"
#include "tiff_model.h"

#include <dlfcn.h>
#include <inttypes.h>

#ifndef VERIFIED_LIBRARY
#error "VERIFIED_LIBRARY must name the verified libtiff shared object"
#endif
#ifndef ORACLE_LIBRARY
#error "ORACLE_LIBRARY must name the pinned libtiff shared object"
#endif

#define CONFORMANCE_LIMIT ((size_t)1 << 20)
#define CONFORMANCE_MODEL_INPUT TIFF_MODEL_FILE_LIMIT
#define CONFORMANCE_TOTAL_DECODE ((size_t)32 << 20)
#define CONFORMANCE_BLOCKS 4096u
#define CONFORMANCE_DIRECTORIES 1024u
#define CONFORMANCE_SUBIFDS 64u
#define CONFORMANCE_RAW_WORK UINT64_C(64000000)
#define CONFORMANCE_MODEL_WORK UINT64_C(512000000)

struct api {
    void *library;
    TIFFOpenOptions *(*options_alloc)(void);
    void (*options_free)(TIFFOpenOptions *);
    void (*single_limit)(TIFFOpenOptions *, tmsize_t);
    void (*total_limit)(TIFFOpenOptions *, tmsize_t);
    int (*verified_limits)(TIFFOpenOptions *, uint64_t, uint64_t, uint64_t);
    TIFF *(*client_open)(const char *, const char *, thandle_t,
                         TIFFReadWriteProc, TIFFReadWriteProc, TIFFSeekProc,
                         TIFFCloseProc, TIFFSizeProc, TIFFMapFileProc,
                         TIFFUnmapFileProc, TIFFOpenOptions *);
    void (*close)(TIFF *);
    TIFFErrorHandler (*error_handler)(TIFFErrorHandler);
    TIFFErrorHandler (*warning_handler)(TIFFErrorHandler);
    int (*get)(TIFF *, uint32_t, ...);
    int (*get_defaulted)(TIFF *, uint32_t, ...);
    int (*set)(TIFF *, uint32_t, ...);
    uint32_t (*directory_count)(TIFF *);
    int (*set_directory)(TIFF *, tdir_t);
    int (*set_subdirectory)(TIFF *, uint64_t);
    int (*read_directory)(TIFF *);
    uint64_t (*current_offset)(TIFF *);
    int (*is_tiled)(TIFF *);
    uint32_t (*strip_count)(TIFF *);
    uint32_t (*tile_count)(TIFF *);
    tmsize_t (*strip_size)(TIFF *);
    tmsize_t (*tile_size)(TIFF *);
    tmsize_t (*scanline_size)(TIFF *);
    tmsize_t (*read_strip)(TIFF *, uint32_t, void *, tmsize_t);
    tmsize_t (*read_tile)(TIFF *, uint32_t, void *, tmsize_t);
    int (*read_scanline)(TIFF *, void *, uint32_t, uint16_t);

    /* Oracle writer side of the typed model. */
    int (*write_directory)(TIFF *);
    tmsize_t (*write_strip)(TIFF *, uint32_t, void *, tmsize_t);
    tmsize_t (*write_tile)(TIFF *, uint32_t, void *, tmsize_t);
    uint32_t (*compute_strip)(TIFF *, uint32_t, uint16_t);
    uint32_t (*compute_tile)(TIFF *, uint32_t, uint32_t, uint32_t, uint16_t);
};

static void load_symbol(void *library, const char *name, void *output,
                        size_t output_size, int required) {
    void *symbol = dlsym(library, name);
    if (!symbol && required) {
        fprintf(stderr, "missing fuzz API symbol %s: %s\n", name, dlerror());
        abort();
    }
    if (output_size != sizeof(symbol))
        abort();
    memcpy(output, &symbol, sizeof(symbol));
}

#define LOAD(API, MEMBER, NAME) \
    load_symbol((API)->library, NAME, &(API)->MEMBER, sizeof((API)->MEMBER), 1)
#define OPTIONAL(API, MEMBER, NAME) \
    load_symbol((API)->library, NAME, &(API)->MEMBER, sizeof((API)->MEMBER), 0)

static void load_api(struct api *api, const char *path, int verified) {
    memset(api, 0, sizeof(*api));
    api->library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!api->library) {
        fprintf(stderr, "cannot load fuzz library %s: %s\n", path, dlerror());
        abort();
    }
    LOAD(api, options_alloc, "TIFFOpenOptionsAlloc");
    LOAD(api, options_free, "TIFFOpenOptionsFree");
    LOAD(api, single_limit, "TIFFOpenOptionsSetMaxSingleMemAlloc");
    LOAD(api, total_limit, "TIFFOpenOptionsSetMaxCumulatedMemAlloc");
    if (verified)
        OPTIONAL(api, verified_limits, "VTIFFOpenOptionsSetLimits");
    LOAD(api, client_open, "TIFFClientOpenExt");
    LOAD(api, close, "TIFFClose");
    LOAD(api, error_handler, "TIFFSetErrorHandler");
    LOAD(api, warning_handler, "TIFFSetWarningHandler");
    LOAD(api, get, "TIFFGetField");
    LOAD(api, get_defaulted, "TIFFGetFieldDefaulted");
    LOAD(api, set, "TIFFSetField");
    LOAD(api, directory_count, "TIFFNumberOfDirectories");
    LOAD(api, set_directory, "TIFFSetDirectory");
    LOAD(api, set_subdirectory, "TIFFSetSubDirectory");
    LOAD(api, read_directory, "TIFFReadDirectory");
    LOAD(api, current_offset, "TIFFCurrentDirOffset");
    LOAD(api, is_tiled, "TIFFIsTiled");
    LOAD(api, strip_count, "TIFFNumberOfStrips");
    LOAD(api, tile_count, "TIFFNumberOfTiles");
    LOAD(api, strip_size, "TIFFStripSize");
    LOAD(api, tile_size, "TIFFTileSize");
    LOAD(api, scanline_size, "TIFFScanlineSize");
    LOAD(api, read_strip, "TIFFReadEncodedStrip");
    LOAD(api, read_tile, "TIFFReadEncodedTile");
    LOAD(api, read_scanline, "TIFFReadScanline");
    if (!verified) {
        LOAD(api, write_directory, "TIFFWriteDirectory");
        LOAD(api, write_strip, "TIFFWriteEncodedStrip");
        LOAD(api, write_tile, "TIFFWriteEncodedTile");
        LOAD(api, compute_strip, "TIFFComputeStrip");
        LOAD(api, compute_tile, "TIFFComputeTile");
    }
    if (!getenv("VTIFF_FUZZ_VERBOSE")) {
        (void)api->error_handler(NULL);
        (void)api->warning_handler(NULL);
    }
}

static struct api verified_api, oracle_api;
static int loaded;

static void mismatch(const char *what, uint64_t verified, uint64_t oracle) {
    fprintf(stderr, "libtiff conformance mismatch: %s: verified=%" PRIu64
                    " oracle=%" PRIu64 "\n", what, verified, oracle);
    abort();
}

static tmsize_t reject_write(thandle_t opaque, void *input,
                             tmsize_t requested) {
    (void)opaque;
    (void)input;
    (void)requested;
    return -1;
}

static TIFF *open_memory(struct api *api, struct fuzz_memory *memory,
                         int generated) {
    TIFFOpenOptions *options = api->options_alloc();
    if (!options)
        return NULL;
    api->single_limit(options, (tmsize_t)CONFORMANCE_LIMIT);
    api->total_limit(options, (tmsize_t)(4 * CONFORMANCE_LIMIT));
    if (api->verified_limits)
        (void)api->verified_limits(options,
                                   generated ? CONFORMANCE_MODEL_INPUT
                                             : CONFORMANCE_LIMIT,
                                   CONFORMANCE_LIMIT,
                                   generated ? CONFORMANCE_MODEL_WORK
                                             : CONFORMANCE_RAW_WORK);
    TIFF *result = api->client_open("conformance", "rc", memory, fuzz_read,
                                    reject_write, fuzz_seek, fuzz_close, fuzz_size,
                                    NULL, NULL, options);
    api->options_free(options);
    return result;
}

static int scalar_u16(struct api *api, TIFF *tiff, uint32_t tag,
                      uint16_t *value, int defaults) {
    return defaults ? api->get_defaulted(tiff, tag, value)
                    : api->get(tiff, tag, value);
}

static int scalar_u32(struct api *api, TIFF *tiff, uint32_t tag,
                      uint32_t *value, int defaults) {
    return defaults ? api->get_defaulted(tiff, tag, value)
                    : api->get(tiff, tag, value);
}

static int compare_u16(TIFF *verified, TIFF *oracle, uint32_t tag,
                       int defaults, int strict, const char *name) {
    uint16_t a = 0, b = 0;
    int ar = scalar_u16(&verified_api, verified, tag, &a, defaults);
    int br = scalar_u16(&oracle_api, oracle, tag, &b, defaults);
    if (!!ar != !!br) {
        if (strict)
            mismatch(name, (uint64_t)!!ar, (uint64_t)!!br);
        return 0;
    }
    if (ar && a != b)
        mismatch(name, a, b);
    return 1;
}

static int compare_u32(TIFF *verified, TIFF *oracle, uint32_t tag,
                       int defaults, int strict, const char *name) {
    uint32_t a = 0, b = 0;
    int ar = scalar_u32(&verified_api, verified, tag, &a, defaults);
    int br = scalar_u32(&oracle_api, oracle, tag, &b, defaults);
    if (!!ar != !!br) {
        if (strict)
            mismatch(name, (uint64_t)!!ar, (uint64_t)!!br);
        return 0;
    }
    if (ar && a != b)
        mismatch(name, a, b);
    return 1;
}

static int compare_float(TIFF *verified, TIFF *oracle, uint32_t tag,
                         int strict, const char *name) {
    float a = 0.0f, b = 0.0f;
    int ar = verified_api.get(verified, tag, &a);
    int br = oracle_api.get(oracle, tag, &b);
    if (!!ar != !!br) {
        if (strict)
            mismatch(name, (uint64_t)!!ar, (uint64_t)!!br);
        return 0;
    }
    if (ar) {
        uint32_t a_bits = 0, b_bits = 0;
        memcpy(&a_bits, &a, sizeof(a_bits));
        memcpy(&b_bits, &b, sizeof(b_bits));
        if (a_bits != b_bits)
            mismatch(name, a_bits, b_bits);
    }
    return 1;
}

static int compare_pair_u16(TIFF *verified, TIFF *oracle, uint32_t tag,
                            int strict, const char *name) {
    uint16_t a0 = 0, a1 = 0, b0 = 0, b1 = 0;
    int ar = verified_api.get(verified, tag, &a0, &a1);
    int br = oracle_api.get(oracle, tag, &b0, &b1);
    if (!!ar != !!br) {
        if (strict)
            mismatch(name, !!ar, !!br);
        return 0;
    }
    if (ar && (a0 != b0 || a1 != b1))
        mismatch(name, ((uint64_t)a0 << 16) | a1,
                 ((uint64_t)b0 << 16) | b1);
    return 1;
}

static int compare_string(TIFF *verified, TIFF *oracle, uint32_t tag,
                          int strict, const char *name) {
    char *a = NULL, *b = NULL;
    int ar = verified_api.get(verified, tag, &a);
    int br = oracle_api.get(oracle, tag, &b);
    if (!!ar != !!br) {
        if (strict)
            mismatch(name, !!ar, !!br);
        return 0;
    }
    if (ar && (!a || !b || strcmp(a, b)))
        mismatch(name, a ? strlen(a) : UINT64_MAX,
                 b ? strlen(b) : UINT64_MAX);
    return 1;
}

static int compare_extras(TIFF *verified, TIFF *oracle, int strict) {
    uint16_t ac = 0, bc = 0, *a = NULL, *b = NULL;
    int ar = verified_api.get(verified, TIFFTAG_EXTRASAMPLES, &ac, &a);
    int br = oracle_api.get(oracle, TIFFTAG_EXTRASAMPLES, &bc, &b);
    if (!!ar != !!br) {
        if (strict)
            mismatch("ExtraSamples present", !!ar, !!br);
        return 0;
    }
    if (!ar)
        return 1;
    if (ac != bc)
        mismatch("ExtraSamples count", ac, bc);
    if ((ac && (!a || !b)) || (ac && memcmp(a, b, (size_t)ac * sizeof(*a))))
        mismatch("ExtraSamples values", ac, bc);
    return 1;
}

static int compare_colormap(TIFF *verified, TIFF *oracle, int strict) {
    uint16_t bits = 0;
    if (!verified_api.get_defaulted(verified, TIFFTAG_BITSPERSAMPLE, &bits) ||
        bits > 16)
        return 1;
    uint16_t *ar = NULL, *ag = NULL, *ab = NULL;
    uint16_t *br = NULL, *bg = NULL, *bb = NULL;
    int av = verified_api.get(verified, TIFFTAG_COLORMAP, &ar, &ag, &ab);
    int bv = oracle_api.get(oracle, TIFFTAG_COLORMAP, &br, &bg, &bb);
    if (!!av != !!bv) {
        if (strict)
            mismatch("ColorMap present", !!av, !!bv);
        return 0;
    }
    if (!av)
        return 1;
    size_t bytes = ((size_t)1 << bits) * sizeof(uint16_t);
    if (!ar || !ag || !ab || !br || !bg || !bb || memcmp(ar, br, bytes) ||
        memcmp(ag, bg, bytes) || memcmp(ab, bb, bytes))
        mismatch("ColorMap values", bits, bits);
    return 1;
}

static int compare_blob(TIFF *verified, TIFF *oracle, uint32_t tag,
                        int strict, const char *name) {
    uint32_t as = 0, bs = 0;
    void *a = NULL, *b = NULL;
    int ar = verified_api.get(verified, tag, &as, &a);
    int br = oracle_api.get(oracle, tag, &bs, &b);
    if (!!ar != !!br) {
        if (strict)
            mismatch(name, !!ar, !!br);
        return 0;
    }
    if (!ar)
        return 1;
    if (as != bs || (as && (!a || !b || memcmp(a, b, as))))
        mismatch(name, as, bs);
    return 1;
}

static int compare_metadata(TIFF *verified, TIFF *oracle, int strict,
                            uint16_t *compression_out) {
    uint16_t compression = COMPRESSION_NONE;
    (void)verified_api.get_defaulted(verified, TIFFTAG_COMPRESSION,
                                     &compression);
    *compression_out = compression;
    int comparable = 1;
#define CHECK(EXPRESSION) do { if (!(EXPRESSION)) comparable = 0; } while (0)
    CHECK(compare_u32(verified, oracle, TIFFTAG_IMAGEWIDTH, 0, strict,
                      "ImageWidth"));
    CHECK(compare_u32(verified, oracle, TIFFTAG_IMAGELENGTH, 0, strict,
                      "ImageLength"));
    CHECK(compare_u32(verified, oracle, TIFFTAG_SUBFILETYPE, 1, strict,
                      "SubfileType"));
    CHECK(compare_u32(verified, oracle, TIFFTAG_ROWSPERSTRIP, 1, strict,
                      "RowsPerStrip"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_BITSPERSAMPLE, 1, strict,
                      "BitsPerSample"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_SAMPLESPERPIXEL, 1, strict,
                      "SamplesPerPixel"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_COMPRESSION, 1, strict,
                      "Compression"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_PHOTOMETRIC, 0, strict,
                      "Photometric"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_PLANARCONFIG, 1, strict,
                      "PlanarConfig"));
    if (compression == COMPRESSION_LZW ||
        compression == COMPRESSION_ADOBE_DEFLATE ||
        compression == COMPRESSION_DEFLATE ||
        compression == COMPRESSION_ZSTD)
        CHECK(compare_u16(verified, oracle, TIFFTAG_PREDICTOR, 1, strict,
                          "Predictor"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_FILLORDER, 1, strict,
                      "FillOrder"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_ORIENTATION, 1, strict,
                      "Orientation"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_SAMPLEFORMAT, 1, strict,
                      "SampleFormat"));
    if (compression == COMPRESSION_CCITTFAX3)
        CHECK(compare_u32(verified, oracle, TIFFTAG_GROUP3OPTIONS, 0, strict,
                          "T4Options"));
    if (compression == COMPRESSION_CCITTFAX4)
        CHECK(compare_u32(verified, oracle, TIFFTAG_GROUP4OPTIONS, 0, strict,
                          "T6Options"));
    CHECK(compare_pair_u16(verified, oracle, TIFFTAG_PAGENUMBER, strict,
                           "PageNumber"));
    CHECK(compare_pair_u16(verified, oracle, TIFFTAG_YCBCRSUBSAMPLING, strict,
                           "YCbCrSubsampling"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_INKSET, 0, strict,
                      "InkSet"));
    CHECK(compare_float(verified, oracle, TIFFTAG_XRESOLUTION, strict,
                        "XResolution"));
    CHECK(compare_float(verified, oracle, TIFFTAG_YRESOLUTION, strict,
                        "YResolution"));
    CHECK(compare_u16(verified, oracle, TIFFTAG_RESOLUTIONUNIT, 0, strict,
                      "ResolutionUnit"));
    int verified_tiled = !!verified_api.is_tiled(verified);
    int oracle_tiled = !!oracle_api.is_tiled(oracle);
    if (verified_tiled) {
        CHECK(compare_u32(verified, oracle, TIFFTAG_TILEWIDTH, 0, strict,
                          "TileWidth"));
        CHECK(compare_u32(verified, oracle, TIFFTAG_TILELENGTH, 0, strict,
                          "TileLength"));
    }
    CHECK(compare_extras(verified, oracle, strict));
    CHECK(compare_colormap(verified, oracle, strict));
    CHECK(compare_string(verified, oracle, TIFFTAG_SOFTWARE, strict,
                         "Software"));
    CHECK(compare_string(verified, oracle, TIFFTAG_ARTIST, strict, "Artist"));
    CHECK(compare_string(verified, oracle, TIFFTAG_IMAGEDESCRIPTION, strict,
                         "ImageDescription"));
    CHECK(compare_string(verified, oracle, TIFFTAG_DATETIME, strict,
                         "DateTime"));
    CHECK(compare_blob(verified, oracle, TIFFTAG_ICCPROFILE, strict,
                       "ICCProfile"));
    if (verified_tiled != oracle_tiled) {
        if (strict)
            mismatch("IsTiled", verified_tiled, oracle_tiled);
        comparable = 0;
    }
#undef CHECK
    return comparable;
}

static int configure_decode(TIFF *verified, TIFF *oracle, int strict) {
    uint16_t photo = 0, compression = COMPRESSION_NONE;
    (void)verified_api.get_defaulted(verified, TIFFTAG_COMPRESSION,
                                     &compression);
    if (verified_api.get(verified, TIFFTAG_PHOTOMETRIC, &photo)) {
        if (photo == PHOTOMETRIC_YCBCR &&
            (compression == COMPRESSION_JPEG ||
             compression == COMPRESSION_OJPEG)) {
            int a = verified_api.set(verified, TIFFTAG_JPEGCOLORMODE,
                                     JPEGCOLORMODE_RGB);
            int b = oracle_api.set(oracle, TIFFTAG_JPEGCOLORMODE,
                                   JPEGCOLORMODE_RGB);
            if (strict && !!a != !!b)
                mismatch("JPEGColorMode", !!a, !!b);
            if (!!a != !!b)
                return 0;
        } else if (photo == PHOTOMETRIC_LOGLUV) {
            int a = verified_api.set(verified, TIFFTAG_SGILOGDATAFMT,
                                     SGILOGDATAFMT_16BIT);
            int b = oracle_api.set(oracle, TIFFTAG_SGILOGDATAFMT,
                                   SGILOGDATAFMT_16BIT);
            if (strict && !!a != !!b)
                mismatch("SGILogDataFmt", !!a, !!b);
            if (!!a != !!b)
                return 0;
        }
    }
    return 1;
}

static int decoded_equal(const uint8_t *a, const uint8_t *b, size_t size,
                         uint16_t compression, uint16_t bits,
                         int byte_swapped) {
    /* libtiff's LERC adapter applies TIFF byte swapping after Esri has already
     * produced native words.  The verified adapter intentionally returns the
     * native words directly; normalize that documented oracle-only swap. */
    if (compression == COMPRESSION_LERC && byte_swapped && bits > 8 &&
        bits % 8 == 0) {
        size_t bytes = bits / 8;
        if (size % bytes)
            return 0;
        for (size_t at = 0; at < size; at += bytes)
            for (size_t i = 0; i < bytes; i++)
                if (a[at + i] != b[at + bytes - 1 - i])
                    return 0;
        return 1;
    }
    if (compression != COMPRESSION_JPEG) {
        int equal = !memcmp(a, b, size);
        if (!equal && getenv("VTIFF_FUZZ_VERBOSE")) {
            size_t at = 0;
            while (at < size && a[at] == b[at])
                at++;
            fprintf(stderr,
                    "decoded delta at %zu/%zu (%u versus %u), codec %u, bits %u\n",
                    at, size, at < size ? a[at] : 0,
                    at < size ? b[at] : 0, compression, bits);
            for (size_t i = 0; i < size && i < 16; i++)
                fprintf(stderr, "%s%02x/%02x", i ? " " : "", a[i], b[i]);
            fputc('\n', stderr);
        }
        return equal;
    }
    /* The verified integer IDCT has a documented maximum observed difference
     * of three from the pinned libjpeg-turbo integer IDCT. */
    unsigned maximum = 0;
    size_t maximum_at = 0;
    for (size_t i = 0; i < size; i++) {
        unsigned av = a[i], bv = b[i];
        unsigned difference = av > bv ? av - bv : bv - av;
        if (difference > maximum) {
            maximum = difference;
            maximum_at = i;
        }
    }
    if (maximum > 3 && getenv("VTIFF_FUZZ_VERBOSE"))
        fprintf(stderr, "JPEG maximum delta %u at %zu (%u versus %u)\n",
                maximum, maximum_at, a[maximum_at], b[maximum_at]);
    return maximum <= 3;
}

static int packed_row_equal(const uint8_t *a, const uint8_t *b, size_t size,
                            uint64_t meaningful_bits) {
    size_t full = (size_t)(meaningful_bits / 8);
    unsigned tail = (unsigned)(meaningful_bits % 8);
    if (full > size || (tail && full == size))
        return 0;
    if (full && memcmp(a, b, full))
        return 0;
    if (tail) {
        uint8_t mask = (uint8_t)(0xffu << (8u - tail));
        if ((a[full] & mask) != (b[full] & mask))
            return 0;
    }
    return 1;
}

static int decoded_block_equal(const uint8_t *a, const uint8_t *b,
                               size_t size, uint32_t storage_width,
                               uint32_t valid_width, uint32_t valid_rows,
                               uint16_t samples, uint16_t planar,
                               uint16_t bits, uint16_t compression,
                               int byte_swapped) {
    uint64_t channels = planar == PLANARCONFIG_SEPARATE ? 1u : samples;
    uint64_t storage_bits = (uint64_t)storage_width * bits * channels;
    uint64_t meaningful_bits = (uint64_t)valid_width * bits * channels;
    if (!storage_bits || storage_bits > SIZE_MAX - 7 ||
        !meaningful_bits || meaningful_bits > SIZE_MAX - 7)
        return 0;
    size_t stride = (size_t)((storage_bits + 7) / 8);
    if (!stride || valid_rows > size / stride)
        return 0;
    size_t meaningful_bytes = (size_t)((meaningful_bits + 7) / 8);
    for (uint32_t row = 0; row < valid_rows; row++) {
        size_t offset = (size_t)row * stride;
        int equal = meaningful_bits % 8
            ? packed_row_equal(a + offset, b + offset, stride,
                               meaningful_bits)
            : decoded_equal(a + offset, b + offset, meaningful_bytes,
                            compression, bits, byte_swapped);
        if (!equal)
            return 0;
    }
    return 1;
}

static uint8_t *guarded_allocation(size_t size, uint8_t marker) {
    if (size > SIZE_MAX - 32)
        return NULL;
    uint8_t *result = (uint8_t *)malloc(size + 32);
    if (result)
        memset(result, marker, size + 32);
    return result;
}

static void compare_blocks(TIFF *verified, TIFF *oracle, int strict,
                           uint16_t compression, int byte_swapped) {
    int tiled = verified_api.is_tiled(verified) != 0;
    uint32_t width = 0, height = 0, storage_width = 0, storage_rows = 0;
    uint16_t samples = 1, planar = PLANARCONFIG_CONTIG, bits = 1;
    uint16_t photometric = PHOTOMETRIC_MINISBLACK;
    if (!verified_api.get(verified, TIFFTAG_IMAGEWIDTH, &width) || !width ||
        !verified_api.get(verified, TIFFTAG_IMAGELENGTH, &height) || !height ||
        !verified_api.get_defaulted(verified, TIFFTAG_SAMPLESPERPIXEL,
                                    &samples) ||
        !verified_api.get_defaulted(verified, TIFFTAG_BITSPERSAMPLE, &bits) ||
        !verified_api.get_defaulted(verified, TIFFTAG_PLANARCONFIG, &planar))
        return;
    (void)verified_api.get_defaulted(verified, TIFFTAG_PHOTOMETRIC,
                                     &photometric);
    storage_width = width;
    if (tiled &&
        (!verified_api.get(verified, TIFFTAG_TILEWIDTH, &storage_width) ||
         !verified_api.get(verified, TIFFTAG_TILELENGTH, &storage_rows) ||
         !storage_width || !storage_rows))
        return;
    uint32_t va = tiled ? verified_api.tile_count(verified)
                        : verified_api.strip_count(verified);
    uint32_t oa = tiled ? oracle_api.tile_count(oracle)
                        : oracle_api.strip_count(oracle);
    if (va != oa) {
        if (strict)
            mismatch(tiled ? "TileCount" : "StripCount", va, oa);
        return;
    }
    if (!va)
        return;
    tmsize_t vs = tiled ? verified_api.tile_size(verified)
                        : verified_api.strip_size(verified);
    tmsize_t os = tiled ? oracle_api.tile_size(oracle)
                        : oracle_api.strip_size(oracle);
    if (vs != os) {
        if (strict)
            mismatch(tiled ? "TileSize" : "StripSize", (uint64_t)vs,
                     (uint64_t)os);
        return;
    }
    if (vs <= 0 || (uint64_t)vs > CONFORMANCE_LIMIT ||
        va > CONFORMANCE_BLOCKS ||
        (uint64_t)vs * va > CONFORMANCE_TOTAL_DECODE) {
        if (strict)
            mismatch("generated block limits", va, (uint64_t)vs);
        return;
    }
    size_t size = (size_t)vs;
    uint8_t *a = guarded_allocation(size, 0xa5);
    uint8_t *b = guarded_allocation(size, 0x5a);
    if (!a || !b) {
        free(a);
        free(b);
        return;
    }
    for (uint32_t index = 0; index < va; index++) {
        memset(a, 0xa5, size);
        memset(b, 0x5a, size);
        tmsize_t ar = tiled ? verified_api.read_tile(verified, index, a, vs)
                            : verified_api.read_strip(verified, index, a, vs);
        tmsize_t br = tiled ? oracle_api.read_tile(oracle, index, b, os)
                            : oracle_api.read_strip(oracle, index, b, os);
        fuzz_guard(a, size, 0xa5);
        fuzz_guard(b, size, 0x5a);
        if (strict && (ar < 0 || br < 0))
            mismatch("generated block decode", ar >= 0, br >= 0);
        if (ar >= 0 && br >= 0) {
            if (ar > vs || br > os)
                mismatch("decoded length exceeds buffer", (uint64_t)ar,
                         (uint64_t)br);
            if (ar != br)
                mismatch("decoded length", (uint64_t)ar, (uint64_t)br);
            uint32_t valid_width = width;
            uint32_t valid_rows = 0;
            uint64_t storage_bits = (uint64_t)storage_width * bits *
                (planar == PLANARCONFIG_SEPARATE ? 1u : samples);
            size_t stride = storage_bits <= SIZE_MAX - 7
                ? (size_t)((storage_bits + 7) / 8) : 0;
            if (tiled) {
                valid_width = storage_width;
                valid_rows = storage_rows;
                /* JPEG edge-MCU padding is an encoder implementation detail.
                 * Other generated profiles deliberately populate the entire
                 * padded tile, which is part of native TIFF block transport. */
                if (compression == COMPRESSION_JPEG) {
                    uint64_t across = ((uint64_t)width + storage_width - 1) /
                                      storage_width;
                    uint64_t down = ((uint64_t)height + storage_rows - 1) /
                                    storage_rows;
                    uint64_t per_plane = across * down;
                    uint64_t local = per_plane ? index % per_plane : 0;
                    uint64_t tile_x = local % across;
                    uint64_t tile_y = local / across;
                    uint64_t first_x = tile_x * storage_width;
                    uint64_t first_y = tile_y * storage_rows;
                    valid_width = (uint32_t)((uint64_t)width - first_x <
                                  storage_width ? (uint64_t)width - first_x
                                                : storage_width);
                    valid_rows = (uint32_t)((uint64_t)height - first_y <
                                storage_rows ? (uint64_t)height - first_y
                                             : storage_rows);
                }
            } else if (stride && (size_t)ar % stride == 0) {
                valid_rows = (uint32_t)((size_t)ar / stride);
            }
            int equal = photometric == PHOTOMETRIC_YCBCR
                ? decoded_equal(a, b, (size_t)ar, compression, bits,
                                byte_swapped)
                : stride && decoded_block_equal(
                      a, b, (size_t)ar, storage_width, valid_width, valid_rows,
                      samples, planar, bits, compression, byte_swapped);
            if (ar > 0 && !equal &&
                (strict || compression != COMPRESSION_JPEG))
                mismatch("decoded block bytes", index, index);
        }
    }
    free(a);
    free(b);
}

static void compare_scanlines(TIFF *verified, TIFF *oracle, int strict,
                              uint16_t compression, int byte_swapped) {
    if (verified_api.is_tiled(verified))
        return;
    uint16_t photometric = PHOTOMETRIC_MINISBLACK;
    if (verified_api.get_defaulted(verified, TIFFTAG_PHOTOMETRIC,
                                   &photometric) &&
        photometric == PHOTOMETRIC_YCBCR &&
        compression != COMPRESSION_JPEG &&
        compression != COMPRESSION_OJPEG) {
        uint16_t horizontal = 2, vertical = 2;
        if (verified_api.get_defaulted(verified, TIFFTAG_YCBCRSUBSAMPLING,
                                      &horizontal, &vertical) && vertical > 1)
            /* Class write-and-unsupported-c-api-operations documents this as
             * block-only.  Its strict strip/tile comparison still runs. */
            return;
    }
    uint32_t height = 0;
    uint32_t width = 0;
    uint16_t samples = 1, planar = PLANARCONFIG_CONTIG, bits = 1;
    if (!verified_api.get(verified, TIFFTAG_IMAGELENGTH, &height) || !height ||
        !verified_api.get(verified, TIFFTAG_IMAGEWIDTH, &width) || !width ||
        !verified_api.get_defaulted(verified, TIFFTAG_SAMPLESPERPIXEL,
                                    &samples) ||
        !verified_api.get_defaulted(verified, TIFFTAG_BITSPERSAMPLE, &bits) ||
        !verified_api.get_defaulted(verified, TIFFTAG_PLANARCONFIG, &planar))
        return;
    tmsize_t as = verified_api.scanline_size(verified);
    tmsize_t bs = oracle_api.scanline_size(oracle);
    if (as != bs) {
        if (strict)
            mismatch("ScanlineSize", (uint64_t)as, (uint64_t)bs);
        return;
    }
    uint16_t planes = planar == PLANARCONFIG_SEPARATE ? samples : 1;
    if (as <= 0 || (uint64_t)as > CONFORMANCE_LIMIT ||
        (uint64_t)as * height * planes > CONFORMANCE_TOTAL_DECODE) {
        if (strict)
            mismatch("generated scanline limits", height, planes);
        return;
    }
    size_t size = (size_t)as;
    uint8_t *a = guarded_allocation(size, 0xa5);
    uint8_t *b = guarded_allocation(size, 0x5a);
    if (!a || !b) {
        free(a);
        free(b);
        return;
    }
    for (uint16_t sample = 0; sample < planes; sample++)
        for (uint32_t row = 0; row < height; row++) {
            memset(a, 0xa5, size);
            memset(b, 0x5a, size);
            int ar = verified_api.read_scanline(verified, a, row, sample);
            int br = oracle_api.read_scanline(oracle, b, row, sample);
            int aok = ar > 0;
            int bok = br > 0;
            fuzz_guard(a, size, 0xa5);
            fuzz_guard(b, size, 0x5a);
            if (strict && (!aok || !bok))
                mismatch("generated scanline decode", aok, bok);
            if (aok && bok) {
                uint64_t row_bits = (uint64_t)width * bits *
                    (planar == PLANARCONFIG_SEPARATE ? 1u : samples);
                int equal = row_bits % 8
                    ? packed_row_equal(a, b, size, row_bits)
                    : decoded_equal(a, b, size, compression, bits,
                                    byte_swapped);
                if (!equal &&
                    (strict || compression != COMPRESSION_JPEG))
                    mismatch("decoded scanline bytes", row, sample);
            }
        }
    free(a);
    free(b);
}

struct traversal {
    int strict;
    int byte_swapped;
    unsigned visited;
};

static void compare_current_directory(TIFF *verified, TIFF *oracle,
                                      struct traversal *traversal,
                                      unsigned depth);

static void compare_subifd_chain(TIFF *verified, TIFF *oracle,
                                 uint64_t offset, struct traversal *traversal,
                                 unsigned depth) {
    int ar = verified_api.set_subdirectory(verified, offset);
    int br = oracle_api.set_subdirectory(oracle, offset);
    if (!!ar != !!br) {
        if (traversal->strict)
            mismatch("SetSubDirectory", !!ar, !!br);
        return;
    }
    if (!ar)
        return;
    for (unsigned chain = 0; chain < CONFORMANCE_SUBIFDS; chain++) {
        uint64_t current_a = verified_api.current_offset(verified);
        uint64_t current_b = oracle_api.current_offset(oracle);
        if (current_a != current_b) {
            if (traversal->strict)
                mismatch("SubIFD offset", current_a, current_b);
            return;
        }
        compare_current_directory(verified, oracle, traversal, depth);
        if (!verified_api.set_subdirectory(verified, current_a) ||
            !oracle_api.set_subdirectory(oracle, current_b)) {
            if (traversal->strict)
                mismatch("restore SubIFD", current_a, current_b);
            return;
        }
        ar = verified_api.read_directory(verified);
        br = oracle_api.read_directory(oracle);
        if (!!ar != !!br) {
            if (traversal->strict)
                mismatch("SubIFD next directory", !!ar, !!br);
            return;
        }
        if (!ar)
            return;
    }
    if (traversal->strict)
        mismatch("SubIFD chain limit", depth, CONFORMANCE_SUBIFDS);
}

static void compare_current_directory(TIFF *verified, TIFF *oracle,
                                      struct traversal *traversal,
                                      unsigned depth) {
    if (++traversal->visited > CONFORMANCE_DIRECTORIES) {
        if (traversal->strict)
            mismatch("generated directory limit", traversal->visited,
                     CONFORMANCE_DIRECTORIES);
        return;
    }
    int decode_comparable = configure_decode(verified, oracle,
                                             traversal->strict);
    uint16_t compression = COMPRESSION_NONE;
    decode_comparable &= compare_metadata(verified, oracle,
                                          traversal->strict, &compression);
    if (decode_comparable) {
        compare_scanlines(verified, oracle, traversal->strict, compression,
                          traversal->byte_swapped);
        compare_blocks(verified, oracle, traversal->strict, compression,
                       traversal->byte_swapped);
    }
    if (depth >= 4)
        return;
    uint16_t ac = 0, bc = 0;
    uint64_t *ap = NULL, *bp = NULL;
    int ar = verified_api.get(verified, TIFFTAG_SUBIFD, &ac, &ap);
    int br = oracle_api.get(oracle, TIFFTAG_SUBIFD, &bc, &bp);
    if (!!ar != !!br) {
        if (traversal->strict)
            mismatch("SubIFD present", !!ar, !!br);
        return;
    }
    if (!ar)
        return;
    if (ac != bc) {
        if (traversal->strict)
            mismatch("SubIFD count", ac, bc);
        return;
    }
    if (ac > CONFORMANCE_SUBIFDS || (ac && (!ap || !bp))) {
        if (traversal->strict)
            mismatch("SubIFD array limit", ac, bc);
        return;
    }
    uint64_t offsets[CONFORMANCE_SUBIFDS];
    for (uint16_t i = 0; i < ac; i++) {
        if (ap[i] != bp[i]) {
            if (traversal->strict)
                mismatch("SubIFD array offset", ap[i], bp[i]);
            return;
        }
        offsets[i] = ap[i];
    }
    for (uint16_t i = 0; i < ac; i++)
        compare_subifd_chain(verified, oracle, offsets[i], traversal,
                             depth + 1);
}

static int raw_input(const uint8_t *data, size_t size,
                     const uint8_t **file, size_t *file_size) {
    if (size < 5 || data[0] != TIFF_RAW_MAGIC)
        return 0;
    uint32_t declared = (uint32_t)data[1] | ((uint32_t)data[2] << 8) |
                        ((uint32_t)data[3] << 16) | ((uint32_t)data[4] << 24);
    size_t available = size - 5;
    *file_size = declared <= available ? declared : available;
    *file = data + 5;
    return 1;
}

static int file_byte_swapped(const uint8_t *file, size_t size) {
    if (size < 2 || !((file[0] == 'I' && file[1] == 'I') ||
                      (file[0] == 'M' && file[1] == 'M')))
        return 0;
    const uint16_t one = 1;
    int host_little = *(const uint8_t *)&one != 0;
    int file_little = file[0] == 'I';
    return host_little != file_little;
}

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    if (!loaded) {
        load_api(&verified_api, VERIFIED_LIBRARY, 1);
        load_api(&oracle_api, ORACLE_LIBRARY, 0);
        loaded = 1;
    }
    const uint8_t *file = NULL;
    size_t file_size = 0;
    int generated = size >= TIFF_MODEL_SIZE && data[0] == TIFF_MODEL_MAGIC &&
                    data[1] == TIFF_MODEL_VERSION;
    struct tiff_model_buffer model = {0};
    if (generated) {
        struct tiff_model_api writer = {
            oracle_api.client_open, oracle_api.close, oracle_api.set,
            oracle_api.write_directory, oracle_api.write_strip,
            oracle_api.write_tile, oracle_api.compute_strip,
            oracle_api.compute_tile};
        if (!tiff_model_serialize(data, size, &writer, &model))
            mismatch("typed model serialization", data[2], size);
        file = model.data;
        file_size = model.size;
    } else if (!raw_input(data, size, &file, &file_size)) {
        /* Backward compatibility with already cached framed corpora. */
        struct fuzz_input legacy = fuzz_split(data, size);
        file = legacy.file;
        file_size = legacy.file_size;
    }
    size_t input_limit = generated ? CONFORMANCE_MODEL_INPUT
                                   : CONFORMANCE_LIMIT;
    if (!file || !file_size || file_size > input_limit) {
        tiff_model_buffer_free(&model);
        return 0;
    }
    struct fuzz_memory vm = {file, file_size, 0, 0};
    TIFF *verified = open_memory(&verified_api, &vm, generated);
    if (!verified) {
        tiff_model_buffer_free(&model);
        if (generated)
            mismatch("verified rejected generated TIFF", file_size, 0);
        return 0; /* The verified implementation is intentionally stricter. */
    }
    struct fuzz_memory om = {file, file_size, 0, 0};
    TIFF *oracle = open_memory(&oracle_api, &om, generated);
    if (!oracle) {
        verified_api.close(verified);
        tiff_model_buffer_free(&model);
        if (generated)
            mismatch("oracle rejected generated TIFF", file_size, 0);
        return 0;
    }
    uint32_t vd = verified_api.directory_count(verified);
    uint32_t od = oracle_api.directory_count(oracle);
    if (generated && vd != od)
        mismatch("DirectoryCount", vd, od);
    if (vd != od) {
        /* Imported malformed files may be accepted more liberally by the C
         * oracle.  Typed, repaired models above remain strict. */
    } else if (vd > CONFORMANCE_DIRECTORIES) {
        if (generated)
            mismatch("generated main-directory limit", vd,
                     CONFORMANCE_DIRECTORIES);
    } else {
        struct traversal traversal = {generated,
                                      file_byte_swapped(file, file_size), 0};
        for (uint32_t directory = 0; directory < vd; directory++) {
            int vr = verified_api.set_directory(verified, (tdir_t)directory);
            int orr = oracle_api.set_directory(oracle, (tdir_t)directory);
            if (!!vr != !!orr) {
                if (generated)
                    mismatch("SetDirectory", !!vr, !!orr);
                continue;
            }
            if (generated && !vr)
                mismatch("generated SetDirectory", directory, vd);
            if (vr)
                compare_current_directory(verified, oracle, &traversal, 0);
        }
    }
    oracle_api.close(oracle);
    verified_api.close(verified);
    if (vm.closed != 1 || om.closed != 1)
        abort();
    tiff_model_buffer_free(&model);
    return 0;
}

size_t LLVMFuzzerCustomMutator(uint8_t *data, size_t size, size_t max_size,
                               unsigned seed) {
    return tiff_model_mutate(data, size, max_size, seed);
}

#ifdef VTIFF_STANDALONE
int main(int argc, char **argv) {
    return fuzz_replay_main(argc, argv, LLVMFuzzerTestOneInput);
}
#endif
