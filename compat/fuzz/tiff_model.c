#include "tiff_model.h"

#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern size_t LLVMFuzzerMutate(uint8_t *, size_t, size_t);

#define MODEL_LIMIT TIFF_MODEL_FILE_LIMIT

enum recipe_offset {
    R_MAGIC = 0,
    R_VERSION = 1,
    R_PROFILE = 2,
    R_CONTAINER = 3,
    R_LAYOUT = 4,
    R_CODEC = 5,
    R_BITS = 6,
    R_FORMAT = 7,
    R_SAMPLES = 8,
    R_PHOTOMETRIC = 9,
    R_PLANAR = 10,
    R_PREDICTOR = 11,
    R_FILL = 12,
    R_ORIENTATION = 13,
    R_ALPHA = 14,
    R_WIDTH = 15,
    R_HEIGHT = 16,
    R_BLOCK = 17,
    R_DIRECTORIES = 18,
    R_FAX = 19,
    R_SUBSAMPLING = 20,
    R_QUALITY = 21,
    R_WEBP = 22,
    R_LERC = 23,
    R_PATTERN = 24,
    R_METADATA = 25,
    R_SEED = 26
};

enum model_profile {
    PROFILE_GENERIC = 0,
    PROFILE_PREDICTOR2,
    PROFILE_PREDICTOR3,
    PROFILE_PALETTE,
    PROFILE_ALPHA,
    PROFILE_FAX3,
    PROFILE_FAX4,
    PROFILE_JPEG,
    PROFILE_WEBP,
    PROFILE_LERC,
    PROFILE_LOGLUV,
    PROFILE_COMPLEX,
    PROFILE_FLOAT,
    PROFILE_LERC_DEPTH,
    PROFILE_RLE,
    PROFILE_COLOR,
    PROFILE_YCBCR,
    PROFILE_COUNT
};

struct model_memory {
    uint8_t *data;
    size_t size;
    size_t capacity;
    size_t position;
    unsigned closed;
};

struct model_page {
    uint32_t width;
    uint32_t height;
    uint32_t block;
    uint16_t compression;
    uint16_t bits;
    uint16_t samples;
    uint16_t photometric;
    uint16_t planar;
    uint16_t predictor;
    uint16_t fill;
    uint16_t orientation;
    uint16_t sample_format;
    uint16_t extra_count;
    uint16_t extra_value;
    uint16_t t4_options;
    uint16_t ycbcr_h;
    uint16_t ycbcr_v;
    uint16_t jpeg_quality;
    uint16_t webp_lossless;
    uint16_t webp_exact;
    uint16_t lerc_wrapper;
    double lerc_error;
    uint8_t tiled;
    uint8_t writer_byte_swapped;
    uint8_t profile;
    uint8_t pattern;
    uint8_t metadata;
};

static int model_reserve(struct model_memory *memory, size_t needed) {
    if (needed > MODEL_LIMIT)
        return 0;
    if (needed <= memory->capacity)
        return 1;
    size_t capacity = memory->capacity ? memory->capacity : 4096;
    while (capacity < needed) {
        if (capacity > MODEL_LIMIT / 2) {
            capacity = MODEL_LIMIT;
            break;
        }
        capacity *= 2;
    }
    uint8_t *next = (uint8_t *)realloc(memory->data, capacity);
    if (!next)
        return 0;
    if (capacity > memory->capacity)
        memset(next + memory->capacity, 0, capacity - memory->capacity);
    memory->data = next;
    memory->capacity = capacity;
    return 1;
}

static tmsize_t model_read(thandle_t opaque, void *output,
                           tmsize_t requested) {
    struct model_memory *memory = (struct model_memory *)opaque;
    if (!memory || requested < 0 || memory->position > memory->size)
        return -1;
    size_t count = (size_t)requested;
    size_t remaining = memory->size - memory->position;
    if (count > remaining)
        count = remaining;
    if (count && !output)
        return -1;
    if (count)
        memcpy(output, memory->data + memory->position, count);
    memory->position += count;
    return (tmsize_t)count;
}

static tmsize_t model_write(thandle_t opaque, void *input,
                            tmsize_t requested) {
    struct model_memory *memory = (struct model_memory *)opaque;
    if (!memory || requested < 0 || (requested && !input))
        return -1;
    size_t count = (size_t)requested;
    if (count > MODEL_LIMIT || memory->position > MODEL_LIMIT - count) {
        if (getenv("VTIFF_FUZZ_VERBOSE"))
            fprintf(stderr, "model write limit: position=%zu count=%zu\n",
                    memory->position, count);
        return -1;
    }
    size_t end = memory->position + count;
    if (!model_reserve(memory, end)) {
        if (getenv("VTIFF_FUZZ_VERBOSE"))
            fprintf(stderr, "model write allocation: end=%zu\n", end);
        return -1;
    }
    if (count)
        memcpy(memory->data + memory->position, input, count);
    memory->position = end;
    if (memory->size < end)
        memory->size = end;
    return requested;
}

