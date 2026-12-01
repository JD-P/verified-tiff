#ifndef VTIFF_C_FUZZ_TIFF_MODEL_H
#define VTIFF_C_FUZZ_TIFF_MODEL_H

#include <stddef.h>
#include <stdint.h>
#include <tiffio.h>

#define TIFF_MODEL_MAGIC ((uint8_t)0x4d)
#define TIFF_MODEL_VERSION ((uint8_t)1)
#define TIFF_MODEL_SIZE ((size_t)32)
#define TIFF_MODEL_FILE_LIMIT ((size_t)8 << 20)
#define TIFF_RAW_MAGIC ((uint8_t)0x52)

/* This is deliberately a small writer vtable rather than direct libtiff calls.
 * The conformance executable loads the pinned oracle with RTLD_LOCAL, so the
 * model serializer cannot accidentally resolve writer symbols from the
 * verified reader or the host libtiff. */
struct tiff_model_api {
    TIFF *(*client_open)(const char *, const char *, thandle_t,
                         TIFFReadWriteProc, TIFFReadWriteProc, TIFFSeekProc,
                         TIFFCloseProc, TIFFSizeProc, TIFFMapFileProc,
                         TIFFUnmapFileProc, TIFFOpenOptions *);
    void (*close)(TIFF *);
    int (*set)(TIFF *, uint32_t, ...);
    int (*write_directory)(TIFF *);
    tmsize_t (*write_strip)(TIFF *, uint32_t, void *, tmsize_t);
    tmsize_t (*write_tile)(TIFF *, uint32_t, void *, tmsize_t);
    uint32_t (*compute_strip)(TIFF *, uint32_t, uint16_t);
    uint32_t (*compute_tile)(TIFF *, uint32_t, uint32_t, uint32_t, uint16_t);
};

struct tiff_model_buffer {
    uint8_t *data;
    size_t size;
};

/* Every byte sequence of TIFF_MODEL_SIZE with the magic/version prefix is a
 * typed recipe.  Invalid selector combinations are normalized into one of the
 * supported profiles before this routine asks the pinned libtiff writer to
 * serialize it.  The writer therefore repairs IFD offsets/counts and codec
 * framing/checksums after every mutation. */
int tiff_model_serialize(const uint8_t *recipe, size_t recipe_size,
                         const struct tiff_model_api *api,
                         struct tiff_model_buffer *output);

void tiff_model_buffer_free(struct tiff_model_buffer *buffer);

/* libFuzzer supplies LLVMFuzzerMutate.  Keeping this helper in the model
 * module makes the custom mutator and the recipe layout one unit. */
size_t tiff_model_mutate(uint8_t *data, size_t size, size_t max_size,
                         unsigned seed);

#endif
