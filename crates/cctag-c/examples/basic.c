#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "cctag.h"

int main(void) {
    printf("cctag-c version: %s\n", cctag_version());

    /* Minimal white 64x64 grayscale image (replace with real camera pixels). */
    const uint32_t width = 64;
    const uint32_t height = 64;
    const size_t stride = width;
    uint8_t *gray = (uint8_t *)malloc(stride * height);
    if (!gray) {
        fprintf(stderr, "out of memory\n");
        return 1;
    }
    memset(gray, 255, stride * height);

    CctagResult result = {NULL, 0, NULL};
    CctagStatus status = cctag_detect_gray(gray, width, height, stride, 3, &result);
    free(gray);

    if (status != CCTAG_OK) {
        fprintf(
            stderr,
            "detection failed (code %d): %s\n",
            (int)status,
            result.error_message ? result.error_message : "unknown error"
        );
        cctag_result_free(&result);
        return 1;
    }

    printf("detected %zu marker(s)\n", result.len);
    for (size_t i = 0; i < result.len; ++i) {
        const CctagMarker *m = &result.markers[i];
        printf(
            "  [%zu] id=%s%zu center=(%.2f, %.2f) quality=%.3f status=%d level=%zu\n",
            i,
            m->has_id ? "" : "none/",
            m->id,
            m->cx,
            m->cy,
            m->quality,
            (int)m->status,
            m->pyramid_level
        );
    }

    cctag_result_free(&result);
    return 0;
}
