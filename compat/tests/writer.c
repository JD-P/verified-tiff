#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <tiffio.h>
#include <unistd.h>
#include <verified_tiff.h>

struct memory {
  uint8_t *data;
  size_t len, cap, at;
  int closed;
};

static tmsize_t memory_write(thandle_t handle, void *data, tmsize_t count) {
  struct memory *memory = handle;
  assert(count >= 0);
  size_t n = (size_t)count;
  assert(memory->at <= SIZE_MAX - n);
  size_t end = memory->at + n;
  if (end > memory->cap) {
    size_t cap = memory->cap ? memory->cap : 256;
    while (cap < end) {
      assert(cap <= SIZE_MAX / 2);
      cap *= 2;
    }
    uint8_t *next = realloc(memory->data, cap);
    assert(next);
    memory->data = next;
    memory->cap = cap;
  }
  memcpy(memory->data + memory->at, data, n);
  memory->at = end;
  if (memory->len < end)
    memory->len = end;
  return count;
}

static toff_t memory_seek(thandle_t handle, toff_t offset, int whence) {
  struct memory *memory = handle;
  size_t base = whence == SEEK_SET   ? 0
                : whence == SEEK_CUR ? memory->at
                : whence == SEEK_END ? memory->len
                                     : SIZE_MAX;
  if (base == SIZE_MAX || offset > SIZE_MAX - base)
    return (toff_t)-1;
  memory->at = base + (size_t)offset;
  return (toff_t)memory->at;
}

static int memory_close(thandle_t handle) {
  ((struct memory *)handle)->closed++;
  return 0;
}

static uint64_t sample_value(uint32_t x, uint32_t y, uint16_t sample,
                             uint16_t bits) {
  uint64_t value = x * 977U + y * 613U + sample * 1009U + 37U;
  if (bits == 64)
    return value * UINT64_C(0x9e3779b97f4a7c15);
  return value & ((UINT64_C(1) << bits) - 1);
}

static void fill(uint8_t *output, uint32_t width, uint32_t rows,
                 uint32_t x0, uint32_t y0, uint16_t bits, uint16_t samples,
                 uint16_t planar, uint16_t plane) {
  uint16_t stored = planar == PLANARCONFIG_SEPARATE ? 1 : samples;
  size_t row_bytes = ((size_t)width * stored * bits + 7) / 8;
  memset(output, 0, row_bytes * rows);
  for (uint32_t y = 0; y < rows; y++)
    for (uint32_t x = 0; x < width; x++)
      for (uint16_t c = 0; c < stored; c++) {
        uint16_t sample = planar == PLANARCONFIG_SEPARATE ? plane : c;
        uint64_t value = sample_value(x0 + x, y0 + y, sample, bits);
        if (bits < 8) {
          size_t bit = (size_t)y * row_bytes * 8 + ((size_t)x * stored + c) * bits;
          for (uint16_t j = 0; j < bits; j++)
            if (value & (UINT64_C(1) << (bits - 1 - j)))
              output[(bit + j) / 8] |= (uint8_t)(1U << (7 - (bit + j) % 8));
        } else {
          size_t bytes = bits / 8;
          size_t at = (size_t)y * row_bytes + ((size_t)x * stored + c) * bytes;
          if (bits == 8) {
            uint8_t native = (uint8_t)value;
            memcpy(output + at, &native, bytes);
          } else if (bits == 16) {
            uint16_t native = (uint16_t)value;
            memcpy(output + at, &native, bytes);
          } else if (bits == 32) {
            uint32_t native = (uint32_t)value;
            memcpy(output + at, &native, bytes);
          } else {
            memcpy(output + at, &value, bytes);
          }
        }
      }
}

static TIFF *open_writer(const char *path, const char *mode,
                         const char *transport, struct memory *memory) {
  if (!strcmp(transport, "path"))
    return TIFFOpen(path, mode);
  if (!strcmp(transport, "fd")) {
    int fd = open(path, O_RDWR | O_CREAT | O_TRUNC, 0666);
    assert(fd >= 0);
    TIFF *tiff = TIFFFdOpen(fd, path, mode);
    if (!tiff)
      close(fd);
    return tiff;
  }
  assert(!strcmp(transport, "callback"));
  return TIFFClientOpen("memory", mode, memory, NULL, memory_write,
                        memory_seek, memory_close, NULL, NULL, NULL);
}

static void save_memory(const char *path, const struct memory *memory) {
  FILE *file = fopen(path, "wb");
  assert(file);
  assert(fwrite(memory->data, 1, memory->len, file) == memory->len);
  assert(fclose(file) == 0);
}

