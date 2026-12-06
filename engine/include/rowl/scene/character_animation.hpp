/**
 * rowl/scene/character_animation.hpp
 *
 * Karakter ifadesi animasyonu (saf C++; SDL/render bagimliligi YOK).
 *
 * Bir ifade dort bicimde hazirlanabilir:
 *   - image    : tek sabit resim
 *   - sequence : kare dizisi (PNG listesi ya da sprite sayfasi), fps, dongu/tek
 *   - layered  : katmanli ifade — durus (sabit) + goz kirpma (rastgele aralikla
 *                kisa kare dizisi) + konusurken agiz (konusma surerken dongu);
 *                katman sirasi = dizi sirasi, katman basina gorunurluk/opaklik
 *   - skeleton : ileride (Spine vb.). Simdilik yalniz arayuz noktasi:
 *                ISkeletonExpressionBackend; arka uc yokken "fallback" resmi
 *                cizilir ve tani uretilir.
 *
 * Ifade gecisi (yumusak, sure) ve sahneye giris (belirerek, sure) de buradadir.
 *
 * Sozlesme:
 *  - Zaman yalniz step(dt>0, sonlu) ile ilerler; dt<=0/NaN saati oynatmaz.
 *    Kare indeksi floor(elapsed*fps + 1e-6) — ayni dt dizisi her makinede
 *    ayni kareyi verir (sabit zaman adimiyla deterministik).
 *  - Goz kirpma rastgeleligi platformdan bagimsiz, tohumlanabilir
 *    splitmix64'tur (std::uniform_*_distribution kullanilmaz: uygulamaya
 *    gore degisir).
 *  - Ayristirma fail-closed: hata halinde cikti degismez, outError dolar.
 *  - Kaynak omru: bu modul yalniz varlik YOLLARINI tutar. Dokular Window'un
 *    doku onbelleginde (RAII; destroyCachedTexture) yasar; Engine ilk
 *    yuklemede tum kareleri mevcut loadTexture yolundan isitir (prefetch) ve
 *    eksikleri tani olarak kaydeder.
 */

#pragma once

#include <cstddef>
#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include <nlohmann/json.hpp>

namespace Rowl::Scene {

inline constexpr int kCharacterAnimationSchemaVersion = 1;
inline constexpr int kMaxAnimationFrames = 512;
inline constexpr int kMaxSpriteSheetGrid = 64;
inline constexpr float kMaxAnimationFps = 120.0f;
inline constexpr std::size_t kMaxExpressionLayers = 16;
inline constexpr std::size_t kMaxCharacterExpressions = 64;
inline constexpr float kMaxAnimationTransitionSeconds = 30.0f;
inline constexpr float kMaxBlinkIntervalSeconds = 120.0f;

// ── Tohumlanabilir RNG (splitmix64) ─────────────────────────────────────────
class AnimationRng {
public:
    static constexpr uint64_t kDefaultSeed = 0x5EEDB1A4C0FFEEULL;

    explicit AnimationRng(uint64_t seed = kDefaultSeed) noexcept : m_state(seed) {}
    void reseed(uint64_t seed) noexcept { m_state = seed; }
    uint64_t state() const noexcept { return m_state; }
    uint64_t nextU64() noexcept;
    /// [0,1) — ust 53 bit.
    double nextUnit() noexcept;
    /// [lo,hi]; lo>=hi ise lo.
    double uniform(double lo, double hi) noexcept;

private:
    uint64_t m_state;
};

// ── Sprite sayfasi dilimleme ────────────────────────────────────────────────
struct SpriteSheetCell {
    float x = 0.0f;
    float y = 0.0f;
    float w = 0.0f;
    float h = 0.0f;
};

/// Dokuyu cols x rows izgaraya boler (satir-oncelikli: soldan saga, yukaridan
/// asagi) ve ilk `count` hucreyi verir (count<=0 => cols*rows). Doku boyutu
/// izgaraya tam bolunmuyorsa reddedilir (kayan/bulanik kare onlenir).
bool sliceSpriteSheet(int textureWidth, int textureHeight, int cols, int rows,
                      int count, std::vector<SpriteSheetCell>& out,
                      std::string& outError);

// ── Kare dizisi ─────────────────────────────────────────────────────────────
enum class FrameSource { Files = 0, Sheet = 1 };

/// Tek bir karenin cizim referansi. cell>=0 ise sayfa hucresidir.
struct FrameRef {
    std::string asset;
    int sheetCols = 0;
    int sheetRows = 0;
    int cell = -1;
};

struct FrameSequence {
    FrameSource source = FrameSource::Files;
    std::vector<std::string> files;   // source=Files
    std::string sheet;                 // source=Sheet
    int cols = 0;
    int rows = 0;
    int count = 0;                     // 0 => cols*rows
    float fps = 12.0f;
    bool loop = true;