static toff_t model_seek(thandle_t opaque, toff_t offset, int origin) {
    struct model_memory *memory = (struct model_memory *)opaque;
    if (!memory)
        return (toff_t)-1;
    uint64_t base;
    if (origin == SEEK_SET)
        base = 0;
    else if (origin == SEEK_CUR)
        base = memory->position;
    else if (origin == SEEK_END)
        base = memory->size;
    else
        return (toff_t)-1;
    if (offset > UINT64_MAX - base)
        return (toff_t)-1;
    uint64_t next = base + offset;
    if (next > MODEL_LIMIT || !model_reserve(memory, (size_t)next))
        return (toff_t)-1;
    if ((size_t)next > memory->size) {
        memset(memory->data + memory->size, 0, (size_t)next - memory->size);
        memory->size = (size_t)next;
    }
    memory->position = (size_t)next;
    return (toff_t)next;
}

static toff_t model_size(thandle_t opaque) {
    struct model_memory *memory = (struct model_memory *)opaque;
    return memory ? (toff_t)memory->size : 0;
}

static int model_close(thandle_t opaque) {
    struct model_memory *memory = (struct model_memory *)opaque;
    if (memory)
        memory->closed++;
    return 0;
}

static uint8_t selector(const uint8_t *recipe, size_t at, unsigned count) {
    return (uint8_t)(recipe[at] % count);
}

static void configure_color_layout(const uint8_t *recipe,
                                   struct model_page *page) {
    unsigned choices = page->samples >= 3 ? 3 : 2;
    unsigned photo = selector(recipe, R_PHOTOMETRIC, choices);
    page->photometric = photo == 0 ? PHOTOMETRIC_MINISBLACK
                        : photo == 1 ? PHOTOMETRIC_MINISWHITE
                                     : PHOTOMETRIC_RGB;
    uint16_t base = page->photometric == PHOTOMETRIC_RGB ? 3 : 1;
    if (page->samples > base) {
        page->extra_count = (uint16_t)(page->samples - base);
        page->extra_value = EXTRASAMPLE_UNSPECIFIED;
    }
}