static uint16_t little16(const uint8_t *bytes) {
  return (uint16_t)bytes[0] | (uint16_t)bytes[1] << 8;
}

static uint32_t little32(const uint8_t *bytes) {
  return (uint32_t)bytes[0] | (uint32_t)bytes[1] << 8 |
         (uint32_t)bytes[2] << 16 | (uint32_t)bytes[3] << 24;
}

static int generate(int argc, char **argv) {
  assert(argc == 13);
  const char *path = argv[2], *transport = argv[3], *layout = argv[4];
  uint16_t compression = (uint16_t)strtoul(argv[5], NULL, 10);
  uint16_t bits = (uint16_t)strtoul(argv[6], NULL, 10);
  uint16_t samples = (uint16_t)strtoul(argv[7], NULL, 10);
  uint16_t planar = (uint16_t)strtoul(argv[8], NULL, 10);
  uint16_t predictor = (uint16_t)strtoul(argv[9], NULL, 10);
  int big = atoi(argv[10]), big_endian = atoi(argv[11]);
  uint16_t fill_order = (uint16_t)strtoul(argv[12], NULL, 10);
  assert(((bits >= 1 && bits <= 8) ||
          (bits <= 64 && bits % 8 == 0)) &&
         (samples == 1 || samples == 3));
  assert(planar == PLANARCONFIG_CONTIG || planar == PLANARCONFIG_SEPARATE);
  assert(fill_order == FILLORDER_MSB2LSB || fill_order == FILLORDER_LSB2MSB);
  char mode[5] = {'w', big_endian ? 'b' : 'l', 0, 0, 0};
  if (big)
    mode[2] = '8';
  int tiled = !strcmp(layout, "tile") || !strcmp(layout, "writetile");
  int scanline = !strcmp(layout, "scanline");
  assert(tiled || scanline || !strcmp(layout, "strip"));
  uint32_t width = tiled ? 29 : 17, height = 19;
  uint32_t block_width = tiled ? 16 : width;
  uint32_t block_height = tiled ? 16 : 5;
  struct memory memory = {0};
  TIFF *tiff = open_writer(path, mode, transport, &memory);
  assert(tiff);
  assert(TIFFSetField(tiff, TIFFTAG_IMAGEWIDTH, width));
  assert(TIFFSetField(tiff, TIFFTAG_IMAGELENGTH, height));
  assert(TIFFSetField(tiff, TIFFTAG_BITSPERSAMPLE, bits));
  assert(TIFFSetField(tiff, TIFFTAG_SAMPLESPERPIXEL, samples));
  assert(TIFFSetField(tiff, TIFFTAG_PHOTOMETRIC,
                      samples == 1 ? PHOTOMETRIC_MINISBLACK : PHOTOMETRIC_RGB));
  assert(TIFFSetField(tiff, TIFFTAG_COMPRESSION, compression));
  assert(TIFFSetField(tiff, TIFFTAG_PLANARCONFIG, planar));
  assert(TIFFSetField(tiff, TIFFTAG_SAMPLEFORMAT, SAMPLEFORMAT_UINT));
  assert(TIFFSetField(tiff, TIFFTAG_PREDICTOR, predictor));
  assert(TIFFSetField(tiff, TIFFTAG_FILLORDER, fill_order));
  if (tiled) {
    assert(TIFFSetField(tiff, TIFFTAG_TILEWIDTH, block_width));
    assert(TIFFSetField(tiff, TIFFTAG_TILELENGTH, block_height));
  } else {
    assert(TIFFSetField(tiff, TIFFTAG_ROWSPERSTRIP, block_height));
  }
  assert(TIFFWriteCheck(tiff, tiled, "writer test"));
  uint16_t planes = planar == PLANARCONFIG_SEPARATE ? samples : 1;
  size_t row_bytes = ((size_t)block_width *
                          (planar == PLANARCONFIG_SEPARATE ? 1 : samples) * bits +
                      7) /
                     8;
  size_t cap = row_bytes * block_height;
  uint8_t *buffer = malloc(cap);
  assert(buffer);
  if (scanline) {
    assert(row_bytes == (size_t)TIFFScanlineSize(tiff));
    for (uint16_t plane = 0; plane < planes; plane++)
      for (uint32_t y = 0; y < height; y++) {
        fill(buffer, width, 1, 0, y, bits, samples, planar, plane);
        assert(TIFFWriteScanline(tiff, buffer, y, plane) == 1);
      }
  } else if (!tiled) {
    uint32_t strips_per_plane = (height + block_height - 1) / block_height;
    for (uint16_t plane = 0; plane < planes; plane++)
      for (uint32_t strip_y = 0; strip_y < strips_per_plane; strip_y++) {
        uint32_t y = strip_y * block_height;
        uint32_t rows = block_height < height - y ? block_height : height - y;
        fill(buffer, width, rows, 0, y, bits, samples, planar, plane);
        uint32_t strip = strip_y + (uint32_t)plane * strips_per_plane;
        tmsize_t n = (tmsize_t)(row_bytes * rows);
        assert(TIFFWriteEncodedStrip(tiff, strip, buffer, n) >= 0);
      }
  } else {
    uint32_t across = (width + block_width - 1) / block_width;
    uint32_t down = (height + block_height - 1) / block_height;
    for (uint16_t plane = 0; plane < planes; plane++)
      for (uint32_t by = 0; by < down; by++)
        for (uint32_t bx = 0; bx < across; bx++) {
          uint32_t x = bx * block_width, y = by * block_height;
          fill(buffer, block_width, block_height, x, y, bits, samples, planar,
               plane);
          tmsize_t n = (tmsize_t)cap;
          if (!strcmp(layout, "writetile"))
            assert(TIFFWriteTile(tiff, buffer, x, y, 0, plane) >= 0);
          else {
            uint32_t tile = bx + by * across + (uint32_t)plane * across * down;
            assert(TIFFWriteEncodedTile(tiff, tile, buffer, n) >= 0);
          }
        }
  }
  free(buffer);
  assert(TIFFWriteDirectory(tiff));
  assert(TIFFFlush(tiff));
  TIFFClose(tiff);
  if (!strcmp(transport, "callback")) {
    assert(memory.closed == 1 && memory.len > 0);
    save_memory(path, &memory);
  }
  free(memory.data);
  return 0;
}