    int frameCount() const noexcept;
    double durationSeconds() const noexcept;
    /// Deterministik kare: loop'ta sarmalar, tek-seferde son karede durur.
    int frameIndexAt(double elapsedSeconds) const noexcept;
    bool finishedAt(double elapsedSeconds) const noexcept;
    FrameRef frameRef(int index) const;
    /// Benzersiz varlik yollari (prefetch/dogrulama icin, sirali).
    std::vector<std::string> assets() const;
};

/// obj icindeki "frames" ya da "sheet"(+cols/rows/count) + "fps" + "loop"
/// alanlarini okur. defaultLoop: "loop" yoksa kullanilir.
bool parseFrameSequence(const nlohmann::json& obj, bool defaultLoop,
                        FrameSequence& out, std::string& outError);
/// obj'ye kanonik alanlari yazar (frames|sheet,cols,rows,count + fps + loop).
void writeFrameSequence(const FrameSequence& seq, nlohmann::json& obj);
/// obj kare dizisi alani tasiyor mu ("frames" ya da "sheet")?
bool hasFrameSequenceFields(const nlohmann::json& obj);

// ── Ifade tanimlari ─────────────────────────────────────────────────────────
enum class ExpressionLayerRole { Static = 0, Blink = 1, Talk = 2 };
enum class ExpressionKind { Image = 0, Sequence = 1, Layered = 2, Skeleton = 3 };

const char* expressionLayerRoleName(ExpressionLayerRole role) noexcept;
const char* expressionKindName(ExpressionKind kind) noexcept;

struct ExpressionLayer {
    std::string name;
    ExpressionLayerRole role = ExpressionLayerRole::Static;
    std::string image;                   // Static: sabit resim (sequence yoksa)
    std::string idle;                    // Blink/Talk: dinlenme resmi (opsiyonel)
    std::optional<FrameSequence> sequence;
    bool visible = true;
    float opacity = 1.0f;
    float blinkMinSeconds = 2.0f;
    float blinkMaxSeconds = 5.0f;
};

struct ExpressionDef {
    std::string name;
    ExpressionKind kind = ExpressionKind::Image;
    std::string image;                   // Image
    FrameSequence sequence;              // Sequence
    std::vector<ExpressionLayer> layers; // Layered (dizi sirasi = cizim sirasi)
    nlohmann::json skeleton;             // Skeleton: arka uca opak yuk
    std::string fallback;                // Skeleton: arka uc yokken cizilir

    /// Ilk gorunur sabit varlik (legacy tek-sprite karsiligi / konusmaci eslesmesi).
    std::string primaryAsset() const;
    std::vector<std::string> assets() const;
};

/// Karakter bileseninin "animation" objesi.
struct CharacterAnimationSpec {
    int version = kCharacterAnimationSchemaVersion;
    std::vector<ExpressionDef> expressions; // isim sirasinda
    std::string current;
    float transitionSeconds = 0.25f;  // ifade degisimi yumusak gecis suresi
    float enterFadeSeconds = 0.0f;    // sahneye giris belirme suresi
    std::string speaker;              // konusma eslesmesi (diyalog speaker)
    std::optional<uint64_t> seed;     // goz kirpma RNG tohumu

