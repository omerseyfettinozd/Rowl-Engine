// C++ Basis açıcısına bozuk dosya: ASan+UBSan altında, her deneme ayrı çocuk süreçte. Kullanım: bozuk <dosya.ktx2> <deneme>
#include "basisu_transcoder.h"
#include <cstdio>
#include <cstdlib>
#include <vector>
#include <sys/wait.h>
#include <unistd.h>
using namespace basist;
int main(int c, char** v) {
    FILE* f = fopen(v[1], "rb"); std::vector<uint8_t> r; int ch; while ((ch = fgetc(f)) != EOF) r.push_back(ch);
    size_t at = 0; while (!(r[at] == 0x73 && r[at + 1] == 0x42 && r[at + 2] == 0x13 && r[at + 3] == 0)) at++;
    std::vector<uint8_t> b(r.begin() + at, r.end());
    basisu_transcoder_init();
#ifdef ESKI
    static etc1_global_selector_codebook* cb = nullptr;
#endif
    uint64_t x = 0x9E3779B97F4A7C15ull; int cokme = 0, n = atoi(v[2]);
    for (int i = 0; i < n; i++) {
        std::vector<uint8_t> m = b;
        for (int k = 0; k < 12; k++) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; m[(x >> 16) % (i % 2 ? m.size() : (m.size() < 300 ? m.size() : 300))] = (uint8_t)x; }
        if (i % 5 == 0) m.resize((x >> 20) % b.size());
        m.shrink_to_fit();
        pid_t p = fork();
        if (!p) {
            alarm(10);
            basisu_transcoder t; basisu_image_level_info li;
            if (t.validate_header(m.data(), m.size()) && t.start_transcoding(m.data(), m.size()) && t.get_image_level_info(m.data(), m.size(), li, 0, 0) && li.m_total_blocks < (1u << 22)) {
                std::vector<uint8_t> o((size_t)li.m_total_blocks * 16);
                t.transcode_image_level(m.data(), m.size(), 0, 0, o.data(), li.m_total_blocks, transcoder_texture_format::cTFBC7_RGBA);
            }
            _exit(0);
        }
        int s; waitpid(p, &s, 0); if (!WIFEXITED(s) || WEXITSTATUS(s)) cokme++;
    }
    printf("%s deneme=%d hata=%d\n", v[1], n, cokme);
}