static void copy_scalar(TIFF *source, TIFF *destination, uint32_t tag) {
  uint16_t value = 0;
  assert(TIFFGetFieldDefaulted(source, tag, &value));
  assert(TIFFSetField(destination, tag, value));
}

static int raw_clone(int argc, char **argv) {
  assert(argc == 5);
  TIFF *source = TIFFOpen(argv[2], "r");
  assert(source);
  int tiled = TIFFIsTiled(source);
  char mode[5] = {'w', TIFFIsBigEndian(source) ? 'b' : 'l', 0, 0, 0};
  if (TIFFIsBigTIFF(source))
    mode[2] = '8';
  TIFF *destination = TIFFOpen(argv[3], mode);
  assert(destination);
  uint32_t width = 0, height = 0;
  assert(TIFFGetField(source, TIFFTAG_IMAGEWIDTH, &width));
  assert(TIFFGetField(source, TIFFTAG_IMAGELENGTH, &height));
  assert(TIFFSetField(destination, TIFFTAG_IMAGEWIDTH, width));
  assert(TIFFSetField(destination, TIFFTAG_IMAGELENGTH, height));
  copy_scalar(source, destination, TIFFTAG_BITSPERSAMPLE);
  copy_scalar(source, destination, TIFFTAG_SAMPLESPERPIXEL);
  copy_scalar(source, destination, TIFFTAG_PHOTOMETRIC);
  copy_scalar(source, destination, TIFFTAG_COMPRESSION);
  copy_scalar(source, destination, TIFFTAG_PLANARCONFIG);
  copy_scalar(source, destination, TIFFTAG_SAMPLEFORMAT);
  copy_scalar(source, destination, TIFFTAG_PREDICTOR);
  copy_scalar(source, destination, TIFFTAG_FILLORDER);
  uint16_t extra_count = 0, *extras = NULL;
  if (TIFFGetField(source, TIFFTAG_EXTRASAMPLES, &extra_count, &extras))
    assert(TIFFSetField(destination, TIFFTAG_EXTRASAMPLES, extra_count, extras));
  uint16_t horizontal = 0, vertical = 0;
  if (TIFFGetField(source, TIFFTAG_YCBCRSUBSAMPLING, &horizontal, &vertical))
    assert(TIFFSetField(destination, TIFFTAG_YCBCRSUBSAMPLING, horizontal,
                        vertical));
  uint32_t table_bytes = 0;
  void *tables = NULL;
  if (TIFFGetField(source, TIFFTAG_JPEGTABLES, &table_bytes, &tables))
    assert(TIFFSetField(destination, TIFFTAG_JPEGTABLES, table_bytes, tables));
  if (tiled) {
    uint32_t tile_width = 0, tile_height = 0;
    assert(TIFFGetField(source, TIFFTAG_TILEWIDTH, &tile_width));
    assert(TIFFGetField(source, TIFFTAG_TILELENGTH, &tile_height));
    assert(TIFFSetField(destination, TIFFTAG_TILEWIDTH, tile_width));
    assert(TIFFSetField(destination, TIFFTAG_TILELENGTH, tile_height));
  } else {
    uint32_t rows = 0;
    assert(TIFFGetFieldDefaulted(source, TIFFTAG_ROWSPERSTRIP, &rows));
    assert(TIFFSetField(destination, TIFFTAG_ROWSPERSTRIP, rows));
  }
  uint32_t count = tiled ? TIFFNumberOfTiles(source) : TIFFNumberOfStrips(source);
  for (uint32_t segment = 0; segment < count; segment++) {
    uint64_t size = TIFFGetStrileByteCount(source, segment);
    assert(size <= (uint64_t)PTRDIFF_MAX);
    uint8_t *buffer = malloc((size_t)size + 1);
    assert(buffer);
    tmsize_t got = tiled ? TIFFReadRawTile(source, segment, buffer, (tmsize_t)size)
                         : TIFFReadRawStrip(source, segment, buffer, (tmsize_t)size);
    assert(got == (tmsize_t)size);
    tmsize_t wrote = tiled
                         ? TIFFWriteRawTile(destination, segment, buffer, got)
                         : TIFFWriteRawStrip(destination, segment, buffer, got);
    assert(wrote == got);
    free(buffer);
  }
  assert(TIFFWriteDirectory(destination));
  TIFFClose(destination);
  TIFFClose(source);
  (void)argv[4];
  return 0;
}