static void normalize_page(const uint8_t *recipe, unsigned ordinal,
                           struct model_page *page) {
    static const uint32_t widths[] = {1, 7, 17, 31};
    static const uint32_t heights[] = {1, 5, 19, 33};
    static const uint32_t strip_rows[] = {1, 3, 8, 17};
    static const uint32_t tile_sizes[] = {16, 32};
    static const uint16_t generic_codecs[] = {
        COMPRESSION_NONE, COMPRESSION_PACKBITS, COMPRESSION_LZW,
        COMPRESSION_ADOBE_DEFLATE, COMPRESSION_DEFLATE, COMPRESSION_ZSTD};
    static const uint16_t predicted_codecs[] = {
        COMPRESSION_LZW, COMPRESSION_ADOBE_DEFLATE, COMPRESSION_DEFLATE,
        COMPRESSION_ZSTD};
    static const uint16_t fp_codecs[] = {
        COMPRESSION_LZW, COMPRESSION_ADOBE_DEFLATE, COMPRESSION_DEFLATE,
        COMPRESSION_ZSTD};
    /* PackBits is intentionally absent.  See the documented rejection class
     * packbits-subsampled-ycbcr-row-crossing: libtiff's generic writer may
     * emit packets that cross the verified adapter's clump-row boundary. */
    static const uint16_t ycbcr_codecs[] = {
        COMPRESSION_NONE, COMPRESSION_LZW, COMPRESSION_ADOBE_DEFLATE,
        COMPRESSION_DEFLATE, COMPRESSION_ZSTD};
    static const uint16_t word_bits[] = {8, 16, 32, 64};
    static const uint16_t float_bits[] = {16, 24, 32, 64};
    static const uint16_t lerc_bits[] = {8, 8, 16, 16, 32, 32, 32, 64};
    static const uint16_t lerc_formats[] = {
        SAMPLEFORMAT_UINT, SAMPLEFORMAT_INT, SAMPLEFORMAT_UINT,
        SAMPLEFORMAT_INT, SAMPLEFORMAT_UINT, SAMPLEFORMAT_INT,
        SAMPLEFORMAT_IEEEFP, SAMPLEFORMAT_IEEEFP};
    memset(page, 0, sizeof(*page));
    page->profile = selector(recipe, R_PROFILE, PROFILE_COUNT);
    const uint16_t one = 1;
    int host_little = *(const uint8_t *)&one != 0;
    int file_little = (recipe[R_CONTAINER] & 2u) == 0;
    page->writer_byte_swapped = host_little != file_little;
    page->tiled = selector(recipe, R_LAYOUT, 2);
    page->width = widths[(selector(recipe, R_WIDTH, 4) + ordinal) % 4];
    page->height = heights[(selector(recipe, R_HEIGHT, 4) + ordinal) % 4];
    page->block = page->tiled ? tile_sizes[selector(recipe, R_BLOCK, 2)]
                              : strip_rows[selector(recipe, R_BLOCK, 4)];
    page->planar = selector(recipe, R_PLANAR, 2) ? PLANARCONFIG_SEPARATE
                                                 : PLANARCONFIG_CONTIG;
    page->predictor = PREDICTOR_NONE;
    page->fill = selector(recipe, R_FILL, 2) ? FILLORDER_LSB2MSB
                                             : FILLORDER_MSB2LSB;
    page->orientation = (uint16_t)(1 + selector(recipe, R_ORIENTATION, 8));
    page->sample_format = SAMPLEFORMAT_UINT;
    page->photometric = PHOTOMETRIC_MINISBLACK;
    page->pattern = recipe[R_PATTERN];
    page->metadata = recipe[R_METADATA];

    switch (page->profile) {
    case PROFILE_GENERIC:
        page->compression = generic_codecs[selector(recipe, R_CODEC, 6)];
        page->bits = (uint16_t)(1 + selector(recipe, R_BITS, 64));
        page->samples = (uint16_t)(1 + selector(recipe, R_SAMPLES, 64));
        page->sample_format = (uint16_t[]){SAMPLEFORMAT_UINT,
                                          SAMPLEFORMAT_INT,
                                          SAMPLEFORMAT_VOID}
                                         [selector(recipe, R_FORMAT, 3)];
        configure_color_layout(recipe, page);
        break;
    case PROFILE_PREDICTOR2:
        page->compression = predicted_codecs[selector(recipe, R_CODEC, 4)];
        page->bits = word_bits[selector(recipe, R_BITS, 4)];
        page->samples = (uint16_t)(1 + selector(recipe, R_SAMPLES, 64));
        page->sample_format = (uint16_t[]){SAMPLEFORMAT_UINT, SAMPLEFORMAT_INT,
                                          SAMPLEFORMAT_IEEEFP}
                                         [selector(recipe, R_FORMAT, 3)];
        if (page->sample_format == SAMPLEFORMAT_IEEEFP && page->bits == 8)
            page->bits = 16;
        page->predictor = PREDICTOR_HORIZONTAL;
        configure_color_layout(recipe, page);
        break;
    case PROFILE_PREDICTOR3:
        page->compression = fp_codecs[selector(recipe, R_CODEC, 4)];
        page->bits = float_bits[selector(recipe, R_BITS, 4)];
        page->samples = (uint16_t)(1 + selector(recipe, R_SAMPLES, 64));
        page->sample_format = SAMPLEFORMAT_IEEEFP;
        page->predictor = PREDICTOR_FLOATINGPOINT;
        configure_color_layout(recipe, page);
        break;
    case PROFILE_PALETTE:
        page->compression = generic_codecs[selector(recipe, R_CODEC, 6)];
        page->bits = (uint16_t[]){1, 2, 4, 8}[selector(recipe, R_BITS, 4)];
        page->samples = 1;
        page->photometric = PHOTOMETRIC_PALETTE;
        page->planar = PLANARCONFIG_CONTIG;
        break;
    case PROFILE_ALPHA:
        page->compression = generic_codecs[selector(recipe, R_CODEC, 6)];
        page->bits = (uint16_t[]){1, 2, 4, 8, 16}
                                      [selector(recipe, R_BITS, 5)];
        page->samples = selector(recipe, R_SAMPLES, 2) ? 4 : 2;
        page->photometric = page->samples == 4 ? PHOTOMETRIC_RGB
                                                : PHOTOMETRIC_MINISBLACK;
        page->extra_count = 1;
        page->extra_value = selector(recipe, R_ALPHA, 2)
                                ? EXTRASAMPLE_UNASSALPHA
                                : EXTRASAMPLE_ASSOCALPHA;
        if ((page->compression == COMPRESSION_LZW ||
             page->compression == COMPRESSION_ADOBE_DEFLATE ||
             page->compression == COMPRESSION_DEFLATE) &&
            (page->bits == 8 || page->bits == 16) &&
            selector(recipe, R_PREDICTOR, 2))
            page->predictor = PREDICTOR_HORIZONTAL;
        break;
    case PROFILE_FAX3:
    case PROFILE_FAX4:
        page->compression = page->profile == PROFILE_FAX3
                                ? COMPRESSION_CCITTFAX3
                                : COMPRESSION_CCITTFAX4;
        page->bits = 1;
        page->samples = 1;
        page->photometric = selector(recipe, R_PHOTOMETRIC, 2)
                                ? PHOTOMETRIC_MINISBLACK
                                : PHOTOMETRIC_MINISWHITE;
        page->planar = PLANARCONFIG_CONTIG;
        page->t4_options = (uint16_t[]){0, GROUP3OPT_2DENCODING,
                                       GROUP3OPT_FILLBITS,
                                       GROUP3OPT_2DENCODING | GROUP3OPT_FILLBITS}
                                      [selector(recipe, R_FAX, 4)];
        break;
    case PROFILE_RLE:
        page->compression = COMPRESSION_CCITTRLE;
        page->bits = 1;
        page->samples = 1;
        page->photometric = selector(recipe, R_PHOTOMETRIC, 2)
                                ? PHOTOMETRIC_MINISBLACK
                                : PHOTOMETRIC_MINISWHITE;
        page->planar = PLANARCONFIG_CONTIG;
        break;
    case PROFILE_COLOR:
        page->compression = generic_codecs[selector(recipe, R_CODEC, 6)];
        page->bits = selector(recipe, R_BITS, 2) ? 16 : 8;
        page->sample_format = SAMPLEFORMAT_UINT;
        if (selector(recipe, R_PHOTOMETRIC, 2)) {
            page->photometric = PHOTOMETRIC_CIELAB;
            page->samples = 3;
        } else {
            page->photometric = PHOTOMETRIC_SEPARATED;
            page->samples = 4;
        }
        break;
    case PROFILE_YCBCR: {
        static const uint16_t subsampling[][2] = {
            {1, 1}, {1, 2}, {1, 4}, {2, 1}, {2, 2},
            {2, 4}, {4, 1}, {4, 2}, {4, 4}};
        unsigned sub = selector(recipe, R_SUBSAMPLING, 9);
        page->compression = ycbcr_codecs[selector(recipe, R_CODEC, 5)];
        page->bits = 8;
        page->samples = 3;
        page->sample_format = SAMPLEFORMAT_UINT;
        page->photometric = PHOTOMETRIC_YCBCR;
        page->planar = PLANARCONFIG_CONTIG;
        page->ycbcr_h = subsampling[sub][0];
        page->ycbcr_v = subsampling[sub][1];
        if (!page->tiled)
            page->block = (uint32_t[]){4, 8, 12, 20}
                                        [selector(recipe, R_BLOCK, 4)];
        break;
    }
    case PROFILE_JPEG: {
        static const uint16_t subsampling[][2] = {
            {1, 1}, {2, 1}, {1, 2}, {2, 2}, {4, 1}, {1, 4}};
        unsigned sub = selector(recipe, R_SUBSAMPLING, 6);
        page->compression = COMPRESSION_JPEG;
        page->bits = 8;
        page->samples = selector(recipe, R_SAMPLES, 2) ? 3 : 1;
        page->photometric = page->samples == 1 ? PHOTOMETRIC_MINISBLACK
                                                : PHOTOMETRIC_YCBCR;
        page->planar = PLANARCONFIG_CONTIG;
        page->fill = FILLORDER_MSB2LSB;
        page->ycbcr_h = subsampling[sub][0];
        page->ycbcr_v = subsampling[sub][1];
        page->jpeg_quality = (uint16_t)(25 + 10 * selector(recipe, R_QUALITY, 7));
        /* libtiff's JPEG writer requires strile dimensions to cover complete
         * 8x8 sampling units.  Tiles also have TIFF's 16-pixel multiple. */
        page->block = 16;
        if (page->block < 8u * page->ycbcr_h)
            page->block = (uint32_t)(8u * page->ycbcr_h);
        if (page->block < 8u * page->ycbcr_v)
            page->block = (uint32_t)(8u * page->ycbcr_v);
        break;
    }
    case PROFILE_WEBP:
        page->compression = COMPRESSION_WEBP;
        page->bits = 8;
        page->samples = selector(recipe, R_SAMPLES, 2) ? 4 : 3;
        page->photometric = PHOTOMETRIC_RGB;
        page->planar = PLANARCONFIG_CONTIG;
        page->fill = FILLORDER_MSB2LSB;
        page->webp_lossless = selector(recipe, R_WEBP, 2);
        page->webp_exact = selector(recipe, R_PREDICTOR, 2);
        page->jpeg_quality = (uint16_t)(25 * selector(recipe, R_QUALITY, 5));
        if (page->samples == 4) {
            page->extra_count = 1;
            page->extra_value = selector(recipe, R_ALPHA, 2)
                                    ? EXTRASAMPLE_UNASSALPHA
                                    : EXTRASAMPLE_ASSOCALPHA;
        }
        break;
    case PROFILE_LERC:
    case PROFILE_LERC_DEPTH: {
        unsigned kind = selector(recipe, R_FORMAT, 8);
        page->compression = COMPRESSION_LERC;
        page->bits = lerc_bits[kind];
        page->sample_format = lerc_formats[kind];
        page->samples = page->profile == PROFILE_LERC_DEPTH
            ? (uint16_t)(1 + selector(recipe, R_SAMPLES, 64))
            : (uint16_t[]){1, 3, 4}[selector(recipe, R_SAMPLES, 3)];
        if (page->profile == PROFILE_LERC_DEPTH) {
            page->width = 31;
            page->height = 33;
        }
        configure_color_layout(recipe, page);
        if (page->profile == PROFILE_LERC && page->samples == 4 &&
            selector(recipe, R_ALPHA, 2)) {
            page->photometric = PHOTOMETRIC_RGB;
            page->extra_count = 1;
            page->extra_value = EXTRASAMPLE_UNASSALPHA;
        }
        page->lerc_wrapper = selector(recipe, R_LERC, 3);
        page->lerc_error = (double[]){0.0, 0.5, 2.0}
                                      [selector(recipe, R_QUALITY, 3)];
        page->fill = FILLORDER_MSB2LSB;
        break;
    }
    case PROFILE_LOGLUV:
        page->compression = COMPRESSION_SGILOG;
        page->bits = 16;
        page->samples = 3;
        page->sample_format = SAMPLEFORMAT_INT;
        page->photometric = PHOTOMETRIC_LOGLUV;
        page->planar = PLANARCONFIG_CONTIG;
        page->fill = FILLORDER_MSB2LSB;
        break;
    case PROFILE_COMPLEX:
        page->compression = generic_codecs[selector(recipe, R_CODEC, 6)];
        page->samples = (uint16_t)(1 + selector(recipe, R_SAMPLES, 64));
        page->sample_format = selector(recipe, R_FORMAT, 2)
                                  ? SAMPLEFORMAT_COMPLEXIEEEFP
                                  : SAMPLEFORMAT_COMPLEXINT;
        page->bits = page->sample_format == SAMPLEFORMAT_COMPLEXIEEEFP
            ? (uint16_t[]){64, 128}[selector(recipe, R_BITS, 2)]
            : (uint16_t[]){32, 64, 128}[selector(recipe, R_BITS, 3)];
        configure_color_layout(recipe, page);
        break;
    default:
        page->compression = generic_codecs[selector(recipe, R_CODEC, 6)];
        page->bits = float_bits[selector(recipe, R_BITS, 4)];
        page->samples = (uint16_t)(1 + selector(recipe, R_SAMPLES, 64));
        page->sample_format = SAMPLEFORMAT_IEEEFP;
        configure_color_layout(recipe, page);
        break;
    }
}

