/* Coverage-guided, type-correct state-machine fuzzing of the public C ABI.
 * The target deliberately never invents a variadic calling convention: legacy
 * calls use fixed known tags, while arbitrary tags go through the non-variadic
 * VTIFFGetFieldView API. */
#include "common.h"
#include <verified_tiff.h>

#define FUZZ_LIMIT ((size_t)1 << 20)

static void guarded_read(TIFF *tiff, uint64_t choice) {
    int tiled = TIFFIsTiled(tiff);
    tmsize_t amount = -1;
    uint32_t index = 0;
    unsigned operation = (unsigned)(choice % 4);
    if (operation == 0) {
        amount = TIFFScanlineSize(tiff);
    } else if (operation == 1) {
        uint32_t count = tiled ? TIFFNumberOfTiles(tiff) : TIFFNumberOfStrips(tiff);
        if (!count)
            return;
        index = (uint32_t)(choice >> 8) % count;
        amount = tiled ? TIFFTileSize(tiff) : TIFFStripSize(tiff);
    } else if (operation == 2) {
        uint32_t count = tiled ? TIFFNumberOfTiles(tiff) : TIFFNumberOfStrips(tiff);
        if (!count)
            return;
        index = (uint32_t)(choice >> 8) % count;
        if (tiled) {
            uint64_t raw = TIFFGetStrileByteCount(tiff, index);
            if (raw <= FUZZ_LIMIT)
                amount = (tmsize_t)raw;
        } else {
            amount = TIFFRawStripSize(tiff, index);
        }
    } else {
        uint32_t width = 0, height = 0;
        if (!TIFFGetField(tiff, TIFFTAG_IMAGEWIDTH, &width) ||
            !TIFFGetField(tiff, TIFFTAG_IMAGELENGTH, &height) || !width || !height)
            return;
        uint64_t pixels = (uint64_t)width * height;
        if (pixels > FUZZ_LIMIT / sizeof(uint32_t))
            return;
        size_t payload = (size_t)pixels * sizeof(uint32_t);
        uint8_t *output = (uint8_t *)malloc(payload + 32);
        if (!output)
            return;
        memset(output, 0xa5, payload + 32);
        (void)TIFFReadRGBAImage(tiff, width, height, (uint32_t *)output, 1);
        fuzz_guard(output, payload, 0xa5);
        free(output);
        return;
    }
    if (amount <= 0 || (uint64_t)amount > FUZZ_LIMIT)
        return;
    size_t payload = (size_t)amount;
    uint8_t *output = (uint8_t *)malloc(payload + 32);
    if (!output)
        return;
    memset(output, 0xa5, payload + 32);
    if (operation == 0) {
        uint32_t height = 0;
        uint16_t samples = 1, planar = PLANARCONFIG_CONTIG;
        if (TIFFGetField(tiff, TIFFTAG_IMAGELENGTH, &height) && height) {
            TIFFGetFieldDefaulted(tiff, TIFFTAG_SAMPLESPERPIXEL, &samples);
            TIFFGetFieldDefaulted(tiff, TIFFTAG_PLANARCONFIG, &planar);
            uint32_t row = (uint32_t)(choice >> 16) % height;
            uint16_t sample = planar == PLANARCONFIG_SEPARATE && samples
                                  ? (uint16_t)((choice >> 32) % samples)
                                  : 0;
            (void)TIFFReadScanline(tiff, output, row, sample);
        }
    } else if (operation == 1) {
        if (tiled)
            (void)TIFFReadEncodedTile(tiff, index, output, amount);
        else
            (void)TIFFReadEncodedStrip(tiff, index, output, amount);
    } else if (tiled) {
        (void)TIFFReadRawTile(tiff, index, output, amount);
    } else {
        (void)TIFFReadRawStrip(tiff, index, output, amount);
    }
    fuzz_guard(output, payload, 0xa5);
    free(output);
}

static void known_getter(TIFF *tiff, unsigned choice) {
    uint32_t u32 = 0;
    uint16_t u16 = 0, second = 0, count16 = 0;
    uint64_t u64 = 0, *u64s = NULL;
    float real = 0, *reals = NULL;
    void *bytes = NULL;
    uint16_t *shorts = NULL, *a = NULL, *b = NULL, *c = NULL;
    switch (choice % 14) {
    case 0: (void)TIFFGetField(tiff, TIFFTAG_IMAGEWIDTH, &u32); break;
    case 1: (void)TIFFGetField(tiff, TIFFTAG_BITSPERSAMPLE, &u16); break;
    case 2: (void)TIFFGetField(tiff, TIFFTAG_XRESOLUTION, &real); break;
    case 3: (void)TIFFGetField(tiff, TIFFTAG_YCBCRSUBSAMPLING, &u16, &second); break;
    case 4: (void)TIFFGetField(tiff, TIFFTAG_EXTRASAMPLES, &count16, &shorts); break;
    case 5: (void)TIFFGetField(tiff, TIFFTAG_SUBIFD, &count16, &u64s); break;
    case 6: (void)TIFFGetField(tiff, TIFFTAG_ICCPROFILE, &u32, &bytes); break;
    case 7: (void)TIFFGetField(tiff, TIFFTAG_EXIFIFD, &u64); break;
    case 8: (void)TIFFGetField(tiff, TIFFTAG_COLORMAP, &a, &b, &c); break;
    case 9: (void)TIFFGetField(tiff, TIFFTAG_TRANSFERFUNCTION, &a, &b, &c); break;
    case 10: (void)TIFFGetFieldDefaulted(tiff, TIFFTAG_ROWSPERSTRIP, &u32); break;
    case 11: (void)TIFFGetFieldDefaulted(tiff, TIFFTAG_REFERENCEBLACKWHITE, &reals); break;
    case 12: (void)TIFFGetFieldDefaulted(tiff, TIFFTAG_TRANSFERFUNCTION, &a, &b, &c); break;
    default: (void)TIFFGetFieldDefaulted(tiff, TIFFTAG_RESOLUTIONUNIT, &u16); break;
    }
}