    const ExpressionDef* find(std::string_view name) const noexcept;
    std::vector<std::string> assets() const;
};

/// "animation" objesini ayristirir. Bilinmeyen anahtarlar yoksayilir (ileri
/// uyum); version > desteklenen ise bilinen alanlar okunur. "expressions"
/// obje ({ad: tanim}) ya da dizi ([{name,...}]) olabilir.
bool parseCharacterAnimation(const nlohmann::json& animation,
                             CharacterAnimationSpec& out, std::string& outError);
/// Kanonik JSON (expressions obje bicimi).
nlohmann::json characterAnimationToJson(const CharacterAnimationSpec& spec);

/// Varlik varlik-probu: true = mevcut.
using AnimationAssetProbe = std::function<bool(const std::string& asset)>;

/// Her eksik varlik icin anlamli tani: "missing asset 'x.png' (expression
/// 'happy', layer 'eyes', frame 3)". Sira deterministik.
std::vector<std::string> findMissingAnimationAssets(
    const CharacterAnimationSpec& spec, const AnimationAssetProbe& probe);

/// Doku boyutu probu: true + w/h = yuklendi.
using AnimationTextureSizeProbe =
    std::function<bool(const std::string& asset, int& width, int& height)>;

/// Sprite sayfalarini gercek doku boyutuyla dilimlemeyi dener; izgaraya
/// bolunmeyen ya da yuklenemeyen sayfa icin tani verir. Sira deterministik.
std::vector<std::string> validateAnimationSpriteSheets(
    const CharacterAnimationSpec& spec, const AnimationTextureSizeProbe& probe);

// ── Iskelet arka ucu (ileride; arayuz noktasi) ──────────────────────────────
struct AnimationDraw;
class ISkeletonExpressionBackend {
public:
    virtual ~ISkeletonExpressionBackend() = default;
    virtual bool load(const nlohmann::json& skeleton, std::string& outError) = 0;
    virtual void step(double dt, bool talking) = 0;
    virtual std::vector<AnimationDraw> compose() const = 0;
};

// ── Calisma zamani ──────────────────────────────────────────────────────────
struct AnimationDraw {
    std::string asset;
    int sheetCols = 0;
    int sheetRows = 0;
    int cell = -1;
    float opacity = 1.0f;
    std::string layer;   // katman adi (gozlemlenebilirlik)
};

class CharacterAnimator {
public:
    CharacterAnimator() = default;

    /// Calisma durumunu sifirlar; spec.seed ya da varsayilan tohum.
    bool configure(const CharacterAnimationSpec& spec, std::string& outError);
    /// Sahne guncellemesi: ayni bilesen yeni spec ile geldi. Saatler korunur;
    /// ifade degistiyse allowTransition=true iken yumusak gecis baslar.
    bool applySceneSpec(const CharacterAnimationSpec& spec, bool allowTransition,
                        std::string& outError);
    /// transitionSeconds<0 => spec varsayilani; 0 => aninda.
    bool setExpression(std::string_view name, float transitionSeconds,
                       std::string& outError);
    void beginEnter(float seconds);
    /// -1 otomatik (motor diyalogdan cikarir), 0 kapali, 1 acik.
    bool setTalkingOverride(int mode) noexcept;
    int talkingOverride() const noexcept { return m_talkOverride; }
    bool setLayerVisible(std::string_view layer, bool visible,
                         std::string& outError);
    void reseed(uint64_t seed);

    void step(double dt, bool autoTalking);
    std::vector<AnimationDraw> compose() const;

    bool isAnimating() const noexcept;
    bool isTalking() const noexcept { return m_talking; }
    const std::string& currentExpression() const noexcept { return m_cur.name; }
    double transitionProgress() const noexcept;
    double enterProgress() const noexcept;
    const CharacterAnimationSpec& spec() const noexcept { return m_spec; }

    void setDiagnostics(std::vector<std::string> diagnostics) {
        m_diagnostics = std::move(diagnostics);
    }
    const std::vector<std::string>& diagnostics() const noexcept { return m_diagnostics; }

    nlohmann::json stateJson() const;

private:
    struct LayerRuntime {
        double elapsed = 0.0;
        double nextBlinkIn = 0.0;
        bool blinking = false;
        bool visible = true;
    };
    struct ExprRuntime {
        std::string name;
        double elapsed = 0.0;               // Sequence ifadesi saati
        std::vector<LayerRuntime> layers;
    };

    ExprRuntime makeRuntime(const ExpressionDef& def);
    void stepRuntime(ExprRuntime& rt, const ExpressionDef& def, double dt);
    void composeRuntime(const ExprRuntime& rt, const ExpressionDef& def,
                        float opacity, std::vector<AnimationDraw>& out) const;

    CharacterAnimationSpec m_spec;
    ExprRuntime m_cur;
    std::optional<ExprRuntime> m_prev;
    std::optional<ExpressionDef> m_prevDef;  // gecis bitene dek eski tanim
    double m_transitionDuration = 0.0;
    double m_transitionElapsed = 0.0;
    double m_enterDuration = 0.0;
    double m_enterElapsed = 0.0;
    bool m_talking = false;
    int m_talkOverride = -1;
    AnimationRng m_rng;
    std::vector<std::string> m_diagnostics;
};

} // namespace Rowl::Scene