static int set_common_fields(TIFF *tiff, const struct tiff_model_api *api,
                             const struct model_page *page, unsigned ordinal,
                             unsigned main_total, uint16_t subifd_count,
                             toff_t *subifd_offsets, int reduced) {
#define SET(TAG, VALUE) do { if (!api->set(tiff, (TAG), (VALUE))) return 0; } while (0)
    SET(TIFFTAG_IMAGEWIDTH, page->width);
    SET(TIFFTAG_IMAGELENGTH, page->height);
    SET(TIFFTAG_COMPRESSION, page->compression);
    SET(TIFFTAG_PHOTOMETRIC, page->photometric);
    SET(TIFFTAG_PLANARCONFIG, page->planar);
    SET(TIFFTAG_ORIENTATION, page->orientation);
    SET(TIFFTAG_FILLORDER, page->fill);
    if (page->profile != PROFILE_LOGLUV) {
        SET(TIFFTAG_BITSPERSAMPLE, page->bits);
        SET(TIFFTAG_SAMPLESPERPIXEL, page->samples);
        SET(TIFFTAG_SAMPLEFORMAT, page->sample_format);
    }
    if (page->tiled) {
        SET(TIFFTAG_TILEWIDTH, page->block);
        SET(TIFFTAG_TILELENGTH, page->block);
    } else {
        SET(TIFFTAG_ROWSPERSTRIP, page->block);
    }
    if (page->predictor != PREDICTOR_NONE)
        SET(TIFFTAG_PREDICTOR, page->predictor);
    if (page->extra_count) {
        uint16_t extras[64];
        if (page->extra_count > 64)
            return 0;
        for (uint16_t i = 0; i < page->extra_count; i++)
            extras[i] = page->extra_value;
        if (!api->set(tiff, TIFFTAG_EXTRASAMPLES, page->extra_count, extras))
            return 0;
    }
    if (page->profile == PROFILE_PALETTE) {
        uint16_t red[256], green[256], blue[256];
        unsigned count = 1u << page->bits;
        for (unsigned i = 0; i < count; i++) {
            red[i] = (uint16_t)(i * 65535u / (count - 1u));
            green[i] = (uint16_t)((count - 1u - i) * 65535u / (count - 1u));
            blue[i] = (uint16_t)((i * 257u + 12345u) & 0xffffu);
        }
        if (!api->set(tiff, TIFFTAG_COLORMAP, red, green, blue))
            return 0;
    }
    if (page->profile == PROFILE_FAX3)
        SET(TIFFTAG_GROUP3OPTIONS, (uint32_t)page->t4_options);
    if (page->profile == PROFILE_FAX4)
        SET(TIFFTAG_GROUP4OPTIONS, (uint32_t)0);
    if (page->profile == PROFILE_JPEG) {
        SET(TIFFTAG_JPEGQUALITY, (int)page->jpeg_quality);
        SET(TIFFTAG_JPEGCOLORMODE, (int)JPEGCOLORMODE_RGB);
        if (page->samples == 3 &&
            !api->set(tiff, TIFFTAG_YCBCRSUBSAMPLING, page->ycbcr_h,
                      page->ycbcr_v))
            return 0;
    }
    if (page->profile == PROFILE_YCBCR &&
        !api->set(tiff, TIFFTAG_YCBCRSUBSAMPLING, page->ycbcr_h,
                  page->ycbcr_v))
        return 0;
    if (page->profile == PROFILE_COLOR &&
        page->photometric == PHOTOMETRIC_SEPARATED)
        SET(TIFFTAG_INKSET, INKSET_CMYK);
    if (page->profile == PROFILE_WEBP) {
        SET(TIFFTAG_WEBP_LEVEL, (int)page->jpeg_quality);
        SET(TIFFTAG_WEBP_LOSSLESS, (int)page->webp_lossless);
        SET(TIFFTAG_WEBP_LOSSLESS_EXACT, (int)page->webp_exact);
    }
    if (page->profile == PROFILE_LERC ||
        page->profile == PROFILE_LERC_DEPTH) {
        SET(TIFFTAG_LERC_VERSION, (int)LERC_VERSION_2_4);
        SET(TIFFTAG_LERC_ADD_COMPRESSION, (int)page->lerc_wrapper);
        SET(TIFFTAG_LERC_MAXZERROR, page->lerc_error);
    }
    if (page->profile == PROFILE_LOGLUV)
        SET(TIFFTAG_SGILOGDATAFMT, (int)SGILOGDATAFMT_RAW);
    SET(TIFFTAG_SUBFILETYPE, reduced ? FILETYPE_REDUCEDIMAGE : 0u);
    if (main_total)
        if (!api->set(tiff, TIFFTAG_PAGENUMBER, (int)ordinal,
                      (int)main_total))
            return 0;
    if (page->metadata & 1u) {
        SET(TIFFTAG_SOFTWARE, "verified-tiff model fuzzer");
        SET(TIFFTAG_ARTIST, "differential oracle");
        SET(TIFFTAG_IMAGEDESCRIPTION, "typed AST mutation");
        SET(TIFFTAG_DATETIME, "2026:11:30 00:00:00");
    }
    if (page->metadata & 2u) {
        SET(TIFFTAG_XRESOLUTION, 300.0);
        SET(TIFFTAG_YRESOLUTION, 150.0);
        SET(TIFFTAG_RESOLUTIONUNIT, RESUNIT_INCH);
    }
    if (page->metadata & 4u) {
        static const uint8_t profile[] = {0, 'I', 'C', 'C', 0xff, 0, 1, 2};
        if (!api->set(tiff, TIFFTAG_ICCPROFILE, (uint32_t)sizeof(profile),
                      (void *)profile))
            return 0;
    }
    if (subifd_count &&
        !api->set(tiff, TIFFTAG_SUBIFD, subifd_count, subifd_offsets))
        return 0;
#undef SET
    return 1;
}

