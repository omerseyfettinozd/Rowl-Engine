// The few functions of Basis Universal that Rust calls. None of them lets an exception out.
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <new>

#include "transcoder/basisu_transcoder.h"
#include "transcoder/basisu_transcoder_uastc.h"
#include "zstd/zstd.h"

extern "C" void rowl_basis_begin() { basist::basisu_transcoder_init(); }

struct Info {
    uint32_t width, height, levels, uastc, flags, srgb;
};

// The file has to stay where it is as long as the reader is used.
extern "C" basist::ktx2_transcoder *rowl_basis_open(const uint8_t *file, uint32_t size, Info *info) try {
    auto *reader = new (std::nothrow) basist::ktx2_transcoder();
    if (!reader) return nullptr;
    if (!reader->init(file, size) || reader->get_faces() != 1 || reader->get_layers() > 1 ||
        !(reader->is_uastc() || reader->is_etc1s()) || !reader->start_transcoding()) {
        delete reader;
        return nullptr;
    }
    *info = {reader->get_width(), reader->get_height(), reader->get_levels(), reader->is_uastc(),
             reader->get_dfd_flags(), reader->is_srgb()};
    return reader;
} catch (...) {
    return nullptr;
}

extern "C" void rowl_basis_close(basist::ktx2_transcoder *reader) { delete reader; }

extern "C" bool rowl_basis_level(basist::ktx2_transcoder *reader, uint32_t level, uint32_t format,
                                 uint8_t *out, uint32_t units) try {
    return reader->transcode_image_level(level, 0, 0, out, units,
                                         static_cast<basist::transcoder_texture_format>(format));
} catch (...) {
    return false;
}

// The UASTC blocks of a level as the file has them, but unpacked. `size` has to be right.
extern "C" bool rowl_basis_uastc(const basist::ktx2_transcoder *reader, uint32_t level, uint8_t *out, size_t size) {
    const auto &levels = reader->get_level_index();
    if (level >= levels.size()) return false;
    const uint64_t from = levels[level].m_byte_offset.get_uint64();
    const uint64_t length = levels[level].m_byte_length.get_uint64();
    if (from > reader->get_data_size() || length > reader->get_data_size() - from) return false;
    const uint8_t *data = reader->get_data() + from;
    if (reader->get_header().m_supercompression_scheme == basist::KTX2_SS_ZSTANDARD)
        return ZSTD_decompress(out, size, data, length) == size;
    if (length != size) return false;
    std::memcpy(out, data, size);
    return true;
}

// Turns UASTC blocks into as many of another format. Any thread may do it.
extern "C" bool rowl_basis_blocks(const uint8_t *from, uint8_t *to, size_t count, uint32_t format) try {
    for (size_t at = 0; at < count; at++, from += 16, to += 16) {
        basist::uastc_block block;
        std::memcpy(&block, from, 16);
        bool done = false;
        switch (static_cast<basist::transcoder_texture_format>(format)) {
        case basist::transcoder_texture_format::cTFBC7_RGBA:
            done = basist::transcode_uastc_to_bc7(block, to);
            break;
        case basist::transcoder_texture_format::cTFASTC_4x4_RGBA:
            done = basist::transcode_uastc_to_astc(block, to);
            break;
        case basist::transcoder_texture_format::cTFETC2_RGBA:
            done = basist::transcode_uastc_to_etc2_rgba(block, to);
            break;
        default:
            break;
        }
        if (!done) return false;
    }
    return true;
} catch (...) {
    return false;
}

// The value of a note in the file and at least one zero; `nullptr` if there is none.
extern "C" const uint8_t *rowl_basis_note(basist::ktx2_transcoder *reader, const char *key, size_t *size) try {
    const auto *value = reader->find_key(key);
    if (!value) return nullptr;
    *size = value->size();
    return value->data();
} catch (...) {
    return nullptr;
}

#ifdef ROWL_ENCODER
#include "encoder/basisu_comp.h"

extern "C" void rowl_basis_begin_writing() { basisu::basisu_encoder_init(); }

struct Level {
    const uint8_t *rgba;
    uint32_t width, height;
};

static basisu::image picture(const Level &level) {
    basisu::image image(level.width, level.height);
    std::memcpy(image.get_ptr(), level.rgba, size_t(level.width) * level.height * 4);
    return image;
}

// Gives memory that `rowl_basis_free` takes back.
extern "C" uint8_t *rowl_basis_write(const Level *levels, uint32_t count, bool uastc, float rdo,
                                     uint32_t threads, const char *key, const char *value,
                                     size_t *size) try {
    basisu::job_pool pool(threads);
    basisu::basis_compressor_params params;
    params.set_format_mode(uastc ? basist::basis_tex_format::cUASTC_LDR_4x4 : basist::basis_tex_format::cETC1S);
    params.m_source_images.push_back(picture(levels[0]));
    if (count > 1) {
        params.m_source_mipmap_images.resize(1);
        for (uint32_t at = 1; at < count; at++)
            params.m_source_mipmap_images[0].push_back(picture(levels[at]));
    }
    params.set_srgb_options(true);
    params.m_status_output = false;
    params.m_multithreading = threads > 1;
    params.m_pJob_pool = &pool;
    params.m_create_ktx2_file = true;
    basist::add_key_value(params.m_key_values, key, value);
    if (uastc) {
        params.m_ktx2_uastc_supercompression = basist::KTX2_SS_ZSTANDARD;
        params.m_ktx2_zstd_supercompression_level = 3;
        params.m_rdo_uastc_ldr_4x4 = rdo > 0.0f;
        if (rdo > 0.0f) params.m_rdo_uastc_ldr_4x4_quality_scalar = rdo;
    } else {
        params.m_quality_level = 255;
    }
    basisu::basis_compressor writer;
    if (!writer.init(params) || writer.process() != basisu::basis_compressor::cECSuccess) return nullptr;
    const auto &file = writer.get_output_ktx2_file();
    if (file.empty()) return nullptr;
    auto *out = static_cast<uint8_t *>(std::malloc(file.size()));
    if (!out) return nullptr;
    std::memcpy(out, file.data(), file.size());
    *size = file.size();
    return out;
} catch (...) {
    return nullptr;
}

extern "C" void rowl_basis_free(uint8_t *file) { std::free(file); }
#endif