static int limit_failure(int argc, char **argv) {
  assert(argc == 4);
  const char *kind = argv[2], *path = argv[3];
  TIFFOpenOptions *options = TIFFOpenOptionsAlloc();
  assert(options);
  uint64_t output = !strcmp(kind, "output") ? 128 : 1U << 20;
  uint64_t work = !strcmp(kind, "work") ? 1 : 1000000;
  assert(VTIFFOpenOptionsSetLimits(options, 1U << 20, output, work));
  TIFF *tiff = TIFFOpenExt(path, "w", options);
  TIFFOpenOptionsFree(options);
  assert(tiff);
  uint16_t compression = !strcmp(kind, "codec") ? COMPRESSION_JPEG : COMPRESSION_ADOBE_DEFLATE;
  uint16_t predictor = !strcmp(kind, "predictor") ? 3 : 1;
  assert(TIFFSetField(tiff, TIFFTAG_IMAGEWIDTH, (uint32_t)2));
  assert(TIFFSetField(tiff, TIFFTAG_IMAGELENGTH, (uint32_t)1));
  assert(TIFFSetField(tiff, TIFFTAG_BITSPERSAMPLE, 8));
  assert(TIFFSetField(tiff, TIFFTAG_SAMPLESPERPIXEL, 1));
  assert(TIFFSetField(tiff, TIFFTAG_PHOTOMETRIC, PHOTOMETRIC_MINISBLACK));
  assert(TIFFSetField(tiff, TIFFTAG_COMPRESSION, compression));
  assert(TIFFSetField(tiff, TIFFTAG_PREDICTOR, predictor));
  assert(TIFFSetField(tiff, TIFFTAG_ROWSPERSTRIP, (uint32_t)1));
  uint8_t pixels[2] = {7, 11};
  if (!strcmp(kind, "codec") || !strcmp(kind, "predictor")) {
    assert(TIFFWriteEncodedStrip(tiff, 0, pixels, 2) == -1);
    assert(errno == ENOSYS);
  } else if (!strcmp(kind, "work")) {
    assert(TIFFWriteEncodedStrip(tiff, 0, pixels, 2) == -1);
    assert(errno == EFBIG);
  } else {
    assert(TIFFWriteEncodedStrip(tiff, 0, pixels, 2) == 2);
    assert(!TIFFWriteDirectory(tiff));
    assert(errno == EFBIG);
  }
  int fd = TIFFFileno(tiff);
  assert(fd >= 0 && lseek(fd, 0, SEEK_END) == 0);
  TIFFCleanup(tiff);
  assert(close(fd) == 0);
  return 0;
}