static uint64_t sample_word(uint32_t x, uint32_t y, uint16_t sample,
                            unsigned ordinal, uint8_t pattern) {
    uint64_t value = (uint64_t)x * UINT64_C(0x9e3779b1) ^
                     (uint64_t)y * UINT64_C(0x85ebca77) ^
                     (uint64_t)sample * UINT64_C(0xc2b2ae3d) ^
                     (uint64_t)ordinal * UINT64_C(0x27d4eb2f) ^ pattern;
    value ^= value >> 29;
    value *= UINT64_C(0xbf58476d1ce4e5b9);
    value ^= value >> 31;
    return value;
}

static void put_packed(uint8_t *row, size_t bit, unsigned bits,
                       uint64_t value) {
    for (unsigned i = 0; i < bits; i++) {
        unsigned shift = bits - 1u - i;
        if ((value >> shift) & 1u)
            row[(bit + i) / 8] |= (uint8_t)(1u << (7u - (bit + i) % 8));
    }
}

static void fill_block(uint8_t *block, size_t length,
                       const struct model_page *page, uint32_t x0, uint32_t y0,
                       uint32_t width, uint32_t rows, uint16_t plane,
                       unsigned ordinal) {
    memset(block, 0, length);
    if (page->profile == PROFILE_LOGLUV) {
        for (uint32_t y = 0; y < rows; y++)
            for (uint32_t x = 0; x < width; x++) {
                uint32_t value = (uint32_t)sample_word(x0 + x, y0 + y, 0,
                                                       ordinal, page->pattern);
                memcpy(block + ((size_t)y * width + x) * 4, &value, 4);
            }
        return;
    }
    if (page->profile == PROFILE_WEBP) {
        for (uint32_t y = 0; y < rows; y++)
            for (uint32_t x = 0; x < width; x++) {
                size_t pixel = ((size_t)y * width + x) * page->samples;
                uint64_t value = sample_word(x0 + x, y0 + y, 0, ordinal,
                                             page->pattern);
                uint8_t alpha = (uint8_t)(value >> 32);
                if (((x0 + x) + 3u * (y0 + y) + ordinal + page->pattern) %
                        5u == 0)
                    alpha = 0;
                else if (!alpha)
                    alpha = 1;
                for (uint16_t c = 0; c < 3; c++) {
                    uint8_t color = (uint8_t)(value >> (8u * c));
                    if (page->samples == 4 &&
                        page->extra_value == EXTRASAMPLE_ASSOCALPHA)
                        color = (uint8_t)(((unsigned)color * alpha + 127u) /
                                          255u);
                    block[pixel + c] = color;
                }
                if (page->samples == 4)
                    block[pixel + 3] = alpha;
            }
        return;
    }
    if (page->profile == PROFILE_JPEG) {
        /* Keep chroma neutral so libjpeg's fancy chroma upsampler and the
         * verified decoder's documented nearest-neighbour policy have the
         * same reference signal.  Luma still varies across every MCU. */
        for (uint32_t y = 0; y < rows; y++)
            for (uint32_t x = 0; x < width; x++) {
                uint8_t luma = (uint8_t)((13u * (x0 + x) +
                                          29u * (y0 + y) +
                                          17u * ordinal + page->pattern) &
                                         0xffu);
                for (uint16_t c = 0; c < page->samples; c++)
                    block[((size_t)y * width + x) * page->samples + c] = luma;
            }
        return;
    }
    uint16_t in_plane = page->planar == PLANARCONFIG_SEPARATE ? 1
                                                               : page->samples;
    size_t row_bits = (size_t)width * in_plane * page->bits;
    size_t stride = (row_bits + 7) / 8;
    for (uint32_t y = 0; y < rows; y++) {
        uint8_t *row = block + (size_t)y * stride;
        for (uint32_t x = 0; x < width; x++)
            for (uint16_t c = 0; c < in_plane; c++) {
                uint16_t sample = page->planar == PLANARCONFIG_SEPARATE
                                      ? plane : c;
                uint64_t value = sample_word(
                    page->profile == PROFILE_LERC ? 0 : x0 + x,
                    page->profile == PROFILE_LERC ? 0 : y0 + y,
                    sample, ordinal, page->pattern);
                size_t index = (size_t)x * in_plane + c;
                if (page->bits < 8 || page->bits % 8) {
                    put_packed(row, index * page->bits, page->bits, value);
                } else {
                    size_t bytes = page->bits / 8;
                    uint8_t *out = row + index * bytes;
                    if (page->sample_format == SAMPLEFORMAT_IEEEFP &&
                        page->bits == 32) {
                        float real = (float)((int32_t)(value & 0xffff) - 32768) /
                                     257.0f;
                        memcpy(out, &real, sizeof(real));
                    } else if (page->sample_format == SAMPLEFORMAT_IEEEFP &&
                               page->bits == 64) {
                        double real = (double)((int32_t)(value & 0xffffff) -
                                               0x800000) / 65537.0;
                        memcpy(out, &real, sizeof(real));
                    } else {
                        for (size_t b = 0; b < bytes; b++)
                            out[b] = b < sizeof(value)
                                ? (uint8_t)(value >> (8 * b)) : 0;
                    }
                    if ((page->profile == PROFILE_LERC ||
                         page->profile == PROFILE_LERC_DEPTH) &&
                        page->writer_byte_swapped && bytes > 1)
                        for (size_t left = 0, right = bytes - 1;
                             left < right; left++, right--) {
                            uint8_t temporary = out[left];
                            out[left] = out[right];
                            out[right] = temporary;
                        }
                }
            }
    }
}

