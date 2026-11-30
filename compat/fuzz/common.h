#ifndef VTIFF_C_FUZZ_COMMON_H
#define VTIFF_C_FUZZ_COMMON_H

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <tiffio.h>

struct fuzz_input {
    const uint8_t *file;
    size_t file_size;
    const uint8_t *actions;
    size_t action_size;
};

/* Corpus records keep the TIFF byte stream separate from state-machine
 * commands. Invalid or mutated lengths are clamped, so arbitrary input still
 * reaches the parser instead of only exercising the framing code. */
static inline struct fuzz_input fuzz_split(const uint8_t *data, size_t size) {
    struct fuzz_input input = {0};
    if (size <= 4) {
        input.file = data;
        input.file_size = size;
        return input;
    }
    uint32_t declared = (uint32_t)data[0] | ((uint32_t)data[1] << 8) |
                        ((uint32_t)data[2] << 16) | ((uint32_t)data[3] << 24);
    size_t available = size - 4;
    size_t file_size = declared <= available ? declared : available;
    input.file = data + 4;
    input.file_size = file_size;
    input.actions = data + 4 + file_size;
    input.action_size = available - file_size;
    return input;
}

struct fuzz_memory {
    const uint8_t *data;
    size_t size;
    size_t position;
    unsigned closed;
};

static inline tmsize_t fuzz_read(thandle_t opaque, void *output, tmsize_t requested) {
    struct fuzz_memory *memory = (struct fuzz_memory *)opaque;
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

static inline toff_t fuzz_seek(thandle_t opaque, toff_t offset, int origin) {
    struct fuzz_memory *memory = (struct fuzz_memory *)opaque;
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
    if (next > memory->size)
        return (toff_t)-1;
    memory->position = (size_t)next;
    return (toff_t)next;
}

static inline toff_t fuzz_size(thandle_t opaque) {
    struct fuzz_memory *memory = (struct fuzz_memory *)opaque;
    return memory ? (toff_t)memory->size : 0;
}

static inline int fuzz_close(thandle_t opaque) {
    struct fuzz_memory *memory = (struct fuzz_memory *)opaque;
    if (memory)
        memory->closed++;
    return 0;
}

static inline uint64_t fuzz_word(const struct fuzz_input *input, size_t *cursor) {
    const uint8_t *bytes = input->action_size ? input->actions : input->file;
    size_t length = input->action_size ? input->action_size : input->file_size;
    if (!length)
        return 0;
    uint64_t value = 0;
    for (unsigned i = 0; i < 8; i++) {
        value |= (uint64_t)bytes[*cursor % length] << (8 * i);
        (*cursor)++;
    }
    return value;
}

static inline void fuzz_guard(uint8_t *allocation, size_t payload, uint8_t marker) {
    for (size_t i = 0; i < 32; i++)
        if (allocation[payload + i] != marker)
            abort();
}

#ifdef VTIFF_STANDALONE
static inline int fuzz_replay_main(int argc, char **argv,
                                   int (*test_one)(const uint8_t *, size_t)) {
    if (argc < 2)
        return 2;
    for (int i = 1; i < argc; i++) {
        FILE *stream = fopen(argv[i], "rb");
        if (!stream)
            return 2;
        if (fseek(stream, 0, SEEK_END) || ftell(stream) < 0) {
            fclose(stream);
            return 2;
        }
        long end = ftell(stream);
        rewind(stream);
        size_t size = (size_t)end;
        uint8_t *data = (uint8_t *)malloc(size ? size : 1);
        if (!data || (size && fread(data, 1, size, stream) != size)) {
            free(data);
            fclose(stream);
            return 2;
        }
        fclose(stream);
        test_one(data, size);
        free(data);
    }
    return 0;
}
#endif

#endif
