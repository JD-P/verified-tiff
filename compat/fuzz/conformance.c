/* Differential, coverage-guided conformance target. Both implementations are
 * loaded locally so their identical public symbols cannot interpose. The
 * verified reader may reject inputs accepted by libtiff; comparisons begin
 * only after both readers accept the same directory. */
#include "common.h"
#include <dlfcn.h>
#include <inttypes.h>

#ifndef VERIFIED_LIBRARY
#error "VERIFIED_LIBRARY must name the verified libtiff shared object"
#endif
#ifndef ORACLE_LIBRARY
#error "ORACLE_LIBRARY must name the pinned libtiff shared object"
#endif

#define CONFORMANCE_LIMIT ((size_t)1 << 20)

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
    uint32_t (*directory_count)(TIFF *);
    int (*set_directory)(TIFF *, uint16_t);
    int (*is_tiled)(TIFF *);
    uint32_t (*strip_count)(TIFF *);
    uint32_t (*tile_count)(TIFF *);
    tmsize_t (*strip_size)(TIFF *);
    tmsize_t (*tile_size)(TIFF *);
    tmsize_t (*read_strip)(TIFF *, uint32_t, void *, tmsize_t);
    tmsize_t (*read_tile)(TIFF *, uint32_t, void *, tmsize_t);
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
    LOAD(api, directory_count, "TIFFNumberOfDirectories");
    LOAD(api, set_directory, "TIFFSetDirectory");
    LOAD(api, is_tiled, "TIFFIsTiled");
    LOAD(api, strip_count, "TIFFNumberOfStrips");
    LOAD(api, tile_count, "TIFFNumberOfTiles");
    LOAD(api, strip_size, "TIFFStripSize");
    LOAD(api, tile_size, "TIFFTileSize");
    LOAD(api, read_strip, "TIFFReadEncodedStrip");
    LOAD(api, read_tile, "TIFFReadEncodedTile");
    (void)api->error_handler(NULL);
    (void)api->warning_handler(NULL);
}

static struct api verified_api, oracle_api;
static int loaded;

static void mismatch(const char *what, uint64_t verified, uint64_t oracle) {
    fprintf(stderr, "libtiff conformance mismatch: %s: verified=%" PRIu64
                    " oracle=%" PRIu64 "\n", what, verified, oracle);
    abort();
}