static size_t ycbcr_block_size(const struct model_page *page, uint32_t width,
                               uint32_t rows) {
    size_t across = (width + page->ycbcr_h - 1u) / page->ycbcr_h;
    size_t down = (rows + page->ycbcr_v - 1u) / page->ycbcr_v;
    size_t samples = (size_t)page->ycbcr_h * page->ycbcr_v + 2u;
    if (across > MODEL_LIMIT / samples ||
        down > MODEL_LIMIT / (across * samples))
        return 0;
    return across * down * samples;
}

static void fill_ycbcr_block(uint8_t *block, size_t length,
                             const struct model_page *page, uint32_t x0,
                             uint32_t y0, uint32_t width, uint32_t rows,
                             unsigned ordinal) {
    size_t at = 0;
    for (uint32_t y = 0; y < rows; y += page->ycbcr_v)
        for (uint32_t x = 0; x < width; x += page->ycbcr_h) {
            for (uint16_t dy = 0; dy < page->ycbcr_v; dy++)
                for (uint16_t dx = 0; dx < page->ycbcr_h; dx++) {
                    uint64_t value = sample_word(x0 + x + dx, y0 + y + dy,
                                                 0, ordinal, page->pattern);
                    if (at < length)
                        block[at++] = (uint8_t)value;
                }
            uint64_t chroma = sample_word(x0 + x, y0 + y, 1, ordinal,
                                          page->pattern);
            if (at < length)
                block[at++] = (uint8_t)(chroma >> 8);
            if (at < length)
                block[at++] = (uint8_t)(chroma >> 24);
        }
    if (at != length)
        memset(block + at, 0, length - at);
}

