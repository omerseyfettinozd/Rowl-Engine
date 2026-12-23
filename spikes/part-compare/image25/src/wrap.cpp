#include "basisu_transcoder.h"
using namespace basist;
extern "C" void b25_init() { basisu_transcoder_init(); }
// out == nullptr → gereken bayt; başarısız → 0
extern "C" size_t b25_run(const uint8_t* d, uint32_t n, uint32_t fmt, uint8_t* out, size_t cap) {
    basisu_transcoder t;
    basisu_image_level_info li;
    if (!t.validate_header(d, n) || !t.start_transcoding(d, n) || !t.get_image_level_info(d, n, li, 0, 0)) return 0;
    auto f = (transcoder_texture_format)fmt;
    bool raw = basis_transcoder_format_is_uncompressed(f);
    uint32_t units = raw ? li.m_orig_width * li.m_orig_height : li.m_total_blocks;
    size_t need = (size_t)units * basis_get_bytes_per_block_or_pixel(f);
    if (!out) return need;
    if (cap < need || !t.transcode_image_level(d, n, 0, 0, out, units, f)) return 0;
    return need;
}