static void custom_field_roundtrip(TIFF *tiff, uint16_t value) {
    const uint32_t tag = 65000;
    TIFFFieldInfo schema = {tag, 1, 1, TIFF_SHORT, FIELD_CUSTOM, 1, 0,
                            "FuzzScalar"};
    (void)TIFFMergeFieldInfo(tiff, &schema, 1);
    const TIFFField *field = TIFFFieldWithTag(tiff, tag);
    if (!field || TIFFFieldDataType(field) != TIFF_SHORT ||
        TIFFFieldReadCount(field) != 1 || TIFFFieldPassCount(field) ||
        TIFFFieldSetGetSize(field) != 2)
        return;
    if (TIFFSetField(tiff, tag, (int)value)) {
        uint16_t output = 0;
        (void)TIFFGetField(tiff, tag, &output);
        if (value & 1)
            (void)TIFFUnsetField(tiff, tag);
    }
}

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    struct fuzz_input input = fuzz_split(data, size);
    if (!input.file || !input.file_size || input.file_size > FUZZ_LIMIT)
        return 0;
    TIFFSetErrorHandler(NULL);
    TIFFSetWarningHandler(NULL);
    TIFFOpenOptions *options = TIFFOpenOptionsAlloc();
    if (!options)
        return 0;
    (void)VTIFFOpenOptionsSetLimits(options, FUZZ_LIMIT, FUZZ_LIMIT, 2000000);
    TIFFOpenOptionsSetMaxSingleMemAlloc(options, (tmsize_t)FUZZ_LIMIT);
    TIFFOpenOptionsSetMaxCumulatedMemAlloc(options, (tmsize_t)(4 * FUZZ_LIMIT));
    struct fuzz_memory memory = {input.file, input.file_size, 0, 0};
    TIFF *tiff = TIFFClientOpenExt("fuzz", "rc", &memory, fuzz_read, NULL,
                                   fuzz_seek, fuzz_close, fuzz_size, NULL, NULL,
                                   options);
    TIFFOpenOptionsFree(options);
    if (!tiff) {
        if (memory.closed)
            abort();
        return 0;
    }
    size_t cursor = 0;
    size_t operations = input.action_size ? input.action_size : 8;
    if (operations > 24)
        operations = 24;
    for (size_t i = 0; i < operations; i++) {
        uint64_t word = fuzz_word(&input, &cursor);
        switch ((unsigned)word % 10) {
        case 0: {
            static const uint32_t tags[] = {
                TIFFTAG_IMAGEWIDTH, TIFFTAG_IMAGELENGTH, TIFFTAG_BITSPERSAMPLE,
                TIFFTAG_EXTRASAMPLES, TIFFTAG_COLORMAP, TIFFTAG_TRANSFERFUNCTION,
                TIFFTAG_ICCPROFILE, TIFFTAG_SUBIFD, 65000, 65535};
            VTIFFFieldView view;
            (void)VTIFFGetFieldView(tiff, tags[(word >> 8) %
                                    (sizeof(tags) / sizeof(tags[0]))],
                                    (int)((word >> 16) & 1), &view);
            break;
        }
        case 1: known_getter(tiff, (unsigned)(word >> 8)); break;
        case 2: {
            int count = TIFFGetTagListCount(tiff);
            if (count > 0 && count <= 4096)
                (void)TIFFGetTagListEntry(tiff, (int)((word >> 8) % (unsigned)count));
            break;
        }
        case 3: {
            uint32_t tag = (uint32_t)(word >> 16) & 0xffffu;
            const TIFFField *field = TIFFFieldWithTag(tiff, tag);
            if (field) {
                (void)TIFFFieldDataType(field); (void)TIFFFieldReadCount(field);
                (void)TIFFFieldWriteCount(field); (void)TIFFFieldPassCount(field);
                (void)TIFFFieldSetGetSize(field); (void)TIFFFieldName(field);
            }
            break;
        }
        case 4: guarded_read(tiff, word >> 8); break;
        case 5: {
            uint32_t directories = TIFFNumberOfDirectories(tiff);
            if (directories && directories <= 1024)
                (void)TIFFSetDirectory(tiff, (uint16_t)((word >> 8) % directories));
            break;
        }
        case 6: (void)TIFFReadDirectory(tiff); break;
        case 7: custom_field_roundtrip(tiff, (uint16_t)(word >> 16)); break;
        case 8:
            (void)TIFFSetField(tiff, TIFFTAG_JPEGCOLORMODE,
                               (int)((word >> 8) & 1));
            (void)TIFFSetField(tiff, TIFFTAG_SGILOGDATAFMT,
                               (int)((word >> 9) & 1));
            break;
        default: {
            toff_t offset = TIFFCurrentDirOffset(tiff);
            if (offset)
                (void)TIFFSetSubDirectory(tiff, offset);
            break;
        }
        }
    }
    TIFFClose(tiff);
    if (memory.closed != 1)
        abort();
    return 0;
}

#ifdef VTIFF_STANDALONE
int main(int argc, char **argv) {
    return fuzz_replay_main(argc, argv, LLVMFuzzerTestOneInput);
}
#endif