static int write_pixels(TIFF *tiff, const struct tiff_model_api *api,
                        const struct model_page *page, unsigned ordinal) {
    uint32_t storage_width = page->tiled ? page->block : page->width;
    uint32_t storage_rows = page->block;
    uint16_t in_plane = page->planar == PLANARCONFIG_SEPARATE ? 1
                                                               : page->samples;
    size_t stride = 0;
    if (page->profile == PROFILE_YCBCR) {
        /* Packed YCbCr is stored in h*v luma + Cb + Cr clumps, not as
         * width*samples scanlines. */
    } else if (page->profile == PROFILE_LOGLUV)
        stride = (size_t)storage_width * 4;
    else {
        uint64_t row_bits = (uint64_t)storage_width * in_plane * page->bits;
        if (row_bits > SIZE_MAX - 7)
            return 0;
        stride = (size_t)((row_bits + 7) / 8);
    }
    size_t capacity = page->profile == PROFILE_YCBCR
        ? ycbcr_block_size(page, storage_width, storage_rows)
        : (stride && storage_rows <= MODEL_LIMIT / stride
               ? stride * storage_rows : 0);
    if (!capacity)
        return 0;
    uint8_t *block = (uint8_t *)malloc(capacity);
    if (!block)
        return 0;
    uint16_t planes = page->planar == PLANARCONFIG_SEPARATE ? page->samples : 1;
    int okay = 1;
    for (uint16_t plane = 0; plane < planes && okay; plane++)
        for (uint32_t y0 = 0; y0 < page->height && okay; y0 += page->block)
            for (uint32_t x0 = 0;
                 x0 < (page->tiled ? page->width : 1u) && okay;
                 x0 += page->block) {
                uint32_t rows = page->tiled
                                    ? page->block
                                    : (page->height - y0 < page->block
                                           ? page->height - y0 : page->block);
                size_t used = page->profile == PROFILE_YCBCR
                    ? ycbcr_block_size(page, storage_width, rows)
                    : stride * rows;
                if (!used || used > capacity) {
                    okay = 0;
                    break;
                }
                if (page->profile == PROFILE_YCBCR)
                    fill_ycbcr_block(block, used, page, x0, y0,
                                     storage_width, rows, ordinal);
                else
                    fill_block(block, used, page, x0, y0, storage_width, rows,
                               plane, ordinal);
                uint32_t index = page->tiled
                    ? api->compute_tile(tiff, x0, y0, 0, plane)
                    : api->compute_strip(tiff, y0, plane);
                tmsize_t result = page->tiled
                    ? api->write_tile(tiff, index, block, (tmsize_t)used)
                    : api->write_strip(tiff, index, block, (tmsize_t)used);
                if (result != (tmsize_t)used)
                    okay = 0;
            }
    free(block);
    return okay;
}

