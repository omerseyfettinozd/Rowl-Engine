/**
 * c_api_character_animation.cpp
 *
 * Karakter ifade animasyonu C API yuzeyi
 * (ROWL_ENGINE_CAPABILITY_CHARACTER_ANIMATION = 67108864). Eklemeli; eski
 * giris noktalarina dokunulmaz. Durum Engine'dedir (m_charAnimators; aux-map
 * ikizi YOK — D13 aux kilitlerine girilmez). Guard disiplini E2b emsali:
 * olu -> INVALID_HANDLE, yabanci-thread -> WRONG_THREAD damgasi + red.
 * Tum girisler noexcept sinirinda; istisna yutulur (UNKNOWN_ERROR).
 */

#include "c_api_internal.hpp"
#include "rowl/scene/character_animation.hpp"

#include <cstring>
#include <string>
#include <vector>

namespace {

// 256 KiB tasiyici siniri (karakter katmanlari emsali): uzeri red.
constexpr std::size_t kMaxAnimationInputBytes = 256 * 1024;

inline bool guardAnimation(RowlEngineHandle handle, const char* op,
                           RowlEngine_ResultCode& out) noexcept {
    switch (classifyHandle(handle)) {
        case HandleStanding::Dead:
            out = ROWL_RESULT_INVALID_HANDLE;
            return false;
        case HandleStanding::Foreign:
            stampWrongThread(handle, op);
            out = ROWL_RESULT_WRONG_THREAD;
            return false;
        case HandleStanding::Mine:
            return true;
    }
    out = ROWL_RESULT_UNKNOWN_ERROR;
    return false;
}

// Sinirli tarama: NUL bulunamazsa (asiri uzun) false.
inline bool boundedInput(const char* value, std::string& out) noexcept {
    if (value == nullptr) return false;
    const void* nul = std::memchr(value, '\0', kMaxAnimationInputBytes + 1);
    if (nul == nullptr) return false;
    try {
        out.assign(value, static_cast<const char*>(nul));
    } catch (...) {
        return false;
    }
    return true;
}

} // namespace

