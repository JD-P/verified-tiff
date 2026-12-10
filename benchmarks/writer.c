#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <tiffio.h>

enum layout { STRIP, SCANLINE, TILE, RAW };
enum pattern { SMOOTH, NOISE, PHOTO };

struct spec {
  const char *name;
  uint32_t width, height, block;
  uint16_t samples, compression, predictor;
  enum layout layout;
  enum pattern pattern;
};

static const struct spec cases[] = {
    {"none-strip-noise", 2048, 2048, 64, 1, COMPRESSION_NONE, 1, STRIP,
     NOISE},
    {"none-scanline-noise", 2048, 2048, 64, 1, COMPRESSION_NONE, 1,
     SCANLINE, NOISE},
    {"none-tile-rgb-photo", 1024, 1024, 256, 3, COMPRESSION_NONE, 1, TILE,
     PHOTO},
    {"packbits-strip-smooth", 2048, 2048, 64, 1, COMPRESSION_PACKBITS, 1,
     STRIP, SMOOTH},
    {"lzw-strip-smooth", 2048, 2048, 64, 1, COMPRESSION_LZW, 1, STRIP,
     SMOOTH},
    {"lzw-strip-noise", 2048, 2048, 64, 1, COMPRESSION_LZW, 1, STRIP,
     NOISE},
    {"deflate-strip-smooth-p2", 2048, 2048, 64, 1,
     COMPRESSION_ADOBE_DEFLATE, 2, STRIP, SMOOTH},
    {"deflate-strip-noise", 2048, 2048, 64, 1, COMPRESSION_ADOBE_DEFLATE, 1,
     STRIP, NOISE},
    {"deflate-scanline-rgb-p2", 1024, 1024, 64, 3,
     COMPRESSION_ADOBE_DEFLATE, 2, SCANLINE, PHOTO},
    {"deflate-tile-rgb-p2", 1024, 1024, 256, 3,
     COMPRESSION_ADOBE_DEFLATE, 2, TILE, PHOTO},
    {"raw-strip-noise", 2048, 2048, 64, 1, COMPRESSION_NONE, 1, RAW, NOISE},
};

struct sink {
  uint8_t *data;
  size_t len, cap, pos;
};

static tmsize_t mem_read(thandle_t h, void *p, tmsize_t n) {
  (void)h;
  (void)p;
  (void)n;
  return 0;
}

static tmsize_t mem_write(thandle_t h, void *p, tmsize_t signed_n) {
  struct sink *s = (struct sink *)h;
  if (signed_n < 0)
    return -1;
  size_t n = (size_t)signed_n;
  if (n > SIZE_MAX - s->pos)
    return -1;
  size_t end = s->pos + n;
  if (end > s->cap) {
    size_t cap = s->cap ? s->cap : 4096;
    while (cap < end) {
      if (cap > SIZE_MAX / 2)
        return -1;
      cap *= 2;
    }
    uint8_t *data = (uint8_t *)realloc(s->data, cap);
    if (!data)
      return -1;
    s->data = data;
    s->cap = cap;
  }
  memcpy(s->data + s->pos, p, n);
  s->pos = end;
  if (s->len < end)
    s->len = end;
  return signed_n;
}

static toff_t mem_seek(thandle_t h, toff_t off, int whence) {
  struct sink *s = (struct sink *)h;
  uint64_t base = whence == SEEK_SET ? 0 : whence == SEEK_CUR ? s->pos : s->len;
  if (whence != SEEK_SET && whence != SEEK_CUR && whence != SEEK_END)
    return (toff_t)-1;
  if (off > SIZE_MAX - base)
    return (toff_t)-1;
  s->pos = (size_t)(base + off);
  return (toff_t)s->pos;
}

static int mem_close(thandle_t h) {
  (void)h;
  return 0;
}

static toff_t mem_size(thandle_t h) { return (toff_t)((struct sink *)h)->len; }

static uint64_t now_ns(void) {
  struct timespec t;
  assert(clock_gettime(CLOCK_MONOTONIC_RAW, &t) == 0);
  return (uint64_t)t.tv_sec * UINT64_C(1000000000) + (uint64_t)t.tv_nsec;
}

