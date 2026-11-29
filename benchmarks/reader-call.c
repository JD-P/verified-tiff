/* Time one public C API on a memory-backed TIFF. Share callbacks, codec
 * settings, clock and output digest with the end-to-end reader benchmark. */
#define main reader_workload_main
#include "reader.c"
#undef main

enum call {
    OPEN, CLOSE, GET_WIDTH, SCANLINE_SIZE, LAST_OFFSET, RAW_STRIP, RAW_TILE,
    ENCODED_STRIP, ENCODED_TILE, READ_TILE, FIRST_ROW, RGBA_STRIP, RGBA_TILE,
    RGBA_IMAGE
};
static const char *const call_names[] = {
    "TIFFClientOpenExt", "TIFFClose", "TIFFGetField", "TIFFScanlineSize",
    "TIFFGetStrileOffsetWithErr", "TIFFReadRawStrip", "TIFFReadRawTile",
    "TIFFReadEncodedStrip", "TIFFReadEncodedTile", "TIFFReadTile",
    "TIFFReadScanline", "TIFFReadRGBAStrip", "TIFFReadRGBATile", "TIFFReadRGBAImage"
};
struct probe {
    enum call which;
    uint32_t width, height, last;
    size_t bytes;
    uint8_t *out;
};
static TIFF *open_client(struct source *s, TIFFOpenOptions *opts) {
    s->at = 0;
    TIFF *t = TIFFClientOpenExt("benchmark", s->mode, s, rd, wr, seekto, cl, sz,
                                NULL, NULL, opts);
    assert(t);
    return t;
}
static void prepare_probe(TIFF *t, struct probe *p) {
    int tiled = TIFFIsTiled(t);
    assert(TIFFGetField(t, TIFFTAG_IMAGEWIDTH, &p->width));
    assert(TIFFGetField(t, TIFFTAG_IMAGELENGTH, &p->height));
    uint32_t count = tiled ? TIFFNumberOfTiles(t) : TIFFNumberOfStrips(t);
    assert(count > 0);
    p->last = count - 1;
    uint32_t w = p->width, h = p->height;
    int error = 0;
    switch (p->which) {
    case OPEN: case CLOSE: case GET_WIDTH: case SCANLINE_SIZE: case LAST_OFFSET:
        p->bytes = sizeof(uint64_t);
        break;
    case RAW_STRIP: case RAW_TILE:
        assert(tiled == (p->which == RAW_TILE));
        p->bytes = TIFFGetStrileByteCountWithErr(t, 0, &error);
        assert(!error);
        break;
    case ENCODED_STRIP:
        assert(!tiled);
        p->bytes = (size_t)TIFFStripSize(t);
        break;
    case ENCODED_TILE: case READ_TILE:
        assert(tiled);
        p->bytes = (size_t)TIFFTileSize(t);
        break;
    case FIRST_ROW:
        assert(!tiled);
        p->bytes = (size_t)TIFFScanlineSize(t);
        break;
    case RGBA_STRIP:
        assert(!tiled && TIFFGetFieldDefaulted(t, TIFFTAG_ROWSPERSTRIP, &h));
        if (h > p->height) h = p->height;
        p->bytes = (size_t)w * h * sizeof(uint32_t);
        break;
    case RGBA_TILE:
        assert(tiled && TIFFGetField(t, TIFFTAG_TILEWIDTH, &w) &&
               TIFFGetField(t, TIFFTAG_TILELENGTH, &h));
        p->bytes = (size_t)w * h * sizeof(uint32_t);
        break;
    case RGBA_IMAGE:
        p->bytes = (size_t)w * h * sizeof(uint32_t);
        break;
    }
    assert(p->bytes && p->bytes <= ((size_t)1 << 30));
    p->out = calloc(p->bytes, 1);
    assert(p->out);
    if (p->which == OPEN || p->which == CLOSE) {
        uint32_t shape[] = {p->width, p->height};
        memcpy(p->out, shape, sizeof(shape));
    }
}
static uint64_t getter(TIFF *t, const struct probe *p) {
    uint32_t w = 0;
    int error = 0;
    if (p->which == GET_WIDTH) {
        assert(TIFFGetField(t, TIFFTAG_IMAGEWIDTH, &w));
        return w;
    }
    if (p->which == SCANLINE_SIZE) return (uint64_t)TIFFScanlineSize(t);
    uint64_t off = TIFFGetStrileOffsetWithErr(t, p->last, &error);
    assert(!error);
    return off;
}
static void read_call(TIFF *t, struct probe *p) {
    uint32_t *rgba = (uint32_t *)p->out;
    switch (p->which) {
    case RAW_STRIP: assert(TIFFReadRawStrip(t, 0, p->out, -1) == (tmsize_t)p->bytes); break;
    case RAW_TILE: assert(TIFFReadRawTile(t, 0, p->out, -1) == (tmsize_t)p->bytes); break;
    case ENCODED_STRIP: assert(TIFFReadEncodedStrip(t, 0, p->out, -1) == (tmsize_t)p->bytes); break;
    case ENCODED_TILE: assert(TIFFReadEncodedTile(t, 0, p->out, -1) == (tmsize_t)p->bytes); break;
    case READ_TILE: assert(TIFFReadTile(t, p->out, 0, 0, 0, 0) == (tmsize_t)p->bytes); break;
    case FIRST_ROW: assert(TIFFReadScanline(t, p->out, 0, 0) == 1); break;
    case RGBA_STRIP: assert(TIFFReadRGBAStrip(t, 0, rgba)); break;
    case RGBA_TILE: assert(TIFFReadRGBATile(t, 0, 0, rgba)); break;
    case RGBA_IMAGE: assert(TIFFReadRGBAImage(t, p->width, p->height, rgba, 1)); break;
    default: abort();
    }
}
int main(int argc, char **argv) {
    assert(argc == 4 || argc == 5);
    struct source s = {.path = argv[1], .mode = "rmc"};
    struct probe p = {0};
    while ((size_t)p.which < sizeof(call_names)/sizeof(*call_names) &&
           strcmp(argv[2], call_names[p.which])) ++p.which;
    assert((size_t)p.which < sizeof(call_names)/sizeof(*call_names));
    double seconds = atof(argv[3]) / 1000;
    assert(seconds >= 0);
    FILE *f = fopen(s.path, "rb");
    assert(f && !fseek(f, 0, SEEK_END));
    long length = ftell(f);
    assert(length > 0);
    s.size = (size_t)length;
    s.data = malloc(s.size);
    rewind(f);
    assert(s.data && fread(s.data, 1, s.size, f) == s.size);
    fclose(f);
    TIFFSetWarningHandler(NULL);
    TIFFOpenOptions *opts = TIFFOpenOptionsAlloc();
    assert(opts);
#ifdef VERIFIED_ADAPTER
    assert(VTIFFOpenOptionsSetLimits(opts, UINT64_C(1)<<34, UINT64_C(1)<<30,
                                     UINT64_C(1000000000000)));
    TIFFOpenOptionsSetMaxSingleMemAlloc(opts, 1<<30);
    TIFFOpenOptionsSetMaxCumulatedMemAlloc(opts, (tmsize_t)2<<30);
#endif
    int is_getter = p.which == GET_WIDTH || p.which == SCANLINE_SIZE || p.which == LAST_OFFSET;
    int native = p.which == ENCODED_STRIP || p.which == ENCODED_TILE ||
                 p.which == READ_TILE || p.which == FIRST_ROW;
    TIFF *t = open_client(&s, opts);
    if (native) settings(t);
    prepare_probe(t, &p);
    if (is_getter) (void)getter(t, &p);
    else TIFFClose(t);

    uint64_t count = 0;
    double elapsed = 0, wall = now();
    do {
        double start;
        if (is_getter) {
            uint64_t sum = 0;
            start = now();
            for (int i = 0; i < 1024; ++i) sum += getter(t, &p);
            elapsed += now() - start;
            memcpy(p.out, &sum, sizeof(sum));
            count += 1024;
        } else {
            if (p.which == OPEN) {
                start = now();
                t = open_client(&s, opts);
                elapsed += now() - start;
            } else {
                t = open_client(&s, opts);
                if (native) settings(t);
            }
            if (p.which == CLOSE) {
                start = now();
                TIFFClose(t);
                elapsed += now() - start;
            } else {
                if (p.which != OPEN) {
                    start = now();
                    read_call(t, &p);
                    elapsed += now() - start;
                }
                TIFFClose(t);
            }
            ++count;
        }
    } while (now() - wall < seconds);
    if (is_getter) TIFFClose(t);
    TIFFOpenOptionsFree(opts);
    if (argc == 5) {
        f = fopen(argv[4], "wb");
        assert(f && fwrite(p.out, 1, p.bytes, f) == p.bytes && !fclose(f));
    }
    printf("{\"calls\":%llu,\"ns_per_call\":%.9g,\"bytes\":%zu,\"hash\":\"%016llx\"}\n",
           (unsigned long long)count, elapsed * 1e9 / count, p.bytes,
           (unsigned long long)hash(p.out, p.bytes));
    free(p.out);
    free(s.data);
    return 0;
}