extern "C" {

RowlEngine_ResultCode RowlEngine_ValidateCharacterAnimationJson(
    const char* animationJsonUtf8, char* buffer, uint32_t bufferSize,
    uint32_t* outRequiredSize) {
    std::string input;
    if (!boundedInput(animationJsonUtf8, input)) return ROWL_RESULT_INVALID_ARGUMENT;
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        nlohmann::json report;
        report["ok"] = false;
        report["error"] = "";
        report["normalized"] = nullptr;
        report["assets"] = nlohmann::json::array();
        const auto parsed = nlohmann::json::parse(input, nullptr, false);
        if (parsed.is_discarded()) {
            report["error"] = "animation JSON could not be parsed";
        } else {
            Rowl::Scene::CharacterAnimationSpec spec;
            std::string error;
            if (Rowl::Scene::parseCharacterAnimation(parsed, spec, error)) {
                report["ok"] = true;
                report["normalized"] = Rowl::Scene::characterAnimationToJson(spec);
                report["assets"] = spec.assets();
            } else {
                report["error"] = error;
            }
        }
        return copyUtf8ToCaller(report.dump(), buffer, bufferSize, outRequiredSize);
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

RowlEngine_ResultCode RowlEngine_SliceSpriteSheetJson(
    int textureWidth, int textureHeight, int cols, int rows, int count,
    char* buffer, uint32_t bufferSize, uint32_t* outRequiredSize) {
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        std::vector<Rowl::Scene::SpriteSheetCell> cells;
        std::string error;
        if (!Rowl::Scene::sliceSpriteSheet(textureWidth, textureHeight, cols, rows,
                                           count, cells, error)) {
            return ROWL_RESULT_INVALID_ARGUMENT;
        }
        nlohmann::json out = nlohmann::json::array();
        for (const auto& c : cells) {
            out.push_back({{"x", c.x}, {"y", c.y}, {"w", c.w}, {"h", c.h}});
        }
        return copyUtf8ToCaller(out.dump(), buffer, bufferSize, outRequiredSize);
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

RowlEngine_ResultCode RowlEngine_GetCharacterAnimationStateJson(
    RowlEngineHandle handle, char* buffer, uint32_t bufferSize,
    uint32_t* outRequiredSize) {
    RowlEngine_ResultCode guard = ROWL_RESULT_OK;
    if (!guardAnimation(handle, "get_character_animation_state", guard)) return guard;
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        auto engine = toEngineChecked(handle);
        if (!engine) return ROWL_RESULT_INVALID_HANDLE;
        return copyUtf8ToCaller(engine->characterAnimationStateJson(), buffer,
                                bufferSize, outRequiredSize);
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

RowlEngine_ResultCode RowlEngine_SetCharacterAnimationExpression(
    RowlEngineHandle handle, const char* characterIdUtf8,
    const char* expressionUtf8, float transitionSeconds) {
    RowlEngine_ResultCode guard = ROWL_RESULT_OK;
    if (!guardAnimation(handle, "set_character_animation_expression", guard)) return guard;
    std::string id;
    std::string expression;
    if (!boundedInput(characterIdUtf8, id) || !boundedInput(expressionUtf8, expression)) {
        return ROWL_RESULT_INVALID_ARGUMENT;
    }
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        auto engine = toEngineChecked(handle);
        if (!engine) return ROWL_RESULT_INVALID_HANDLE;
        std::string error;
        return engine->setCharacterAnimationExpression(id, expression,
                                                       transitionSeconds, error)
                   ? ROWL_RESULT_OK
                   : ROWL_RESULT_INVALID_ARGUMENT;
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

RowlEngine_ResultCode RowlEngine_SetCharacterAnimationTalking(
    RowlEngineHandle handle, const char* characterIdUtf8, int talkingMode) {
    RowlEngine_ResultCode guard = ROWL_RESULT_OK;
    if (!guardAnimation(handle, "set_character_animation_talking", guard)) return guard;
    std::string id;
    if (!boundedInput(characterIdUtf8, id)) return ROWL_RESULT_INVALID_ARGUMENT;
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        auto engine = toEngineChecked(handle);
        if (!engine) return ROWL_RESULT_INVALID_HANDLE;
        std::string error;
        return engine->setCharacterAnimationTalking(id, talkingMode, error)
                   ? ROWL_RESULT_OK
                   : ROWL_RESULT_INVALID_ARGUMENT;
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

RowlEngine_ResultCode RowlEngine_SetCharacterAnimationSeed(
    RowlEngineHandle handle, const char* characterIdUtf8, uint64_t seed) {
    RowlEngine_ResultCode guard = ROWL_RESULT_OK;
    if (!guardAnimation(handle, "set_character_animation_seed", guard)) return guard;
    std::string id;
    if (!boundedInput(characterIdUtf8, id)) return ROWL_RESULT_INVALID_ARGUMENT;
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        auto engine = toEngineChecked(handle);
        if (!engine) return ROWL_RESULT_INVALID_HANDLE;
        std::string error;
        return engine->setCharacterAnimationSeed(id, seed, error)
                   ? ROWL_RESULT_OK
                   : ROWL_RESULT_INVALID_ARGUMENT;
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

RowlEngine_ResultCode RowlEngine_SetCharacterAnimationLayerVisible(
    RowlEngineHandle handle, const char* characterIdUtf8,
    const char* layerNameUtf8, int visible) {
    RowlEngine_ResultCode guard = ROWL_RESULT_OK;
    if (!guardAnimation(handle, "set_character_animation_layer_visible", guard)) return guard;
    std::string id;
    std::string layer;
    if (!boundedInput(characterIdUtf8, id) || !boundedInput(layerNameUtf8, layer)) {
        return ROWL_RESULT_INVALID_ARGUMENT;
    }
    return invokeNoexcept<RowlEngine_ResultCode>([&] {
        auto engine = toEngineChecked(handle);
        if (!engine) return ROWL_RESULT_INVALID_HANDLE;
        std::string error;
        return engine->setCharacterAnimationLayerVisible(id, layer, visible != 0, error)
                   ? ROWL_RESULT_OK
                   : ROWL_RESULT_INVALID_ARGUMENT;
    }, ROWL_RESULT_UNKNOWN_ERROR);
}

} // extern "C"