static uint32_t random_word(uint32_t *state) {
  uint32_t x = *state;
  x ^= x << 13;
  x ^= x >> 17;
  x ^= x << 5;
  *state = x;
  return x;
}

static uint8_t sample(const struct spec *s, uint32_t x, uint32_t y,
                      uint16_t channel, uint32_t *rng) {
  if (s->pattern == NOISE)
    return (uint8_t)random_word(rng);
  if (s->pattern == SMOOTH)
    return (uint8_t)((x / 32 + 3 * (y / 16) + 47 * channel) & 255);
  return (uint8_t)((3 * x + 5 * y + 61 * channel + (random_word(rng) & 7)) &
                   255);
}

static uint8_t *make_payload(const struct spec *s, size_t *payload_len) {
  size_t row = (size_t)s->width * s->samples;
  size_t total = row * s->height;
  uint8_t *pixels = (uint8_t *)malloc(total);
  assert(pixels);
  uint32_t rng = UINT32_C(0x9e3779b9);
  for (uint32_t y = 0; y < s->height; y++)
    for (uint32_t x = 0; x < s->width; x++)
      for (uint16_t c = 0; c < s->samples; c++)
        pixels[((size_t)y * s->width + x) * s->samples + c] =
            sample(s, x, y, c, &rng);
  if (s->layout != TILE) {
    *payload_len = total;
    return pixels;
  }
  size_t tile_bytes = (size_t)s->block * s->block * s->samples;
  size_t across = (s->width + s->block - 1) / s->block;
  size_t down = (s->height + s->block - 1) / s->block;
  uint8_t *tiles = (uint8_t *)calloc(across * down, tile_bytes);
  assert(tiles);
  for (size_t by = 0; by < down; by++)
    for (size_t bx = 0; bx < across; bx++)
      for (uint32_t y = 0; y < s->block && by * s->block + y < s->height; y++) {
        size_t source = ((by * s->block + y) * s->width + bx * s->block) *
                        s->samples;
        size_t destination =
            (by * across + bx) * tile_bytes + (size_t)y * s->block * s->samples;
        size_t width = s->block;
        if (bx * s->block + width > s->width)
          width = s->width - bx * s->block;
        memcpy(tiles + destination, pixels + source, width * s->samples);
      }
  free(pixels);
  *payload_len = across * down * tile_bytes;
  return tiles;
}

struct timing {
  uint64_t setup, writes, directory, close, total;
  size_t output;
  uint64_t digest;
};