static int write_page(TIFF *tiff, const struct tiff_model_api *api,
                      const uint8_t *recipe, unsigned ordinal,
                      unsigned main_total, uint16_t subifd_count,
                      toff_t *subifd_offsets, int reduced) {
    struct model_page page;
    normalize_page(recipe, ordinal, &page);
    if (!set_common_fields(tiff, api, &page, ordinal, main_total,
                           subifd_count, subifd_offsets, reduced) ||
        !write_pixels(tiff, api, &page, ordinal) ||
        !api->write_directory(tiff))
        return 0;
    return 1;
}

int tiff_model_serialize(const uint8_t *recipe, size_t recipe_size,
                         const struct tiff_model_api *api,
                         struct tiff_model_buffer *output) {
    if (!recipe || recipe_size < TIFF_MODEL_SIZE || !api || !output ||
        recipe[R_MAGIC] != TIFF_MODEL_MAGIC ||
        recipe[R_VERSION] != TIFF_MODEL_VERSION)
        return 0;
    memset(output, 0, sizeof(*output));
    struct model_memory memory = {0};
    int big = recipe[R_CONTAINER] & 1;
    int be = (recipe[R_CONTAINER] >> 1) & 1;
    const char *mode = big ? (be ? "w8b" : "w8l") : (be ? "wb" : "wl");
    TIFF *tiff = api->client_open("typed-model", mode, &memory, model_read,
                                  model_write, model_seek, model_close,
                                  model_size, NULL, NULL, NULL);
    if (!tiff)
        return 0;
    unsigned shape = selector(recipe, R_DIRECTORIES, 4);
    unsigned main_total = shape == 0 || shape == 2 ? 1 :
                          shape == 1 ? 2 + (recipe[R_SEED] & 1u) : 2;
    int okay = 1;
    if (shape < 2) {
        for (unsigned i = 0; i < main_total && okay; i++)
            okay = write_page(tiff, api, recipe, i, main_total, 0, NULL, 0);
    } else {
        uint16_t children = (uint16_t)(1 + (recipe[R_SEED] & 1u));
        toff_t offsets[2] = {0, 0};
        okay = write_page(tiff, api, recipe, 0, main_total, children, offsets, 0);
        for (uint16_t child = 0; child < children && okay; child++)
            okay = write_page(tiff, api, recipe, 1u + child, 0, 0, NULL, 1);
        if (shape == 3 && okay)
            okay = write_page(tiff, api, recipe, 1u, main_total,
                              0, NULL, 0);
    }
    api->close(tiff);
    if (memory.closed != 1)
        okay = 0;
    if (!okay || !memory.size || memory.size > MODEL_LIMIT) {
        free(memory.data);
        return 0;
    }
    output->data = memory.data;
    output->size = memory.size;
    return 1;
}

void tiff_model_buffer_free(struct tiff_model_buffer *buffer) {
    if (!buffer)
        return;
    free(buffer->data);
    buffer->data = NULL;
    buffer->size = 0;
}

static uint32_t mutate_word(uint32_t *state) {
    uint32_t value = *state ? *state : UINT32_C(0x9e3779b9);
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    *state = value;
    return value;
}

size_t tiff_model_mutate(uint8_t *data, size_t size, size_t max_size,
                         unsigned seed) {
    if (!data || !max_size)
        return 0;
    uint32_t state = seed;
    if (size && data[0] == TIFF_RAW_MAGIC && (mutate_word(&state) & 7u) == 0)
        return LLVMFuzzerMutate(data, size, max_size);
    if (max_size < TIFF_MODEL_SIZE)
        return LLVMFuzzerMutate(data, size, max_size);
    uint8_t recipe[TIFF_MODEL_SIZE];
    memset(recipe, 0, sizeof(recipe));
    if (size >= TIFF_MODEL_SIZE && data[0] == TIFF_MODEL_MAGIC &&
        data[1] == TIFF_MODEL_VERSION)
        memcpy(recipe, data, sizeof(recipe));
    else
        for (size_t i = 2; i < sizeof(recipe); i++)
            recipe[i] = (uint8_t)mutate_word(&state);
    recipe[R_MAGIC] = TIFF_MODEL_MAGIC;
    recipe[R_VERSION] = TIFF_MODEL_VERSION;
    unsigned changes = 1u + mutate_word(&state) % 4u;
    for (unsigned i = 0; i < changes; i++) {
        size_t at = 2u + mutate_word(&state) % ((size_t)R_SEED - 1u);
        static const uint8_t boundaries[] = {0, 1, 2, 3, 4, 7, 8, 15, 16,
                                             31, 63, 127, 128, 255};
        recipe[at] = (mutate_word(&state) & 1u)
            ? boundaries[mutate_word(&state) %
                         (sizeof(boundaries) / sizeof(boundaries[0]))]
            : (uint8_t)mutate_word(&state);
    }
    memcpy(data, recipe, sizeof(recipe));
    return sizeof(recipe);
}