static TIFF *open_memory(struct api *api, struct fuzz_memory *memory) {
    TIFFOpenOptions *options = api->options_alloc();
    if (!options)
        return NULL;
    api->single_limit(options, (tmsize_t)CONFORMANCE_LIMIT);
    api->total_limit(options, (tmsize_t)(4 * CONFORMANCE_LIMIT));
    if (api->verified_limits)
        (void)api->verified_limits(options, CONFORMANCE_LIMIT,
                                   CONFORMANCE_LIMIT, 3000000);
    TIFF *result = api->client_open("conformance", "rc", memory, fuzz_read,
                                    NULL, fuzz_seek, fuzz_close, fuzz_size,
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

static void compare_u16(TIFF *verified, TIFF *oracle, uint32_t tag,
                        int defaults, const char *name) {
    uint16_t a = 0, b = 0;
    int ar = scalar_u16(&verified_api, verified, tag, &a, defaults);
    int br = scalar_u16(&oracle_api, oracle, tag, &b, defaults);
    if (!!ar != !!br)
        mismatch(name, (uint64_t)!!ar, (uint64_t)!!br);
    if (ar && a != b)
        mismatch(name, a, b);
}

static void compare_u32(TIFF *verified, TIFF *oracle, uint32_t tag,
                        int defaults, const char *name) {
    uint32_t a = 0, b = 0;
    int ar = scalar_u32(&verified_api, verified, tag, &a, defaults);
    int br = scalar_u32(&oracle_api, oracle, tag, &b, defaults);
    if (!!ar != !!br)
        mismatch(name, (uint64_t)!!ar, (uint64_t)!!br);
    if (ar && a != b)
        mismatch(name, a, b);
}

static void compare_metadata(TIFF *verified, TIFF *oracle) {
    compare_u32(verified, oracle, TIFFTAG_IMAGEWIDTH, 0, "ImageWidth");
    compare_u32(verified, oracle, TIFFTAG_IMAGELENGTH, 0, "ImageLength");
    compare_u32(verified, oracle, TIFFTAG_SUBFILETYPE, 1, "SubfileType");
    compare_u32(verified, oracle, TIFFTAG_ROWSPERSTRIP, 1, "RowsPerStrip");
    compare_u16(verified, oracle, TIFFTAG_BITSPERSAMPLE, 1, "BitsPerSample");
    compare_u16(verified, oracle, TIFFTAG_SAMPLESPERPIXEL, 1, "SamplesPerPixel");
    compare_u16(verified, oracle, TIFFTAG_COMPRESSION, 1, "Compression");
    compare_u16(verified, oracle, TIFFTAG_PHOTOMETRIC, 0, "Photometric");
    compare_u16(verified, oracle, TIFFTAG_PLANARCONFIG, 1, "PlanarConfig");
    compare_u16(verified, oracle, TIFFTAG_PREDICTOR, 1, "Predictor");
    compare_u16(verified, oracle, TIFFTAG_FILLORDER, 1, "FillOrder");
    compare_u16(verified, oracle, TIFFTAG_ORIENTATION, 1, "Orientation");
    if (!!verified_api.is_tiled(verified) != !!oracle_api.is_tiled(oracle))
        mismatch("IsTiled", !!verified_api.is_tiled(verified),
                 !!oracle_api.is_tiled(oracle));
}

static void compare_decode(TIFF *verified, TIFF *oracle, uint64_t choice) {
    int tiled = verified_api.is_tiled(verified) != 0;
    uint32_t va = tiled ? verified_api.tile_count(verified)
                        : verified_api.strip_count(verified);
    uint32_t oa = tiled ? oracle_api.tile_count(oracle)
                        : oracle_api.strip_count(oracle);
    if (va != oa)
        mismatch(tiled ? "TileCount" : "StripCount", va, oa);
    if (!va)
        return;
    tmsize_t vs = tiled ? verified_api.tile_size(verified)
                        : verified_api.strip_size(verified);
    tmsize_t os = tiled ? oracle_api.tile_size(oracle)
                        : oracle_api.strip_size(oracle);
    if (vs != os)
        mismatch(tiled ? "TileSize" : "StripSize", (uint64_t)vs, (uint64_t)os);
    if (vs <= 0 || (uint64_t)vs > CONFORMANCE_LIMIT)
        return;
    uint32_t index = (uint32_t)(choice % va);
    size_t size = (size_t)vs;
    uint8_t *a = (uint8_t *)malloc(size), *b = (uint8_t *)malloc(size);
    if (!a || !b) {
        free(a); free(b); return;
    }
    memset(a, 0xa5, size); memset(b, 0x5a, size);
    tmsize_t ar = tiled ? verified_api.read_tile(verified, index, a, vs)
                        : verified_api.read_strip(verified, index, a, vs);
    tmsize_t br = tiled ? oracle_api.read_tile(oracle, index, b, os)
                        : oracle_api.read_strip(oracle, index, b, os);
    /* Malformed streams can intentionally be rejected at different points.
     * Successful results, however, must have the same length and bytes. */
    if (ar >= 0 && br >= 0) {
        if (ar > vs || br > os)
            mismatch("decoded length exceeds buffer", (uint64_t)ar,
                     (uint64_t)br);
        if (ar != br)
            mismatch("decoded length", (uint64_t)ar, (uint64_t)br);
        if (ar > 0 && memcmp(a, b, (size_t)ar))
            mismatch("decoded bytes", index, index);
    }
    free(a); free(b);
}

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    struct fuzz_input input = fuzz_split(data, size);
    if (!input.file || !input.file_size || input.file_size > CONFORMANCE_LIMIT)
        return 0;
    if (!loaded) {
        load_api(&verified_api, VERIFIED_LIBRARY, 1);
        load_api(&oracle_api, ORACLE_LIBRARY, 0);
        loaded = 1;
    }
    struct fuzz_memory vm = {input.file, input.file_size, 0, 0};
    TIFF *verified = open_memory(&verified_api, &vm);
    if (!verified)
        return 0; /* The verified implementation is intentionally stricter. */
    struct fuzz_memory om = {input.file, input.file_size, 0, 0};
    TIFF *oracle = open_memory(&oracle_api, &om);
    if (!oracle) {
        verified_api.close(verified);
        return 0;
    }
    uint32_t vd = verified_api.directory_count(verified);
    uint32_t od = oracle_api.directory_count(oracle);
    if (vd != od)
        mismatch("DirectoryCount", vd, od);
    size_t cursor = 0;
    uint64_t choice = fuzz_word(&input, &cursor);
    if (vd > 1 && vd <= UINT16_MAX) {
        uint16_t directory = (uint16_t)(choice % vd);
        int vr = verified_api.set_directory(verified, directory);
        int orr = oracle_api.set_directory(oracle, directory);
        if (!!vr != !!orr)
            mismatch("SetDirectory", !!vr, !!orr);
    }
    compare_metadata(verified, oracle);
    compare_decode(verified, oracle, choice >> 16);
    oracle_api.close(oracle);
    verified_api.close(verified);
    if (vm.closed != 1 || om.closed != 1)
        abort();
    return 0;
}

#ifdef VTIFF_STANDALONE
int main(int argc, char **argv) {
    return fuzz_replay_main(argc, argv, LLVMFuzzerTestOneInput);
}
#endif
