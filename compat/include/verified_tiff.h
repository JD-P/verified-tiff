#ifndef VERIFIED_TIFF_CAPI_H
#define VERIFIED_TIFF_CAPI_H
#include "tiffio.h"
#ifdef __cplusplus
extern "C" {
#endif
/* Thread-local diagnostic, including calls without a TIFF handle. A returned
 * string is borrowed until the next diagnostic on this thread. */
int VTIFFLastErrorCode(void);
const char *VTIFFLastError(void);
void VTIFFClearError(void);
/* Applied at open; limits affect input, each image/scratch/adapter output, and
 * each inspect/decode operation. Zero is a real zero limit, not unlimited. */
int VTIFFOpenOptionsSetLimits(TIFFOpenOptions *, uint64_t input_bytes,
                              uint64_t output_bytes, uint64_t work_units);
/* A non-variadic metadata view. Scalars and small fixed values are copied into
 * `inline_value`; other data is borrowed from the handle until metadata or the
 * selected directory changes, or the handle is closed. On failure `out` is
 * unchanged. `count` is the number of host-typed values, not bytes. */
typedef union {
    uint64_t u64[2];
    int64_t i64[2];
    double f64[2];
    void *alignment;
} VTIFFInlineValue;
typedef struct {
    uint32_t tag;
    TIFFDataType type;
    size_t count;
    const void *data;
    int is_inline;
    VTIFFInlineValue inline_value;
} VTIFFFieldView;
int VTIFFGetFieldView(TIFF *, uint32_t tag, int defaulted,
                      VTIFFFieldView *out);
#ifdef __cplusplus
}
#endif
#endif