static int partial_scanline(int argc, char **argv) {
  assert(argc == 3);
  struct memory memory = {0};
  memory.cap = 4096;
  memory.data = malloc(memory.cap);
  assert(memory.data);
  memset(memory.data, 0xa5, memory.cap);
  TIFF *tiff = open_writer(argv[2], "w", "callback", &memory);
  assert(tiff);
  assert(TIFFSetField(tiff, TIFFTAG_IMAGEWIDTH, (uint32_t)8));
  assert(TIFFSetField(tiff, TIFFTAG_IMAGELENGTH, (uint32_t)6));
  assert(TIFFSetField(tiff, TIFFTAG_BITSPERSAMPLE, 8));
  assert(TIFFSetField(tiff, TIFFTAG_SAMPLESPERPIXEL, 1));
  assert(TIFFSetField(tiff, TIFFTAG_PHOTOMETRIC, PHOTOMETRIC_MINISBLACK));
  assert(TIFFSetField(tiff, TIFFTAG_COMPRESSION, COMPRESSION_NONE));
  assert(TIFFSetField(tiff, TIFFTAG_ROWSPERSTRIP, (uint32_t)3));
  uint8_t row[8];
  memset(row, 0x11, sizeof(row));
  assert(TIFFWriteScanline(tiff, row, 1, 0) == 1);
  memset(row, 0x33, sizeof(row));
  assert(TIFFWriteScanline(tiff, row, 3, 0) == 1);
  memset(row, 0x44, sizeof(row));
  assert(TIFFWriteScanline(tiff, row, 4, 0) == 1);
  assert(TIFFWriteDirectory(tiff));
  TIFFClose(tiff);
  assert(memory.closed == 1 && memory.len > 0);
  save_memory(argv[2], &memory);
  free(memory.data);
  return 0;
}

static int sparse_padding(int argc, char **argv) {
  assert(argc == 3);
  struct memory memory = {0};
  memory.cap = 4096;
  memory.data = malloc(memory.cap);
  assert(memory.data);
  memset(memory.data, 0xa5, memory.cap);
  TIFF *tiff = open_writer(argv[2], "wl", "callback", &memory);
  assert(tiff);
  assert(TIFFSetField(tiff, TIFFTAG_IMAGEWIDTH, (uint32_t)8));
  assert(TIFFSetField(tiff, TIFFTAG_IMAGELENGTH, (uint32_t)6));
  assert(TIFFSetField(tiff, TIFFTAG_BITSPERSAMPLE, 8));
  assert(TIFFSetField(tiff, TIFFTAG_SAMPLESPERPIXEL, 1));
  assert(TIFFSetField(tiff, TIFFTAG_PHOTOMETRIC, PHOTOMETRIC_MINISBLACK));
  assert(TIFFSetField(tiff, TIFFTAG_COMPRESSION, COMPRESSION_NONE));
  assert(TIFFSetField(tiff, TIFFTAG_ROWSPERSTRIP, (uint32_t)2));
  uint8_t row[8];
  memset(row, 0x5a, sizeof(row));
  assert(TIFFWriteScanline(tiff, row, 4, 0) == 1);
  memset(row, 0x5b, sizeof(row));
  assert(TIFFWriteScanline(tiff, row, 5, 0) == 1);
  assert(TIFFWriteDirectory(tiff));
  TIFFClose(tiff);
  assert(memory.closed == 1 && memory.len > 0);

  assert(memory.len >= 16 && memory.data[0] == 'I' && memory.data[1] == 'I');
  size_t directory = little32(memory.data + 4);
  assert(directory <= memory.len - 2);
  uint16_t entries = little16(memory.data + directory);
  assert((size_t)entries <= (memory.len - directory - 2) / 12);
  uint32_t offsets_at = 0;
  for (uint16_t i = 0; i < entries; i++) {
    const uint8_t *entry = memory.data + directory + 2 + (size_t)i * 12;
    if (little16(entry) == TIFFTAG_STRIPOFFSETS) {
      assert(little16(entry + 2) == TIFF_LONG && little32(entry + 4) == 3);
      offsets_at = little32(entry + 8);
    }
  }
  assert(offsets_at && offsets_at <= memory.len - 12);
  uint32_t third = little32(memory.data + offsets_at + 8);
  assert(third >= 32 && third <= memory.len - 16);
  for (uint32_t at = third - 32; at < third; at++)
    assert(memory.data[at] == 0);
  save_memory(argv[2], &memory);
  free(memory.data);
  return 0;
}

int main(int argc, char **argv) {
  TIFFSetErrorHandler(NULL);
  TIFFSetWarningHandler(NULL);
  assert(argc >= 2);
  if (!strcmp(argv[1], "generate"))
    return generate(argc, argv);
  if (!strcmp(argv[1], "raw-clone"))
    return raw_clone(argc, argv);
  if (!strcmp(argv[1], "limit-failure"))
    return limit_failure(argc, argv);
  if (!strcmp(argv[1], "partial-scanline"))
    return partial_scanline(argc, argv);
  if (!strcmp(argv[1], "sparse-padding"))
    return sparse_padding(argc, argv);
  return 2;
}
