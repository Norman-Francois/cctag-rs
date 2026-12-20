/* Detects CCTag markers in a binary grayscale PGM (P5, 8-bit) file.
 *
 * Usage: detect_pgm image.pgm [n_crowns]
 * Create a PGM from any image with e.g. ImageMagick: convert in.png out.pgm
 */
#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>

#include "cctag.h"

/* Reads the next whitespace/comment separated integer of a PGM header. */
static int read_int(FILE *f, unsigned long *out) {
    int c;
    do {
        c = fgetc(f);
        if (c == '#') {
            while (c != '\n' && c != EOF) c = fgetc(f);
        }
    } while (c != EOF && isspace(c));
    if (!isdigit(c)) return 0;
    unsigned long v = 0;
    while (isdigit(c)) {
        v = v * 10 + (unsigned long)(c - '0');
        c = fgetc(f);
    }
    *out = v; /* the whitespace after the number is consumed */
    return 1;
}

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr, "usage: %s image.pgm [n_crowns]\n", argv[0]);
        return 2;
    }
    size_t n_crowns = argc > 2 ? (size_t)atoi(argv[2]) : 3;

    FILE *f = fopen(argv[1], "rb");
    if (!f) { perror("fopen"); return 1; }
    if (fgetc(f) != 'P' || fgetc(f) != '5') {
        fprintf(stderr, "not a binary PGM (P5)\n");
        fclose(f);
        return 1;
    }
    unsigned long w = 0, h = 0, maxval = 0;
    if (!read_int(f, &w) || !read_int(f, &h) || !read_int(f, &maxval) ||
        w == 0 || h == 0 || maxval != 255) {
        fprintf(stderr, "unsupported PGM header (need 8-bit)\n");
        fclose(f);
        return 1;
    }
    uint8_t *pixels = (uint8_t *)malloc((size_t)w * h);
    if (!pixels || fread(pixels, 1, (size_t)w * h, f) != (size_t)w * h) {
        fprintf(stderr, "failed to read pixel data\n");
        free(pixels);
        fclose(f);
        return 1;
    }
    fclose(f);

    CctagResult res = {0};
    CctagStatus st = cctag_detect_gray(pixels, (uint32_t)w, (uint32_t)h, (size_t)w, n_crowns, &res);
    free(pixels);
    if (st != CCTAG_OK) {
        fprintf(stderr, "cctag error %d: %s\n", (int)st,
                res.error_message ? res.error_message : "unknown");
        cctag_result_free(&res);
        return 1;
    }

    size_t reliable = 0;
    for (size_t i = 0; i < res.len; ++i) {
        const CctagMarker *m = &res.markers[i];
        if (m->status != CCTAG_STATUS_RELIABLE || !m->has_id) continue;
        printf("id=%zu center=(%.2f, %.2f) quality=%.3f\n", m->id, m->cx, m->cy, m->quality);
        ++reliable;
    }
    printf("%zu reliable marker(s) / %zu candidate(s)\n", reliable, res.len);
    cctag_result_free(&res);
    return 0;
}
