#include "rowl/scene/character_animation.hpp"

#include <algorithm>
#include <cmath>
#include <map>
#include <set>

namespace Rowl::Scene {

namespace {

constexpr std::size_t kMaxAssetPathBytes = 4096;
constexpr std::size_t kMaxNameBytes = 256;
constexpr std::size_t kMaxMissingDiagnostics = 64;
constexpr double kFrameEpsilon = 1e-6;

bool validAssetPath(const std::string& path) {
    return !path.empty() && path.size() <= kMaxAssetPathBytes &&
           path.find('\0') == std::string::npos;
}

bool validName(const std::string& name) {
    return !name.empty() && name.size() <= kMaxNameBytes &&
           name.find('\0') == std::string::npos;
}

// Tam sayi oku: integer ya da tam degerli float kabul (4 ve 4.0).
bool readInt(const nlohmann::json& obj, const char* key, int& out, bool& present,
             std::string& outError) {
    present = obj.contains(key);
    if (!present) return true;
    const auto& v = obj.at(key);
    if (v.is_number_integer()) {
        const auto raw = v.get<long long>();
        if (raw < -1'000'000 || raw > 1'000'000) {
            outError = std::string("'") + key + "' out of range";
            return false;
        }
        out = static_cast<int>(raw);
        return true;
    }
    if (v.is_number_float()) {
        const double d = v.get<double>();
        if (!std::isfinite(d) || std::floor(d) != d || std::abs(d) > 1'000'000.0) {
            outError = std::string("'") + key + "' must be an integer";
            return false;
        }
        out = static_cast<int>(d);
        return true;
    }
    outError = std::string("'") + key + "' must be an integer";
    return false;
}

bool readFloat(const nlohmann::json& obj, const char* key, float& out,
               std::string& outError) {
    if (!obj.contains(key)) return true;
    const auto& v = obj.at(key);
    if (!v.is_number()) {
        outError = std::string("'") + key + "' must be a number";
        return false;
    }
    const double d = v.get<double>();
    if (!std::isfinite(d)) {
        outError = std::string("'") + key + "' must be finite";
        return false;
    }
    out = static_cast<float>(d);
    return true;
}

bool readBool(const nlohmann::json& obj, const char* key, bool& out,
              std::string& outError) {
    if (!obj.contains(key)) return true;
    const auto& v = obj.at(key);
    if (v.is_boolean()) {
        out = v.get<bool>();
        return true;
    }
    if (v.is_number()) {
        out = v.get<double>() != 0.0;
        return true;
    }
    outError = std::string("'") + key + "' must be a boolean";
    return false;
}

bool readString(const nlohmann::json& obj, const char* key, std::string& out,
                std::string& outError) {
    if (!obj.contains(key)) return true;
    const auto& v = obj.at(key);
    if (!v.is_string()) {
        outError = std::string("'") + key + "' must be a string";
        return false;
    }
    out = v.get<std::string>();
    return true;
}

bool readAsset(const nlohmann::json& obj, const char* key, std::string& out,
               bool required, std::string& outError) {
    if (!obj.contains(key)) {
        if (required) {
            outError = std::string("'") + key + "' is required";
            return false;
        }
        return true;
    }
    std::string value;
    if (!readString(obj, key, value, outError)) return false;
    if (value.empty() && !required) {
        out.clear();
        return true;
    }
    if (!validAssetPath(value)) {
        outError = std::string("'") + key + "' is not a valid asset path";
        return false;
    }
    out = std::move(value);
    return true;
}

std::optional<ExpressionLayerRole> roleFromName(const std::string& name) {
    if (name == "static" || name == "pose" || name == "base") return ExpressionLayerRole::Static;
    if (name == "blink" || name == "eyes") return ExpressionLayerRole::Blink;
    if (name == "talk" || name == "mouth") return ExpressionLayerRole::Talk;
    return std::nullopt;
}

std::optional<ExpressionKind> kindFromName(const std::string& name) {
    if (name == "image") return ExpressionKind::Image;
    if (name == "sequence") return ExpressionKind::Sequence;
    if (name == "layered") return ExpressionKind::Layered;
    if (name == "skeleton") return ExpressionKind::Skeleton;
    return std::nullopt;
}

bool parseLayer(const nlohmann::json& obj, std::size_t index,
                ExpressionLayer& out, std::string& outError) {
    if (!obj.is_object()) {
        outError = "layer must be an object";
        return false;
    }
    ExpressionLayer layer;
    layer.name = "layer" + std::to_string(index);
    if (!readString(obj, "name", layer.name, outError)) return false;
    if (!validName(layer.name)) {
        outError = "layer name is empty or too long";
        return false;
    }
    std::string roleName = "static";
    if (!readString(obj, "role", roleName, outError)) return false;
    const auto role = roleFromName(roleName);
    if (!role) {
        outError = "layer '" + layer.name + "': unknown role '" + roleName +
                   "' (static|blink|talk)";
        return false;
    }
    layer.role = *role;
    if (!readBool(obj, "visible", layer.visible, outError) ||
        !readFloat(obj, "opacity", layer.opacity, outError)) {
        outError = "layer '" + layer.name + "': " + outError;
        return false;
    }
    layer.opacity = std::clamp(layer.opacity, 0.0f, 1.0f);

    std::string seqError;
    switch (layer.role) {
        case ExpressionLayerRole::Static:
            if (hasFrameSequenceFields(obj)) {
                FrameSequence seq;
                if (!parseFrameSequence(obj, true, seq, seqError)) {
                    outError = "layer '" + layer.name + "': " + seqError;
                    return false;
                }
                layer.sequence = std::move(seq);
            } else if (!readAsset(obj, "image", layer.image, true, seqError)) {
                outError = "layer '" + layer.name + "': " + seqError;
                return false;
            }
            break;
        case ExpressionLayerRole::Blink:
        case ExpressionLayerRole::Talk: {
            if (!hasFrameSequenceFields(obj)) {
                outError = "layer '" + layer.name + "': " +
                           expressionLayerRoleName(layer.role) +
                           " layer needs 'frames' or 'sheet'";
                return false;
            }
            const bool defaultLoop = layer.role == ExpressionLayerRole::Talk;
            FrameSequence seq;
            if (!parseFrameSequence(obj, defaultLoop, seq, seqError) ||
                !readAsset(obj, "idle", layer.idle, false, seqError)) {
                outError = "layer '" + layer.name + "': " + seqError;
                return false;
            }
            // Goz kirpma her zaman tek gecistir (dongu anlamsiz).
            if (layer.role == ExpressionLayerRole::Blink) seq.loop = false;
            layer.sequence = std::move(seq);
            break;
        }
    }

    if (layer.role == ExpressionLayerRole::Blink) {
        if (obj.contains("interval")) {
            const auto& iv = obj.at("interval");
            if (!iv.is_array() || iv.size() != 2 || !iv[0].is_number() ||
                !iv[1].is_number()) {
                outError = "layer '" + layer.name +
                           "': 'interval' must be [min, max] seconds";
                return false;
            }
            layer.blinkMinSeconds = iv[0].get<float>();
            layer.blinkMaxSeconds = iv[1].get<float>();
        }
        if (!readFloat(obj, "blink_min", layer.blinkMinSeconds, seqError) ||
            !readFloat(obj, "blink_max", layer.blinkMaxSeconds, seqError)) {
            outError = "layer '" + layer.name + "': " + seqError;
            return false;
        }
        if (!std::isfinite(layer.blinkMinSeconds) ||
            !std::isfinite(layer.blinkMaxSeconds) ||
            layer.blinkMinSeconds <= 0.0f ||
            layer.blinkMaxSeconds < layer.blinkMinSeconds ||
            layer.blinkMaxSeconds > kMaxBlinkIntervalSeconds) {
            outError = "layer '" + layer.name +
                       "': blink interval must satisfy 0 < min <= max <= 120";
            return false;
        }
    }
    out = std::move(layer);
    return true;
}

bool parseExpression(const std::string& name, const nlohmann::json& obj,
                     ExpressionDef& out, std::string& outError) {
    const auto fail = [&](const std::string& message) {
        outError = "expression '" + name + "': " + message;
        return false;
    };
    if (!validName(name)) {
        outError = "expression name is empty or too long";
        return false;
    }
    if (!obj.is_object()) return fail("must be an object");

    ExpressionDef def;
    def.name = name;
    std::string kindName;
    std::string err;
    if (!readString(obj, "kind", kindName, err)) return fail(err);
    if (kindName.empty()) {
        if (obj.contains("layers")) kindName = "layered";
        else if (hasFrameSequenceFields(obj)) kindName = "sequence";
        else if (obj.contains("skeleton")) kindName = "skeleton";
        else kindName = "image";
    }
    const auto kind = kindFromName(kindName);
    if (!kind) return fail("unknown kind '" + kindName + "' (image|sequence|layered|skeleton)");
    def.kind = *kind;

    switch (def.kind) {
        case ExpressionKind::Image:
            if (!readAsset(obj, "image", def.image, true, err)) return fail(err);
            break;
        case ExpressionKind::Sequence:
            if (!parseFrameSequence(obj, true, def.sequence, err)) return fail(err);
            break;
        case ExpressionKind::Layered: {
            if (!obj.contains("layers") || !obj.at("layers").is_array()) {
                return fail("'layers' must be an array");
            }
            const auto& layers = obj.at("layers");
            if (layers.empty() || layers.size() > kMaxExpressionLayers) {
                return fail("'layers' must hold 1.." +
                            std::to_string(kMaxExpressionLayers) + " entries");
            }
            std::set<std::string> seen;
            for (std::size_t i = 0; i < layers.size(); ++i) {
                ExpressionLayer layer;
                if (!parseLayer(layers[i], i, layer, err)) return fail(err);
                if (!seen.insert(layer.name).second) {
                    return fail("duplicate layer name '" + layer.name + "'");
                }
                def.layers.push_back(std::move(layer));
            }
            break;
        }
        case ExpressionKind::Skeleton:
            if (!obj.contains("skeleton") || !obj.at("skeleton").is_object()) {
                return fail("'skeleton' must be an object");
            }
            def.skeleton = obj.at("skeleton");
            if (!readAsset(obj, "fallback", def.fallback, false, err)) return fail(err);
            break;
    }
    out = std::move(def);
    return true;
}

nlohmann::json layerToJson(const ExpressionLayer& layer) {
    nlohmann::json j;
    j["name"] = layer.name;
    j["role"] = expressionLayerRoleName(layer.role);
    if (layer.sequence) writeFrameSequence(*layer.sequence, j);
    if (!layer.image.empty()) j["image"] = layer.image;
    if (!layer.idle.empty()) j["idle"] = layer.idle;
    if (!layer.visible) j["visible"] = false;
    if (layer.opacity != 1.0f) j["opacity"] = layer.opacity;
    if (layer.role == ExpressionLayerRole::Blink) {
        j["interval"] = {layer.blinkMinSeconds, layer.blinkMaxSeconds};
    }
    return j;
}

nlohmann::json expressionToJson(const ExpressionDef& def) {
    nlohmann::json j;
    j["kind"] = expressionKindName(def.kind);
    switch (def.kind) {
        case ExpressionKind::Image: j["image"] = def.image; break;
        case ExpressionKind::Sequence: writeFrameSequence(def.sequence, j); break;
        case ExpressionKind::Layered: {
            nlohmann::json layers = nlohmann::json::array();
            for (const auto& layer : def.layers) layers.push_back(layerToJson(layer));
            j["layers"] = std::move(layers);
            break;
        }
        case ExpressionKind::Skeleton:
            j["skeleton"] = def.skeleton;
            if (!def.fallback.empty()) j["fallback"] = def.fallback;
            break;
    }
    return j;
}

void appendSequenceAssets(const FrameSequence& seq, std::vector<std::string>& out) {
    for (auto& a : seq.assets()) out.push_back(std::move(a));
}

void addDraw(std::vector<AnimationDraw>& out, FrameRef ref, float opacity,
             const std::string& layer) {
    if (ref.asset.empty() || !(opacity > 0.0f)) return;
    AnimationDraw draw;
    draw.asset = std::move(ref.asset);
    draw.sheetCols = ref.sheetCols;
    draw.sheetRows = ref.sheetRows;
    draw.cell = ref.cell;
    draw.opacity = std::clamp(opacity, 0.0f, 1.0f);
    draw.layer = layer;
    out.push_back(std::move(draw));
}

FrameRef plainRef(const std::string& asset) {
    FrameRef ref;
    ref.asset = asset;
    return ref;
}

double sanitizeSeconds(float seconds) {
    if (!std::isfinite(seconds) || seconds <= 0.0f) return 0.0;
    return std::min(static_cast<double>(seconds),
                    static_cast<double>(kMaxAnimationTransitionSeconds));
}

} // namespace

// ── RNG ─────────────────────────────────────────────────────────────────────
uint64_t AnimationRng::nextU64() noexcept {
    uint64_t z = (m_state += 0x9E3779B97F4A7C15ULL);
    z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ULL;
    z = (z ^ (z >> 27)) * 0x94D049BB133111EBULL;
    return z ^ (z >> 31);
}

double AnimationRng::nextUnit() noexcept {
    return static_cast<double>(nextU64() >> 11) * (1.0 / 9007199254740992.0);
}

double AnimationRng::uniform(double lo, double hi) noexcept {
    if (!(hi > lo)) return lo;
    return lo + (hi - lo) * nextUnit();
}

// ── Sprite sayfasi ──────────────────────────────────────────────────────────
bool sliceSpriteSheet(int textureWidth, int textureHeight, int cols, int rows,
                      int count, std::vector<SpriteSheetCell>& out,
                      std::string& outError) {
    if (textureWidth <= 0 || textureHeight <= 0) {
        outError = "sprite sheet texture size must be positive";
        return false;
    }
    if (cols < 1 || rows < 1 || cols > kMaxSpriteSheetGrid || rows > kMaxSpriteSheetGrid) {
        outError = "sprite sheet grid must be 1..64 columns and rows";
        return false;
    }
    const int cells = cols * rows;
    const int n = count <= 0 ? cells : count;
    if (n > cells || n > kMaxAnimationFrames) {
        outError = "sprite sheet frame count " + std::to_string(n) +
                   " exceeds the grid (" + std::to_string(cells) + " cells)";
        return false;
    }
    if (textureWidth % cols != 0 || textureHeight % rows != 0) {
        outError = "sprite sheet " + std::to_string(textureWidth) + "x" +
                   std::to_string(textureHeight) + " is not divisible into a " +
                   std::to_string(cols) + "x" + std::to_string(rows) + " grid";
        return false;
    }
    const int cellW = textureWidth / cols;
    const int cellH = textureHeight / rows;
    std::vector<SpriteSheetCell> cellsOut;
    cellsOut.reserve(static_cast<std::size_t>(n));
    for (int i = 0; i < n; ++i) {
        SpriteSheetCell cell;
        cell.x = static_cast<float>((i % cols) * cellW);
        cell.y = static_cast<float>((i / cols) * cellH);
        cell.w = static_cast<float>(cellW);
        cell.h = static_cast<float>(cellH);
        cellsOut.push_back(cell);
    }
    out = std::move(cellsOut);
    return true;
}

// ── Kare dizisi ─────────────────────────────────────────────────────────────
int FrameSequence::frameCount() const noexcept {
    if (source == FrameSource::Files) return static_cast<int>(files.size());
    if (cols < 1 || rows < 1) return 0;
    return count > 0 ? count : cols * rows;
}

double FrameSequence::durationSeconds() const noexcept {
    const int n = frameCount();
    if (n <= 0 || !(fps > 0.0f)) return 0.0;
    return static_cast<double>(n) / static_cast<double>(fps);
}

int FrameSequence::frameIndexAt(double elapsedSeconds) const noexcept {
    const int n = frameCount();
    if (n <= 1 || !(fps > 0.0f)) return 0;
    if (!std::isfinite(elapsedSeconds) || elapsedSeconds <= 0.0) return 0;
    const double raw = std::floor(elapsedSeconds * static_cast<double>(fps) + kFrameEpsilon);
    if (loop) {
        const double wrapped = std::fmod(raw, static_cast<double>(n));
        return static_cast<int>(wrapped);
    }
    return raw >= static_cast<double>(n - 1) ? n - 1 : static_cast<int>(raw);
}

bool FrameSequence::finishedAt(double elapsedSeconds) const noexcept {
    if (loop) return false;
    const int n = frameCount();
    if (n <= 0 || !(fps > 0.0f)) return true;
    if (!std::isfinite(elapsedSeconds)) return false;
    return elapsedSeconds * static_cast<double>(fps) + kFrameEpsilon >= static_cast<double>(n);
}

FrameRef FrameSequence::frameRef(int index) const {
    FrameRef ref;
    const int n = frameCount();
    if (n <= 0) return ref;
    index = std::clamp(index, 0, n - 1);
    if (source == FrameSource::Files) {
        ref.asset = files[static_cast<std::size_t>(index)];
    } else {
        ref.asset = sheet;
        ref.sheetCols = cols;
        ref.sheetRows = rows;
        ref.cell = index;
    }
    return ref;
}

std::vector<std::string> FrameSequence::assets() const {
    if (source == FrameSource::Sheet) {
        return sheet.empty() ? std::vector<std::string>{} : std::vector<std::string>{sheet};
    }
    std::vector<std::string> out;
    std::set<std::string> seen;
    for (const auto& f : files) {
        if (seen.insert(f).second) out.push_back(f);
    }
    return out;
}

bool hasFrameSequenceFields(const nlohmann::json& obj) {
    return obj.is_object() && (obj.contains("frames") || obj.contains("sheet"));
}

bool parseFrameSequence(const nlohmann::json& obj, bool defaultLoop,
                        FrameSequence& out, std::string& outError) {
    if (!obj.is_object()) {
        outError = "frame sequence must be an object";
        return false;
    }
    const bool hasFrames = obj.contains("frames");
    const bool hasSheet = obj.contains("sheet");
    if (hasFrames == hasSheet) {
        outError = hasFrames ? "use either 'frames' or 'sheet', not both"
                             : "frame sequence needs 'frames' or 'sheet'";
        return false;
    }
    FrameSequence seq;
    seq.loop = defaultLoop;
    if (hasFrames) {
        seq.source = FrameSource::Files;
        const auto& frames = obj.at("frames");
        if (!frames.is_array() || frames.empty() ||
            frames.size() > static_cast<std::size_t>(kMaxAnimationFrames)) {
            outError = "'frames' must be an array of 1..512 asset paths";
            return false;
        }
        for (std::size_t i = 0; i < frames.size(); ++i) {
            if (!frames[i].is_string() || !validAssetPath(frames[i].get<std::string>())) {
                outError = "'frames'[" + std::to_string(i) + "] is not a valid asset path";
                return false;
            }
            seq.files.push_back(frames[i].get<std::string>());
        }
    } else {
        seq.source = FrameSource::Sheet;
        if (!readAsset(obj, "sheet", seq.sheet, true, outError)) return false;
        bool present = false;
        if (!readInt(obj, "cols", seq.cols, present, outError)) return false;
        if (!present) { outError = "'cols' is required for a sprite sheet"; return false; }
        if (!readInt(obj, "rows", seq.rows, present, outError)) return false;
        if (!present) { outError = "'rows' is required for a sprite sheet"; return false; }
        if (!readInt(obj, "count", seq.count, present, outError)) return false;
        if (seq.cols < 1 || seq.rows < 1 || seq.cols > kMaxSpriteSheetGrid ||
            seq.rows > kMaxSpriteSheetGrid) {
            outError = "sprite sheet grid must be 1..64 columns and rows";
            return false;
        }
        const int cells = seq.cols * seq.rows;
        if (seq.count < 0 || seq.count > cells) {
            outError = "'count' must be 0..cols*rows (" + std::to_string(cells) + ")";
            return false;
        }
        if (seq.frameCount() > kMaxAnimationFrames) {
            outError = "sprite sheet exceeds 512 frames";
            return false;
        }
    }
    if (!readFloat(obj, "fps", seq.fps, outError)) return false;
    if (!(seq.fps > 0.0f) || seq.fps > kMaxAnimationFps) {
        outError = "'fps' must be in (0, 120]";
        return false;
    }
    if (!readBool(obj, "loop", seq.loop, outError)) return false;
    out = std::move(seq);
    return true;
}

void writeFrameSequence(const FrameSequence& seq, nlohmann::json& obj) {
    if (seq.source == FrameSource::Files) {
        obj["frames"] = seq.files;
    } else {
        obj["sheet"] = seq.sheet;
        obj["cols"] = seq.cols;
        obj["rows"] = seq.rows;
        if (seq.count > 0) obj["count"] = seq.count;
    }
    obj["fps"] = seq.fps;
    obj["loop"] = seq.loop;
}

// ── Ifadeler ────────────────────────────────────────────────────────────────
const char* expressionLayerRoleName(ExpressionLayerRole role) noexcept {
    switch (role) {
        case ExpressionLayerRole::Static: return "static";
        case ExpressionLayerRole::Blink: return "blink";
        case ExpressionLayerRole::Talk: return "talk";
    }
    return "static";
}

const char* expressionKindName(ExpressionKind kind) noexcept {
    switch (kind) {
        case ExpressionKind::Image: return "image";
        case ExpressionKind::Sequence: return "sequence";
        case ExpressionKind::Layered: return "layered";
        case ExpressionKind::Skeleton: return "skeleton";
    }
    return "image";
}

std::string ExpressionDef::primaryAsset() const {
    switch (kind) {
        case ExpressionKind::Image: return image;
        case ExpressionKind::Sequence: return sequence.frameRef(0).asset;
        case ExpressionKind::Layered:
            for (const auto& layer : layers) {
                if (layer.role != ExpressionLayerRole::Static || !layer.visible) continue;
                if (layer.sequence) return layer.sequence->frameRef(0).asset;
                return layer.image;
            }
            for (const auto& layer : layers) {
                if (!layer.idle.empty()) return layer.idle;
                if (layer.sequence) return layer.sequence->frameRef(0).asset;
            }
            return {};
        case ExpressionKind::Skeleton: return fallback;
    }
    return {};
}

std::vector<std::string> ExpressionDef::assets() const {
    std::vector<std::string> out;
    switch (kind) {
        case ExpressionKind::Image: out.push_back(image); break;
        case ExpressionKind::Sequence: appendSequenceAssets(sequence, out); break;
        case ExpressionKind::Layered:
            for (const auto& layer : layers) {
                if (!layer.image.empty()) out.push_back(layer.image);
                if (!layer.idle.empty()) out.push_back(layer.idle);
                if (layer.sequence) appendSequenceAssets(*layer.sequence, out);
            }
            break;
        case ExpressionKind::Skeleton:
            if (!fallback.empty()) out.push_back(fallback);
            break;
    }
    return out;
}

const ExpressionDef* CharacterAnimationSpec::find(std::string_view name) const noexcept {
    for (const auto& def : expressions) {
        if (def.name == name) return &def;
    }
    return nullptr;
}

std::vector<std::string> CharacterAnimationSpec::assets() const {
    std::vector<std::string> out;
    std::set<std::string> seen;
    for (const auto& def : expressions) {
        for (auto& a : def.assets()) {
            if (seen.insert(a).second) out.push_back(std::move(a));
        }
    }
    return out;
}

bool parseCharacterAnimation(const nlohmann::json& animation,
                             CharacterAnimationSpec& out, std::string& outError) {
    if (!animation.is_object()) {
        outError = "'animation' must be an object";
        return false;
    }
    CharacterAnimationSpec spec;
    bool present = false;
    if (!readInt(animation, "version", spec.version, present, outError)) return false;
    if (spec.version < 1) {
        outError = "'version' must be >= 1";
        return false;
    }
    if (!animation.contains("expressions")) {
        outError = "'expressions' is required";
        return false;
    }
    const auto& exprs = animation.at("expressions");
    if (!(exprs.is_object() || exprs.is_array()) || exprs.empty() ||
        exprs.size() > kMaxCharacterExpressions) {
        outError = "'expressions' must hold 1..64 entries (object or array)";
        return false;
    }
    std::set<std::string> seen;
    const auto addExpression = [&](const std::string& name,
                                   const nlohmann::json& body) {
        ExpressionDef def;
        if (!parseExpression(name, body, def, outError)) return false;
        if (!seen.insert(def.name).second) {
            outError = "duplicate expression name '" + def.name + "'";
            return false;
        }
        spec.expressions.push_back(std::move(def));
        return true;
    };
    if (exprs.is_object()) {
        for (auto it = exprs.begin(); it != exprs.end(); ++it) {
            if (!addExpression(it.key(), it.value())) return false;
        }
    } else {
        for (const auto& entry : exprs) {
            if (!entry.is_object() || !entry.contains("name") || !entry.at("name").is_string()) {
                outError = "array-form expression needs a string 'name'";
                return false;
            }
            if (!addExpression(entry.at("name").get<std::string>(), entry)) return false;
        }
    }

    spec.current = spec.expressions.front().name;
    if (!readString(animation, "expression", spec.current, outError)) return false;
    if (!spec.find(spec.current)) {
        outError = "current expression '" + spec.current + "' is not defined";
        return false;
    }
    if (!readFloat(animation, "transition", spec.transitionSeconds, outError) ||
        !readFloat(animation, "enter_fade", spec.enterFadeSeconds, outError)) {
        return false;
    }
    if (spec.transitionSeconds < 0.0f || spec.transitionSeconds > kMaxAnimationTransitionSeconds ||
        spec.enterFadeSeconds < 0.0f || spec.enterFadeSeconds > kMaxAnimationTransitionSeconds) {
        outError = "'transition' and 'enter_fade' must be 0..30 seconds";
        return false;
    }
    if (!readString(animation, "speaker", spec.speaker, outError)) return false;
    if (animation.contains("seed")) {
        const auto& s = animation.at("seed");
        if (s.is_number_unsigned()) {
            spec.seed = s.get<uint64_t>();
        } else if (s.is_number_integer() && s.get<long long>() >= 0) {
            spec.seed = static_cast<uint64_t>(s.get<long long>());
        } else {
            outError = "'seed' must be a non-negative integer";
            return false;
        }
    }
    out = std::move(spec);
    return true;
}

nlohmann::json characterAnimationToJson(const CharacterAnimationSpec& spec) {
    nlohmann::json j;
    j["version"] = spec.version;
    j["expression"] = spec.current;
    j["transition"] = spec.transitionSeconds;
    j["enter_fade"] = spec.enterFadeSeconds;
    if (!spec.speaker.empty()) j["speaker"] = spec.speaker;
    if (spec.seed) j["seed"] = *spec.seed;
    nlohmann::json exprs = nlohmann::json::object();
    for (const auto& def : spec.expressions) exprs[def.name] = expressionToJson(def);
    j["expressions"] = std::move(exprs);
    return j;
}

std::vector<std::string> findMissingAnimationAssets(
    const CharacterAnimationSpec& spec, const AnimationAssetProbe& probe) {
    std::vector<std::string> out;
    if (!probe) return out;
    std::map<std::string, bool> cache;
    std::size_t suppressed = 0;
    const auto check = [&](const std::string& asset, const std::string& where) {
        if (asset.empty()) return;
        auto it = cache.find(asset);
        if (it == cache.end()) it = cache.emplace(asset, probe(asset)).first;
        if (it->second) return;
        if (out.size() >= kMaxMissingDiagnostics) {
            ++suppressed;
            return;
        }
        out.push_back("missing asset '" + asset + "' (" + where + ")");
    };
    const auto checkSeq = [&](const FrameSequence& seq, const std::string& where) {
        if (seq.source == FrameSource::Sheet) {
            check(seq.sheet, where + ", sprite sheet");
            return;
        }
        for (std::size_t i = 0; i < seq.files.size(); ++i) {
            check(seq.files[i], where + ", frame " + std::to_string(i));
        }
    };
    for (const auto& def : spec.expressions) {
        const std::string base = "expression '" + def.name + "'";
        switch (def.kind) {
            case ExpressionKind::Image: check(def.image, base); break;
            case ExpressionKind::Sequence: checkSeq(def.sequence, base); break;
            case ExpressionKind::Layered:
                for (const auto& layer : def.layers) {
                    const std::string where = base + ", layer '" + layer.name + "'";
                    check(layer.image, where);
                    check(layer.idle, where + ", idle");
                    if (layer.sequence) checkSeq(*layer.sequence, where);
                }
                break;
            case ExpressionKind::Skeleton: check(def.fallback, base + ", fallback"); break;
        }
    }
    if (suppressed > 0) {
        out.push_back("... and " + std::to_string(suppressed) + " more missing asset(s)");
    }
    return out;
}

std::vector<std::string> validateAnimationSpriteSheets(
    const CharacterAnimationSpec& spec, const AnimationTextureSizeProbe& probe) {
    std::vector<std::string> out;
    if (!probe) return out;
    const auto checkSeq = [&](const FrameSequence& seq, const std::string& where) {
        if (seq.source != FrameSource::Sheet) return;
        int w = 0;
        int h = 0;
        if (!probe(seq.sheet, w, h)) return;  // eksik dosya ayri tanilanir
        std::vector<SpriteSheetCell> cells;
        std::string error;
        if (!sliceSpriteSheet(w, h, seq.cols, seq.rows, seq.count, cells, error)) {
            out.push_back(where + ": " + error + " ('" + seq.sheet + "')");
        }
    };
    for (const auto& def : spec.expressions) {
        const std::string base = "expression '" + def.name + "'";
        if (def.kind == ExpressionKind::Sequence) checkSeq(def.sequence, base);
        if (def.kind != ExpressionKind::Layered) continue;
        for (const auto& layer : def.layers) {
            if (layer.sequence) checkSeq(*layer.sequence, base + ", layer '" + layer.name + "'");
        }
    }
    return out;
}

// ── Calisma zamani ──────────────────────────────────────────────────────────
CharacterAnimator::ExprRuntime CharacterAnimator::makeRuntime(const ExpressionDef& def) {
    ExprRuntime rt;
    rt.name = def.name;
    rt.layers.resize(def.layers.size());
    for (std::size_t i = 0; i < def.layers.size(); ++i) {
        const auto& layer = def.layers[i];
        rt.layers[i].visible = layer.visible;
        if (layer.role == ExpressionLayerRole::Blink) {
            rt.layers[i].nextBlinkIn = m_rng.uniform(layer.blinkMinSeconds, layer.blinkMaxSeconds);
        }
    }
    return rt;
}

bool CharacterAnimator::configure(const CharacterAnimationSpec& spec, std::string& outError) {
    const ExpressionDef* def = spec.find(spec.current);
    if (!def) {
        outError = "current expression '" + spec.current + "' is not defined";
        return false;
    }
    m_spec = spec;
    m_rng.reseed(spec.seed.value_or(AnimationRng::kDefaultSeed));
    m_cur = makeRuntime(*m_spec.find(m_spec.current));
    m_prev.reset();
    m_transitionDuration = m_transitionElapsed = 0.0;
    m_enterDuration = m_enterElapsed = 0.0;
    m_talking = false;
    m_talkOverride = -1;
    m_diagnostics.clear();
    return true;
}

bool CharacterAnimator::applySceneSpec(const CharacterAnimationSpec& spec,
                                       bool allowTransition, std::string& outError) {
    const ExpressionDef* newDef = spec.find(spec.current);
    if (!newDef) {
        outError = "current expression '" + spec.current + "' is not defined";
        return false;
    }
    const ExpressionDef* oldDef = m_spec.find(m_cur.name);
    const bool sameName = (m_cur.name == spec.current);
    const bool sameDef = oldDef && sameName &&
                         expressionToJson(*oldDef) == expressionToJson(*newDef);
    const auto oldSeed = m_spec.seed;
    const int talkOverride = m_talkOverride;
    auto diagnostics = m_diagnostics;

    if (sameDef) {
        // Saatler, goz kirpma zamanlayicilari ve katman gorunurlugu korunur.
        m_spec = spec;
        if (spec.seed != oldSeed && spec.seed) m_rng.reseed(*spec.seed);
        return true;
    }

    std::optional<ExprRuntime> prevRuntime;
    std::optional<ExpressionDef> prevDef;
    const double seconds = sanitizeSeconds(spec.transitionSeconds);
    if (allowTransition && !sameName && oldDef && seconds > 0.0) {
        prevRuntime = m_cur;
        prevDef = *oldDef;
    }
    m_spec = spec;
    if (spec.seed != oldSeed && spec.seed) m_rng.reseed(*spec.seed);
    m_cur = makeRuntime(*m_spec.find(m_spec.current));
    m_talkOverride = talkOverride;
    m_diagnostics = std::move(diagnostics);
    if (prevRuntime) {
        // Onceki tanim yeni spec'te olmayabilir: kopyasi m_prevDef'te tutulur.
        m_prevDef = std::move(prevDef);
        m_prev = std::move(prevRuntime);
        m_transitionDuration = seconds;
        m_transitionElapsed = 0.0;
    } else {
        m_prev.reset();
        m_prevDef.reset();
        m_transitionDuration = m_transitionElapsed = 0.0;
    }
    return true;
}

bool CharacterAnimator::setExpression(std::string_view name, float transitionSeconds,
                                      std::string& outError) {
    const ExpressionDef* def = m_spec.find(name);
    if (!def) {
        outError = "expression '" + std::string(name) + "' is not defined";
        return false;
    }
    if (std::isnan(transitionSeconds) || std::isinf(transitionSeconds)) {
        outError = "transition seconds must be finite";
        return false;
    }
    if (m_cur.name == name) return true;
    const double seconds = transitionSeconds < 0.0f
                               ? sanitizeSeconds(m_spec.transitionSeconds)
                               : sanitizeSeconds(transitionSeconds);
    const ExpressionDef* oldDef = m_spec.find(m_cur.name);
    if (seconds > 0.0 && oldDef) {
        m_prevDef = *oldDef;
        m_prev = m_cur;
        m_transitionDuration = seconds;
        m_transitionElapsed = 0.0;
    } else {
        m_prev.reset();
        m_prevDef.reset();
        m_transitionDuration = m_transitionElapsed = 0.0;
    }
    m_spec.current = std::string(name);
    m_cur = makeRuntime(*def);
    return true;
}

void CharacterAnimator::beginEnter(float seconds) {
    m_enterDuration = sanitizeSeconds(seconds);
    m_enterElapsed = 0.0;
}

bool CharacterAnimator::setTalkingOverride(int mode) noexcept {
    if (mode < -1 || mode > 1) return false;
    m_talkOverride = mode;
    if (mode >= 0) m_talking = (mode == 1);
    return true;
}

bool CharacterAnimator::setLayerVisible(std::string_view layer, bool visible,
                                        std::string& outError) {
    const ExpressionDef* def = m_spec.find(m_cur.name);
    if (!def || def->kind != ExpressionKind::Layered) {
        outError = "current expression '" + m_cur.name + "' has no layers";
        return false;
    }
    for (std::size_t i = 0; i < def->layers.size(); ++i) {
        if (def->layers[i].name == layer) {
            m_cur.layers[i].visible = visible;
            return true;
        }
    }
    outError = "layer '" + std::string(layer) + "' not found in expression '" +
               m_cur.name + "'";
    return false;
}

void CharacterAnimator::reseed(uint64_t seed) {
    m_rng.reseed(seed);
    m_spec.seed = seed;
    // Goz kirpma zamanlayicilari yeni tohumdan bastan cekilir (deterministik).
    if (const ExpressionDef* def = m_spec.find(m_cur.name)) {
        for (std::size_t i = 0; i < def->layers.size(); ++i) {
            const auto& layer = def->layers[i];
            if (layer.role != ExpressionLayerRole::Blink) continue;
            auto& rt = m_cur.layers[i];
            rt.blinking = false;
            rt.elapsed = 0.0;
            rt.nextBlinkIn = m_rng.uniform(layer.blinkMinSeconds, layer.blinkMaxSeconds);
        }
    }
}

void CharacterAnimator::stepRuntime(ExprRuntime& rt, const ExpressionDef& def, double dt) {
    const auto advanceSeq = [](double& elapsed, const FrameSequence& seq, double step) {
        elapsed += step;
        if (!seq.loop) elapsed = std::min(elapsed, seq.durationSeconds());
    };
    switch (def.kind) {
        case ExpressionKind::Sequence:
            advanceSeq(rt.elapsed, def.sequence, dt);
            return;
        case ExpressionKind::Layered:
            break;
        default:
            return;
    }
    for (std::size_t i = 0; i < def.layers.size() && i < rt.layers.size(); ++i) {
        const auto& layer = def.layers[i];
        auto& lr = rt.layers[i];
        switch (layer.role) {
            case ExpressionLayerRole::Static:
                if (layer.sequence) advanceSeq(lr.elapsed, *layer.sequence, dt);
                break;
            case ExpressionLayerRole::Talk:
                if (m_talking) advanceSeq(lr.elapsed, *layer.sequence, dt);
                else lr.elapsed = 0.0;
                break;
            case ExpressionLayerRole::Blink: {
                const double blinkDuration = layer.sequence->durationSeconds();
                double remaining = dt;
                // Buyuk dt'de birden fazla kirpma sarmalanir (sinirli dongu).
                for (int guard = 0; guard < 64 && remaining > 0.0; ++guard) {
                    if (!lr.blinking) {
                        if (lr.nextBlinkIn > remaining) {
                            lr.nextBlinkIn -= remaining;
                            remaining = 0.0;
                            break;
                        }
                        remaining -= lr.nextBlinkIn;
                        lr.nextBlinkIn = 0.0;
                        lr.blinking = true;
                        lr.elapsed = 0.0;
                    } else {
                        const double left = blinkDuration - lr.elapsed;
                        if (left > remaining) {
                            lr.elapsed += remaining;
                            remaining = 0.0;
                            break;
                        }
                        remaining -= std::max(left, 0.0);
                        lr.blinking = false;
                        lr.elapsed = 0.0;
                        lr.nextBlinkIn = m_rng.uniform(layer.blinkMinSeconds,
                                                       layer.blinkMaxSeconds);
                    }
                }
                break;
            }
        }
    }
}

void CharacterAnimator::step(double dt, bool autoTalking) {
    if (!std::isfinite(dt) || !(dt > 0.0)) return;
    m_talking = (m_talkOverride == -1) ? autoTalking : (m_talkOverride == 1);
    if (const ExpressionDef* def = m_spec.find(m_cur.name)) stepRuntime(m_cur, *def, dt);
    if (m_prev && m_prevDef) {
        stepRuntime(*m_prev, *m_prevDef, dt);
        m_transitionElapsed += dt;
        if (m_transitionElapsed >= m_transitionDuration) {
            m_prev.reset();
            m_prevDef.reset();
            m_transitionDuration = m_transitionElapsed = 0.0;
        }
    }
    if (m_enterDuration > 0.0) {
        m_enterElapsed = std::min(m_enterElapsed + dt, m_enterDuration);
    }
}

void CharacterAnimator::composeRuntime(const ExprRuntime& rt, const ExpressionDef& def,
                                       float opacity, std::vector<AnimationDraw>& out) const {
    switch (def.kind) {
        case ExpressionKind::Image:
            addDraw(out, plainRef(def.image), opacity, def.name);
            return;
        case ExpressionKind::Sequence:
            addDraw(out, def.sequence.frameRef(def.sequence.frameIndexAt(rt.elapsed)),
                    opacity, def.name);
            return;
        case ExpressionKind::Skeleton:
            addDraw(out, plainRef(def.fallback), opacity, def.name);
            return;
        case ExpressionKind::Layered:
            break;
    }
    for (std::size_t i = 0; i < def.layers.size() && i < rt.layers.size(); ++i) {
        const auto& layer = def.layers[i];
        const auto& lr = rt.layers[i];
        if (!lr.visible) continue;
        const float layerOpacity = layer.opacity * opacity;
        switch (layer.role) {
            case ExpressionLayerRole::Static:
                if (layer.sequence) {
                    addDraw(out, layer.sequence->frameRef(layer.sequence->frameIndexAt(lr.elapsed)),
                            layerOpacity, layer.name);
                } else {
                    addDraw(out, plainRef(layer.image), layerOpacity, layer.name);
                }
                break;
            case ExpressionLayerRole::Blink:
                if (lr.blinking) {
                    addDraw(out, layer.sequence->frameRef(layer.sequence->frameIndexAt(lr.elapsed)),
                            layerOpacity, layer.name);
                } else {
                    addDraw(out, plainRef(layer.idle), layerOpacity, layer.name);
                }
                break;
            case ExpressionLayerRole::Talk:
                if (m_talking) {
                    addDraw(out, layer.sequence->frameRef(layer.sequence->frameIndexAt(lr.elapsed)),
                            layerOpacity, layer.name);
                } else {
                    addDraw(out, plainRef(layer.idle), layerOpacity, layer.name);
                }
                break;
        }
    }
}

double CharacterAnimator::transitionProgress() const noexcept {
    if (!m_prev || !(m_transitionDuration > 0.0)) return 1.0;
    return std::clamp(m_transitionElapsed / m_transitionDuration, 0.0, 1.0);
}

double CharacterAnimator::enterProgress() const noexcept {
    if (!(m_enterDuration > 0.0)) return 1.0;
    return std::clamp(m_enterElapsed / m_enterDuration, 0.0, 1.0);
}

std::vector<AnimationDraw> CharacterAnimator::compose() const {
    std::vector<AnimationDraw> out;
    const float enter = static_cast<float>(enterProgress());
    const ExpressionDef* curDef = m_spec.find(m_cur.name);
    if (curDef) composeRuntime(m_cur, *curDef, enter, out);
    // Yumusak gecis: yeni ifade altta tam opak, eski ifade ustte (1-t) ile
    // solar. Ayni duruslu katmanlarda "arka plan sizmasi" (iki yari-saydam
    // katmanin toplami < 1) olusmaz.
    if (m_prev && m_prevDef) {
        const float t = static_cast<float>(transitionProgress());
        composeRuntime(*m_prev, *m_prevDef, enter * (1.0f - t), out);
    }
    return out;
}

bool CharacterAnimator::isAnimating() const noexcept {
    if (m_prev) return true;
    if (m_enterDuration > 0.0 && m_enterElapsed < m_enterDuration) return true;
    const ExpressionDef* def = m_spec.find(m_cur.name);
    if (!def) return false;
    switch (def->kind) {
        case ExpressionKind::Sequence:
            return def->sequence.frameCount() > 1 && !def->sequence.finishedAt(m_cur.elapsed);
        case ExpressionKind::Layered:
            for (std::size_t i = 0; i < def->layers.size() && i < m_cur.layers.size(); ++i) {
                const auto& layer = def->layers[i];
                const auto& lr = m_cur.layers[i];
                if (!lr.visible || !layer.sequence) continue;
                if (layer.role == ExpressionLayerRole::Blink) return true;
                if (layer.role == ExpressionLayerRole::Talk && m_talking) return true;
                if (layer.role == ExpressionLayerRole::Static &&
                    layer.sequence->frameCount() > 1 &&
                    !layer.sequence->finishedAt(lr.elapsed)) {
                    return true;
                }
            }
            return false;
        default:
            return false;
    }
}

nlohmann::json CharacterAnimator::stateJson() const {
    nlohmann::json j;
    j["expression"] = m_cur.name;
    const ExpressionDef* def = m_spec.find(m_cur.name);
    j["kind"] = def ? expressionKindName(def->kind) : "image";
    j["previous"] = m_prev ? nlohmann::json(m_prev->name) : nlohmann::json(nullptr);
    j["transition_progress"] = transitionProgress();
    j["enter_progress"] = enterProgress();
    j["talking"] = m_talking;
    j["talk_override"] = m_talkOverride;
    j["animating"] = isAnimating();
    nlohmann::json layers = nlohmann::json::array();
    if (def && def->kind == ExpressionKind::Layered) {
        for (std::size_t i = 0; i < def->layers.size() && i < m_cur.layers.size(); ++i) {
            const auto& layer = def->layers[i];
            const auto& lr = m_cur.layers[i];
            nlohmann::json l;
            l["name"] = layer.name;
            l["role"] = expressionLayerRoleName(layer.role);
            l["visible"] = lr.visible;
            int frame = -1;
            if (layer.sequence) {
                const bool active = layer.role == ExpressionLayerRole::Static ||
                                    (layer.role == ExpressionLayerRole::Blink && lr.blinking) ||
                                    (layer.role == ExpressionLayerRole::Talk && m_talking);
                if (active) frame = layer.sequence->frameIndexAt(lr.elapsed);
            }
            l["frame"] = frame;
            if (layer.role == ExpressionLayerRole::Blink) {
                l["blinking"] = lr.blinking;
                l["next_blink_in"] = lr.nextBlinkIn;
            }
            layers.push_back(std::move(l));
        }
    } else if (def && def->kind == ExpressionKind::Sequence) {
        j["frame"] = def->sequence.frameIndexAt(m_cur.elapsed);
    }
    j["layers"] = std::move(layers);
    nlohmann::json draws = nlohmann::json::array();
    for (const auto& d : compose()) {
        draws.push_back({{"asset", d.asset}, {"cell", d.cell}, {"opacity", d.opacity},
                         {"layer", d.layer}});
    }
    j["draws"] = std::move(draws);
    nlohmann::json errors = nlohmann::json::array();
    for (const auto& e : m_diagnostics) errors.push_back(e);
    if (def && def->kind == ExpressionKind::Skeleton) {
        errors.push_back("expression '" + def->name +
                         "': skeleton animation backend is not available" +
                         (def->fallback.empty() ? std::string(" (nothing drawn)")
                                                : " (drawing fallback)"));
    }
    j["errors"] = std::move(errors);
    return j;
}

} // namespace Rowl::Scene