static void run_once(const struct spec *s, const uint8_t *payload,
                     struct sink *sink, struct timing *timing) {
  sink->len = sink->pos = 0;
  uint64_t total_start = now_ns();
  TIFF *t = TIFFClientOpen("writer-benchmark", "w", sink, mem_read, mem_write,
                           mem_seek, mem_close, mem_size, NULL, NULL);
  assert(t);
  assert(TIFFSetField(t, TIFFTAG_IMAGEWIDTH, s->width));
  assert(TIFFSetField(t, TIFFTAG_IMAGELENGTH, s->height));
  assert(TIFFSetField(t, TIFFTAG_BITSPERSAMPLE, 8));
  assert(TIFFSetField(t, TIFFTAG_SAMPLESPERPIXEL, s->samples));
  assert(TIFFSetField(t, TIFFTAG_PHOTOMETRIC,
                      s->samples == 1 ? PHOTOMETRIC_MINISBLACK
                                      : PHOTOMETRIC_RGB));
  assert(TIFFSetField(t, TIFFTAG_COMPRESSION, s->compression));
  assert(TIFFSetField(t, TIFFTAG_PLANARCONFIG, PLANARCONFIG_CONTIG));
  if (s->predictor != 1)
    assert(TIFFSetField(t, TIFFTAG_PREDICTOR, s->predictor));
  if (s->layout == TILE) {
    assert(TIFFSetField(t, TIFFTAG_TILEWIDTH, s->block));
    assert(TIFFSetField(t, TIFFTAG_TILELENGTH, s->block));
  } else {
    assert(TIFFSetField(t, TIFFTAG_ROWSPERSTRIP, s->block));
  }
  uint64_t after_setup = now_ns();

  size_t row = (size_t)s->width * s->samples;
  if (s->layout == SCANLINE) {
    for (uint32_t y = 0; y < s->height; y++)
      assert(TIFFWriteScanline(t, (void *)(payload + (size_t)y * row), y, 0) ==
             1);
  } else if (s->layout == TILE) {
    size_t tile_bytes = (size_t)s->block * s->block * s->samples;
    size_t count = ((s->width + s->block - 1) / s->block) *
                   ((s->height + s->block - 1) / s->block);
    for (size_t tile = 0; tile < count; tile++)
      assert(TIFFWriteEncodedTile(t, (uint32_t)tile,
                                  (void *)(payload + tile * tile_bytes),
                                  (tmsize_t)tile_bytes) == (tmsize_t)tile_bytes);
  } else {
    size_t count = (s->height + s->block - 1) / s->block;
    for (size_t strip = 0; strip < count; strip++) {
      size_t y = strip * s->block;
      size_t rows = s->block;
      if (y + rows > s->height)
        rows = s->height - y;
      size_t bytes = rows * row;
      tmsize_t result =
          s->layout == RAW
              ? TIFFWriteRawStrip(t, (uint32_t)strip,
                                  (void *)(payload + y * row), (tmsize_t)bytes)
              : TIFFWriteEncodedStrip(t, (uint32_t)strip,
                                      (void *)(payload + y * row),
                                      (tmsize_t)bytes);
      assert(result == (tmsize_t)bytes);
    }
  }
  uint64_t after_writes = now_ns();
  assert(TIFFWriteDirectory(t));
  uint64_t after_directory = now_ns();
  TIFFClose(t);
  uint64_t after_close = now_ns();
  assert(sink->len > 0);

  uint64_t digest = UINT64_C(1469598103934665603);
  for (size_t i = 0; i < sink->len; i += 4096) {
    digest ^= sink->data[i];
    digest *= UINT64_C(1099511628211);
  }
  digest ^= sink->data[sink->len - 1];
  timing->setup += after_setup - total_start;
  timing->writes += after_writes - after_setup;
  timing->directory += after_directory - after_writes;
  timing->close += after_close - after_directory;
  timing->total += after_close - total_start;
  timing->output = sink->len;
  timing->digest ^= digest;
}

static const struct spec *find_case(const char *name) {
  for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++)
    if (!strcmp(cases[i].name, name))
      return &cases[i];
  return NULL;
}

int main(int argc, char **argv) {
  if (argc == 2 && !strcmp(argv[1], "--list")) {
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++)
      puts(cases[i].name);
    return 0;
  }
  if (argc != 3) {
    fprintf(stderr, "usage: %s CASE MILLISECONDS\n", argv[0]);
    return 2;
  }
  const struct spec *s = find_case(argv[1]);
  if (!s)
    return 2;
  uint64_t target = strtoull(argv[2], NULL, 10) * UINT64_C(1000000);
  size_t payload_len = 0;
  uint8_t *payload = make_payload(s, &payload_len);
  assert(payload_len > 0);
  struct sink sink = {0};
  struct timing warm = {0};
  run_once(s, payload, &sink, &warm);
  struct timing timing = {0};
  uint64_t start = now_ns();
  size_t iterations = 0;
  do {
    run_once(s, payload, &sink, &timing);
    iterations++;
  } while (now_ns() - start < target);
  printf("{\"case\":\"%s\",\"iterations\":%zu,\"setup_ns\":%.3f,"
         "\"writes_ns\":%.3f,\"directory_ns\":%.3f,\"close_ns\":%.3f,"
         "\"total_ns\":%.3f,\"output_bytes\":%zu,\"digest\":\"%016" PRIx64
         "\"}\n",
         s->name, iterations, (double)timing.setup / iterations,
         (double)timing.writes / iterations,
         (double)timing.directory / iterations,
         (double)timing.close / iterations, (double)timing.total / iterations,
         timing.output, timing.digest);
  free(sink.data);
  free(payload);
  return 0;
}
