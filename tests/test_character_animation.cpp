/**
 * test_character_animation.cpp — karakter ifade animasyonu.
 *
 * Kapsam:
 *  - kare zamanlamasi (sabit zaman adimiyla deterministik; 8/12/24 fps,
 *    dongu/tek sefer)
 *  - sprite sayfasi dilimleme (izgara, kare sayisi, bolunmeyen doku)
 *  - goz kirpma: tohumlanabilir RNG (ayni tohum = ayni kirpma zamanlari,
 *    aralik [min,max] icinde)
 *  - konusurken agiz, katman sirasi/gorunurlugu, ifade gecisi, giris belirmesi
 *  - JSON sema: geriye uyum, kanonik gidis-donus, anlamli ayristirma hatalari
 *  - eksik dosyada anlamli hata (saf prob + motor uzerinden)
 *  - C API: yetenek biti, handle-free yardimcilar, olu-handle, caller-buffer
 *  - uctan uca: testin urettigi PNG'lerle gecici projede motor gercekten
 *    ciziyor (piksel ornegi: sprite sayfasi hucresi + katmanli agiz)
 */
#include "rowl_test_harness.hpp"
#include "rowl/scene/character_animation.hpp"

#include <array>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <nlohmann/json.hpp>
#include <string>
#include <vector>

namespace {

using Rowl::Scene::AnimationRng;
using Rowl::Scene::CharacterAnimationSpec;
using Rowl::Scene::CharacterAnimator;
using Rowl::Scene::FrameSequence;
using nlohmann::json;

[[noreturn]] void failAnim(const std::string& message) {
    std::cerr << "character_animation FAILED: " << message << std::endl;
    exit(1);
}

void checkAnim(bool condition, const std::string& message) {
    if (!condition) failAnim(message);
}

CharacterAnimationSpec parseSpec(const json& j) {
    CharacterAnimationSpec spec;
    std::string error;
    if (!Rowl::Scene::parseCharacterAnimation(j, spec, error)) {
        failAnim("spec must parse: " + error + " :: " + j.dump());
    }
    return spec;
}

std::string parseError(const json& j) {
    CharacterAnimationSpec spec;
    std::string error;
    if (Rowl::Scene::parseCharacterAnimation(j, spec, error)) {
        failAnim("spec must be rejected: " + j.dump());
    }
    return error;
}

CharacterAnimator makeAnimator(const json& j) {
    CharacterAnimator animator;
    std::string error;
    if (!animator.configure(parseSpec(j), error)) failAnim("configure failed: " + error);
    return animator;
}

json layeredSpecJson(uint64_t seed) {
    return json{
        {"seed", seed},
        {"expression", "neutral"},
        {"transition", 0.5},
        {"expressions",
         {{"neutral",
           {{"kind", "layered"},
            {"layers",
             json::array({
                 {{"name", "pose"}, {"role", "static"}, {"image", "pose.png"}},
                 {{"name", "eyes"}, {"role", "blink"},
                  {"frames", {"eyes_half.png", "eyes_closed.png", "eyes_half.png"}},
                  {"fps", 24}, {"interval", {2.0, 5.0}}},
                 {{"name", "mouth"}, {"role", "talk"},
                  {"sheet", "mouth.png"}, {"cols", 3}, {"rows", 1}, {"fps", 12},
                  {"idle", "mouth_closed.png"}},
                 {{"name", "blush"}, {"image", "blush.png"}, {"visible", false}},
             })}}},
          {"happy", {{"image", "happy.png"}}}}}};
}

// ── Kare zamanlamasi ────────────────────────────────────────────────────────
void testFrameTiming() {
    for (const int fps : {8, 12, 24}) {
        for (const bool loop : {true, false}) {
            const json j = {{"expressions",
                             {{"walk", {{"frames", {"f0.png", "f1.png", "f2.png", "f3.png"}},
                                        {"fps", fps}, {"loop", loop}}}}}};
            CharacterAnimator a = makeAnimator(j);
            CharacterAnimator b = makeAnimator(j);
            const int steps = 240;  // 4 sn @ 60 Hz
            for (int n = 0; n <= steps; ++n) {
                // Tamsayi beklenti: n adim * (1/60) * fps kare.
                const int raw = (n * fps) / 60;
                const int expected = loop ? raw % 4 : std::min(raw, 3);
                const int got = a.stateJson()["frame"].get<int>();
                checkAnim(got == expected,
                          "fps " + std::to_string(fps) + (loop ? " loop" : " once") +
                              " step " + std::to_string(n) + ": frame " +
                              std::to_string(got) + " != " + std::to_string(expected));
                checkAnim(b.stateJson()["frame"].get<int>() == got,
                          "two animators with the same fixed dt must agree");
                const auto draws = a.compose();
                checkAnim(draws.size() == 1 &&
                              draws[0].asset == "f" + std::to_string(expected) + ".png",
                          "sequence draw must follow the frame index");
                a.step(1.0 / 60.0, false);
                b.step(1.0 / 60.0, false);
            }
            checkAnim(loop == a.isAnimating(),
                      "loop keeps animating; once parks (fps " + std::to_string(fps) + ")");
        }
    }
    // dt<=0 / NaN saati oynatmaz.
    CharacterAnimator c = makeAnimator(
        {{"expressions", {{"walk", {{"frames", {"a.png", "b.png"}}, {"fps", 8}}}}}});
    c.step(0.0, false);
    c.step(-1.0, false);
    c.step(std::nan(""), false);
    checkAnim(c.stateJson()["frame"].get<int>() == 0, "non-positive dt must not advance");
    TEST_PASS("frame timing deterministic at 8/12/24 fps, loop + once, fixed dt");
}

// ── Sprite sayfasi dilimleme ────────────────────────────────────────────────
void testSpriteSheetSlicing() {
    std::vector<Rowl::Scene::SpriteSheetCell> cells;
    std::string error;
    checkAnim(Rowl::Scene::sliceSpriteSheet(64, 32, 4, 2, 7, cells, error),
              "64x32 4x2 count 7 must slice: " + error);
    checkAnim(cells.size() == 7, "count limits the cells");
    checkAnim(cells[0].x == 0 && cells[0].y == 0 && cells[0].w == 16 && cells[0].h == 16,
              "cell 0 origin");
    checkAnim(cells[3].x == 48 && cells[3].y == 0, "cell 3 is the end of row 0");
    checkAnim(cells[5].x == 16 && cells[5].y == 16, "row-major: cell 5 = (16,16)");
    checkAnim(Rowl::Scene::sliceSpriteSheet(64, 32, 4, 2, 0, cells, error) && cells.size() == 8,
              "count 0 = whole grid");

    checkAnim(!Rowl::Scene::sliceSpriteSheet(65, 32, 4, 2, 0, cells, error) &&
                  error.find("not divisible") != std::string::npos,
              "non-divisible texture must be rejected with a clear message");
    checkAnim(!Rowl::Scene::sliceSpriteSheet(64, 32, 4, 2, 9, cells, error) &&
                  error.find("exceeds") != std::string::npos,
              "count beyond the grid must be rejected");
    checkAnim(!Rowl::Scene::sliceSpriteSheet(64, 32, 0, 2, 0, cells, error),
              "zero columns rejected");
    checkAnim(!Rowl::Scene::sliceSpriteSheet(64, 32, 65, 1, 0, cells, error),
              "grid above 64 rejected");
    checkAnim(!Rowl::Scene::sliceSpriteSheet(0, 32, 1, 1, 0, cells, error),
              "zero-size texture rejected");

    FrameSequence seq;
    std::string seqError;
    checkAnim(Rowl::Scene::parseFrameSequence(
                  {{"sheet", "s.png"}, {"cols", 4}, {"rows", 2}, {"count", 6}, {"fps", 12}},
                  true, seq, seqError),
              "sheet sequence must parse: " + seqError);
    checkAnim(seq.frameCount() == 6, "sheet count honoured");
    const auto ref = seq.frameRef(5);
    checkAnim(ref.asset == "s.png" && ref.cell == 5 && ref.sheetCols == 4 && ref.sheetRows == 2,
              "sheet frame ref carries the cell + grid");
    checkAnim(seq.frameIndexAt(0.5) == 0, "12fps x 0.5 s = frame 6 wraps to 0 of 6");

    // Gercek boyut probuyla dogrulama (motorun kullandigi yol).
    const CharacterAnimationSpec spec = parseSpec(
        {{"expressions", {{"a", {{"sheet", "bad.png"}, {"cols", 3}, {"rows", 1}}},
                          {"b", {{"sheet", "good.png"}, {"cols", 4}, {"rows", 1}}}}}});
    const auto diags = Rowl::Scene::validateAnimationSpriteSheets(
        spec, [](const std::string& asset, int& w, int& h) {
            w = 64;
            h = 16;
            return asset != "missing.png";
        });
    checkAnim(diags.size() == 1 && diags[0].find("bad.png") != std::string::npos &&
                  diags[0].find("expression 'a'") != std::string::npos,
              "only the non-divisible sheet is diagnosed");
    TEST_PASS("sprite sheet slicing: grid, count, row-major cells, divisibility");
}

// ── Goz kirpma rastgeleligi ─────────────────────────────────────────────────
std::vector<int> blinkStartSteps(uint64_t seed, int steps) {
    CharacterAnimator a = makeAnimator(layeredSpecJson(seed));
    std::vector<int> starts;
    bool was = false;
    for (int n = 0; n < steps; ++n) {
        a.step(1.0 / 60.0, false);
        const bool blinking = a.stateJson()["layers"][1]["blinking"].get<bool>();
        if (blinking && !was) starts.push_back(n + 1);
        was = blinking;
    }
    return starts;
}

void testBlinkRng() {
    AnimationRng r1(7);
    AnimationRng r2(7);
    for (int i = 0; i < 100; ++i) {
        const double u = r1.uniform(2.0, 5.0);
        checkAnim(u == r2.uniform(2.0, 5.0), "same seed must give the same stream");
        checkAnim(u >= 2.0 && u <= 5.0, "uniform stays in range");
    }
    // splitmix64 sabit vektor (platformdan bagimsizligin kilidi).
    AnimationRng fixed(0);
    checkAnim(fixed.nextU64() == 0xE220A8397B1DCDAFULL,
              "splitmix64(0) first output must match the reference value");

    const int steps = 60 * 60;  // 60 sn
    const auto a = blinkStartSteps(42, steps);
    const auto b = blinkStartSteps(42, steps);
    const auto c = blinkStartSteps(43, steps);
    checkAnim(a == b, "same seed + same fixed dt must give identical blink times");
    checkAnim(a != c, "a different seed must change the blink schedule");
    checkAnim(a.size() >= 10 && a.size() <= 30,
              "60 s with a 2-5 s interval blinks 10..30 times, got " + std::to_string(a.size()));
    // Kirpma suresi 3 kare @ 24 fps = 0.125 s; araliklar [2,5] + kirpma.
    const double blinkSeconds = 3.0 / 24.0;
    checkAnim(a.front() >= 2 * 60 - 1 && a.front() <= 5 * 60 + 1,
              "first blink must come 2-5 s in");
    for (std::size_t i = 1; i < a.size(); ++i) {
        const double gap = (a[i] - a[i - 1]) / 60.0 - blinkSeconds;
        checkAnim(gap >= 2.0 - 2.0 / 60.0 && gap <= 5.0 + 2.0 / 60.0,
                  "blink gap out of [2,5] s: " + std::to_string(gap));
    }

    // Kirpma sirasinda kare dizisi oynar, sonra idle (bos) -> goz katmani cizilmez.
    CharacterAnimator d = makeAnimator(layeredSpecJson(42));
    for (int n = 0; n < a.front(); ++n) d.step(1.0 / 60.0, false);
    bool sawEyes = false;
    for (const auto& draw : d.compose()) sawEyes |= draw.layer == "eyes";
    checkAnim(sawEyes, "eyes layer must draw while blinking");

    // Yeniden tohumlama deterministik ve kirpmayi bastan planlar.
    d.reseed(42);
    CharacterAnimator e = makeAnimator(layeredSpecJson(1));
    e.reseed(42);
    for (int n = 0; n < 600; ++n) {
        d.step(1.0 / 60.0, false);
        e.step(1.0 / 60.0, false);
        checkAnim(d.stateJson()["layers"][1] == e.stateJson()["layers"][1],
                  "reseeded animators must stay in lockstep");
    }
    TEST_PASS("blink: seedable splitmix64, same seed = same schedule, gaps in [2,5] s");
}

// ── Agiz, katman sirasi/gorunurluk ──────────────────────────────────────────
std::vector<std::string> drawAssets(const CharacterAnimator& a) {
    std::vector<std::string> out;
    for (const auto& d : a.compose()) out.push_back(d.asset + "#" + std::to_string(d.cell));
    return out;
}

void testTalkAndLayers() {
    CharacterAnimator a = makeAnimator(layeredSpecJson(5));
    auto assets = drawAssets(a);
    checkAnim(assets == std::vector<std::string>{"pose.png#-1", "mouth_closed.png#-1"},
              "idle: pose + closed mouth; hidden blush and idle eyes absent");

    // Konusurken agiz sayfasi 12 fps dongude.
    std::vector<int> cells;
    for (int n = 0; n < 30; ++n) {
        a.step(1.0 / 60.0, true);
        for (const auto& d : a.compose()) {
            if (d.layer == "mouth") cells.push_back(d.cell);
        }
    }
    checkAnim(cells.size() == 30, "mouth draws every frame while talking");
    checkAnim(cells[3] == 0 && cells[4] == 1 && cells[9] == 2 && cells[14] == 0,
              "mouth cycles 0,1,2 at 12 fps (5 steps per frame @ 60 Hz)");
    checkAnim(a.isTalking() && a.isAnimating(), "talking keeps the animator live");
    a.step(1.0 / 60.0, false);
    assets = drawAssets(a);
    checkAnim(assets.back() == "mouth_closed.png#-1", "line over: mouth back to idle");

    // Talking override: 1 = konus, 0 = sus, -1 otomatik.
    checkAnim(a.setTalkingOverride(1), "override on");
    a.step(1.0 / 60.0, false);
    checkAnim(a.isTalking(), "override 1 talks even without a line");
    checkAnim(a.setTalkingOverride(0), "override off");
    a.step(1.0 / 60.0, true);
    checkAnim(!a.isTalking(), "override 0 silences an auto line");
    checkAnim(!a.setTalkingOverride(2), "override outside -1..1 rejected");
    checkAnim(a.setTalkingOverride(-1), "override auto");

    // Katman sirasi = dizi sirasi; gorunurluk calisma zamaninda degisir.
    std::string error;
    checkAnim(a.setLayerVisible("blush", true, error), "blush on: " + error);
    assets = drawAssets(a);
    checkAnim(assets == std::vector<std::string>{"pose.png#-1", "mouth_closed.png#-1", "blush.png#-1"},
              "draw order follows the layer array");
    checkAnim(a.setLayerVisible("pose", false, error), "pose off");
    checkAnim(drawAssets(a).front() == "mouth_closed.png#-1", "hidden pose is skipped");
    checkAnim(!a.setLayerVisible("nope", false, error) &&
                  error.find("nope") != std::string::npos,
              "unknown layer named in the error");
    TEST_PASS("talk mouth loops only while talking; layer order + visibility");
}

// ── Gecis + giris ───────────────────────────────────────────────────────────
void testTransitionAndEnter() {
    CharacterAnimator a = makeAnimator(layeredSpecJson(9));
    std::string error;
    checkAnim(a.setExpression("happy", -1.0f, error), "spec default transition: " + error);
    auto draws = a.compose();
    checkAnim(draws.front().asset == "happy.png" && draws.front().opacity == 1.0f,
              "new expression underneath at full opacity");
    checkAnim(draws.size() == 3 && draws[1].asset == "pose.png" && draws[1].opacity == 1.0f,
              "old expression on top, not faded yet");
    for (int n = 0; n < 15; ++n) a.step(1.0 / 60.0, false);  // 0.25 s / 0.5 s
    draws = a.compose();
    checkAnim(std::abs(draws[1].opacity - 0.5f) < 0.02f,
              "half way: old expression at ~0.5 opacity");
    checkAnim(a.stateJson()["previous"] == "neutral", "state reports the previous expression");
    for (int n = 0; n < 16; ++n) a.step(1.0 / 60.0, false);
    draws = a.compose();
    checkAnim(draws.size() == 1 && draws[0].asset == "happy.png", "transition finished");
    checkAnim(!a.isAnimating(), "static image expression settles");

    checkAnim(a.setExpression("neutral", 0.0f, error) && a.compose().front().asset == "pose.png" &&
                  a.stateJson()["previous"].is_null(),
              "transition 0 switches instantly");
    checkAnim(!a.setExpression("angry", 0.0f, error) && error.find("angry") != std::string::npos,
              "unknown expression named in the error");
    checkAnim(!a.setExpression("happy", std::nanf(""), error), "NaN transition rejected");

    a.beginEnter(1.0f);
    checkAnim(a.compose().empty(), "enter starts fully transparent");
    for (int n = 0; n < 30; ++n) a.step(1.0 / 60.0, false);
    checkAnim(std::abs(a.compose().front().opacity - 0.5f) < 0.02f, "enter half way ~0.5");
    for (int n = 0; n < 31; ++n) a.step(1.0 / 60.0, false);
    checkAnim(a.compose().front().opacity == 1.0f, "enter done at full opacity");

    // Sahne guncellemesi: ayni bilesen, ayni tanim -> saat korunur.
    CharacterAnimator s = makeAnimator(
        {{"expressions", {{"walk", {{"frames", {"a.png", "b.png", "c.png"}}, {"fps", 12}}}}}});
    for (int n = 0; n < 10; ++n) s.step(1.0 / 60.0, false);
    const int frameBefore = s.stateJson()["frame"].get<int>();
    checkAnim(s.applySceneSpec(parseSpec({{"expressions",
                                           {{"walk", {{"frames", {"a.png", "b.png", "c.png"}},
                                                      {"fps", 12}}}}}}),
                               true, error),
              "re-apply same spec");
    checkAnim(s.stateJson()["frame"].get<int>() == frameBefore && frameBefore == 2,
              "unchanged expression keeps its clock across scene updates");
    TEST_PASS("expression crossfade (new under, old fades), instant switch, enter fade-in");
}

// ── JSON sema ───────────────────────────────────────────────────────────────
void testSchema() {
    // Minimal + varsayilanlar.
    auto spec = parseSpec({{"expressions", {{"neutral", {{"image", "n.png"}}}}}});
    checkAnim(spec.current == "neutral" && spec.transitionSeconds == 0.25f &&
                  spec.enterFadeSeconds == 0.0f && !spec.seed && spec.version == 1,
              "defaults: first expression, 0.25 s transition, no enter fade");
    // Ileri uyum: bilinmeyen anahtar + yeni surum.
    spec = parseSpec({{"version", 2}, {"future_key", 1},
                      {"expressions", {{"n", {{"image", "n.png"}, {"mystery", true}}}}}});
    checkAnim(spec.version == 2, "newer version parses known fields");
    // Dizi bicimi.
    spec = parseSpec({{"expressions", json::array({{{"name", "b"}, {"image", "b.png"}},
                                                   {{"name", "a"}, {"image", "a.png"}}})}});
    checkAnim(spec.current == "b", "array form keeps author order (first = default)");

    // Kanonik gidis-donus.
    const auto original = parseSpec(layeredSpecJson(3));
    const json canon = Rowl::Scene::characterAnimationToJson(original);
    const auto reparsed = parseSpec(canon);
    checkAnim(Rowl::Scene::characterAnimationToJson(reparsed) == canon,
              "canonical JSON round-trips: " + canon.dump());
    checkAnim(canon["expressions"]["neutral"]["layers"][1]["interval"] == json({2.0, 5.0}),
              "blink interval is persisted");

    // Anlamli hatalar.
    checkAnim(parseError({{"expressions", json::object()}}).find("expressions") != std::string::npos,
              "empty expressions");
    checkAnim(parseError({{"expressions", {{"x", {{"kind", "spine"}, {"image", "a"}}}}}})
                      .find("unknown kind 'spine'") != std::string::npos,
              "unknown kind");
    checkAnim(parseError({{"expressions", {{"x", {{"frames", json::array({"a"})}, {"sheet", "b"},
                                                  {"cols", 1}, {"rows", 1}}}}}})
                      .find("not both") != std::string::npos,
              "frames + sheet together");
    checkAnim(parseError({{"expressions", {{"x", {{"frames", json::array({"a"})}, {"fps", 0}}}}}})
                      .find("fps") != std::string::npos,
              "fps 0");
    checkAnim(parseError({{"expressions", {{"x", {{"frames", json::array({"a"})}, {"fps", 121}}}}}})
                      .find("fps") != std::string::npos,
              "fps above 120");
    checkAnim(parseError({{"expression", "zzz"}, {"expressions", {{"x", {{"image", "a"}}}}}})
                      .find("'zzz' is not defined") != std::string::npos,
              "unknown current expression");
    checkAnim(parseError({{"expressions", {{"x", {{"layers", json::array({{{"role", "blink"},
                                                                          {"image", "e.png"}}})}}}}}})
                      .find("needs 'frames' or 'sheet'") != std::string::npos,
              "blink without frames");
    checkAnim(parseError({{"expressions", {{"x", {{"layers", json::array({{{"name", "e"},
                                                                          {"role", "blink"},
                                                                          {"frames", json::array({"a"})},
                                                                          {"interval", {5, 2}}}})}}}}}})
                      .find("blink interval") != std::string::npos,
              "inverted blink interval");
    checkAnim(parseError({{"expressions", {{"x", {{"layers", json::array({{{"name", "p"}, {"image", "a"}},
                                                                          {{"name", "p"}, {"image", "b"}}})}}}}}})
                      .find("duplicate layer") != std::string::npos,
              "duplicate layer name");
    checkAnim(parseError({{"expressions", {{"x", {{"sheet", "s"}, {"cols", 2}, {"rows", 2},
                                                  {"count", 5}}}}}})
                      .find("count") != std::string::npos,
              "sheet count beyond grid");
    checkAnim(parseError(json::array()).find("object") != std::string::npos, "non-object");
    TEST_PASS("schema: defaults, forward-compat, array form, canonical round-trip, clear errors");
}

// ── Eksik dosya + iskelet ───────────────────────────────────────────────────
void testMissingAssetsAndSkeleton() {
    const auto spec = parseSpec(
        {{"expressions",
          {{"happy",
            {{"layers", json::array({{{"name", "pose"}, {"image", "pose.png"}},
                                     {{"name", "eyes"}, {"role", "blink"},
                                      {"frames", {"e0.png", "eyes_missing.png"}}}})}}},
           {"run", {{"sheet", "run_missing.png"}, {"cols", 2}, {"rows", 1}}}}}});
    const auto missing = Rowl::Scene::findMissingAnimationAssets(
        spec, [](const std::string& asset) { return asset.find("missing") == std::string::npos; });
    checkAnim(missing.size() == 2, "two missing assets");
    checkAnim(missing[0] ==
                  "missing asset 'eyes_missing.png' (expression 'happy', layer 'eyes', frame 1)",
              "frame-level diagnostic names expression, layer and frame: " + missing[0]);
    checkAnim(missing[1] == "missing asset 'run_missing.png' (expression 'run', sprite sheet)",
              "sheet diagnostic: " + missing[1]);
    checkAnim(Rowl::Scene::findMissingAnimationAssets(spec, {}).empty(),
              "no probe = no false alarms");

    CharacterAnimator sk = makeAnimator(
        {{"expressions", {{"rig", {{"kind", "skeleton"}, {"skeleton", {{"file", "hero.skel"}}},
                                   {"fallback", "hero_static.png"}}}}}});
    checkAnim(drawAssets(sk) == std::vector<std::string>{"hero_static.png#-1"},
              "skeleton without backend draws its fallback");
    const auto errors = sk.stateJson()["errors"];
    checkAnim(errors.size() == 1 &&
                  errors[0].get<std::string>().find("skeleton animation backend is not available") !=
                      std::string::npos,
              "skeleton reports the missing backend");
    TEST_PASS("missing assets diagnosed per expression/layer/frame; skeleton falls back");
}

// ── Minimal PNG yazici (uctan uca test icin; sikistirmasiz deflate) ────────
uint32_t crc32Of(const uint8_t* data, std::size_t size, uint32_t crc = 0xFFFFFFFFu) {
    for (std::size_t i = 0; i < size; ++i) {
        crc ^= data[i];
        for (int k = 0; k < 8; ++k) crc = (crc >> 1) ^ (0xEDB88320u & (0u - (crc & 1u)));
    }
    return crc;
}

void putBe32(std::vector<uint8_t>& out, uint32_t v) {
    out.push_back(static_cast<uint8_t>(v >> 24));
    out.push_back(static_cast<uint8_t>(v >> 16));
    out.push_back(static_cast<uint8_t>(v >> 8));
    out.push_back(static_cast<uint8_t>(v));
}

void putChunk(std::vector<uint8_t>& out, const char* type, const std::vector<uint8_t>& data) {
    putBe32(out, static_cast<uint32_t>(data.size()));
    std::vector<uint8_t> typed(type, type + 4);
    typed.insert(typed.end(), data.begin(), data.end());
    out.insert(out.end(), typed.begin(), typed.end());
    putBe32(out, crc32Of(typed.data(), typed.size()) ^ 0xFFFFFFFFu);
}

// pixel(x,y) -> 0xRRGGBBAA
template <typename Fn>
void writePng(const std::filesystem::path& path, int w, int h, Fn pixel) {
    std::vector<uint8_t> raw;
    for (int y = 0; y < h; ++y) {
        raw.push_back(0);
        for (int x = 0; x < w; ++x) {
            const uint32_t c = pixel(x, y);
            raw.push_back(static_cast<uint8_t>(c >> 24));
            raw.push_back(static_cast<uint8_t>(c >> 16));
            raw.push_back(static_cast<uint8_t>(c >> 8));
            raw.push_back(static_cast<uint8_t>(c));
        }
    }
    std::vector<uint8_t> z = {0x78, 0x01};
    std::size_t offset = 0;
    do {
        const std::size_t len = std::min<std::size_t>(65535, raw.size() - offset);
        const bool last = offset + len == raw.size();
        z.push_back(last ? 1 : 0);
        z.push_back(static_cast<uint8_t>(len));
        z.push_back(static_cast<uint8_t>(len >> 8));
        z.push_back(static_cast<uint8_t>(~len));
        z.push_back(static_cast<uint8_t>(~len >> 8));
        z.insert(z.end(), raw.begin() + static_cast<std::ptrdiff_t>(offset),
                 raw.begin() + static_cast<std::ptrdiff_t>(offset + len));
        offset += len;
    } while (offset < raw.size());
    uint32_t a = 1, b = 0;
    for (const uint8_t byte : raw) {
        a = (a + byte) % 65521u;
        b = (b + a) % 65521u;
    }
    putBe32(z, (b << 16) | a);

    std::vector<uint8_t> png = {0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'};
    std::vector<uint8_t> ihdr;
    putBe32(ihdr, static_cast<uint32_t>(w));
    putBe32(ihdr, static_cast<uint32_t>(h));
    ihdr.insert(ihdr.end(), {8, 6, 0, 0, 0});
    putChunk(png, "IHDR", ihdr);
    putChunk(png, "IDAT", z);
    putChunk(png, "IEND", {});
    std::ofstream file(path, std::ios::binary);
    file.write(reinterpret_cast<const char*>(png.data()), static_cast<std::streamsize>(png.size()));
}

void writeSolid(const std::filesystem::path& path, uint32_t rgba) {
    writePng(path, 8, 8, [rgba](int, int) { return rgba; });
}

// ── C API yardimcilari ──────────────────────────────────────────────────────
std::string animState(RowlEngineHandle h) {
    uint32_t required = 0;
    checkAnim(RowlEngine_GetCharacterAnimationStateJson(h, nullptr, 0, &required) == ROWL_RESULT_OK &&
                  required > 1,
              "state size query");
    std::vector<char> small(required - 1, 'x');
    uint32_t again = 0;
    checkAnim(RowlEngine_GetCharacterAnimationStateJson(h, small.data(),
                                                        static_cast<uint32_t>(small.size()),
                                                        &again) == ROWL_RESULT_BUFFER_TOO_SMALL &&
                  small[0] == '\0' && again == required,
              "state undersized buffer contract");
    std::vector<char> buf(required);
    checkAnim(RowlEngine_GetCharacterAnimationStateJson(h, buf.data(), required, &required) ==
                  ROWL_RESULT_OK,
              "state exact copy");
    return std::string(buf.data());
}

json stateOf(RowlEngineHandle h, const std::string& id) {
    const json root = json::parse(animState(h));
    for (const auto& c : root["characters"]) {
        if (c["id"] == id) return c;
    }
    failAnim("no animation state for '" + id + "': " + root.dump());
}

std::array<uint8_t, 4> pixelAt(RowlEngineHandle h, uint32_t x, uint32_t y) {
    uint32_t w = 0, hgt = 0, pitch = 0;
    const uint8_t* px = RowlEngine_GetPixelBufferEx(h, &w, &hgt, &pitch);
    checkAnim(px != nullptr && x < w && y < hgt, "pixel buffer available");
    const uint8_t* p = px + static_cast<std::size_t>(y) * pitch + static_cast<std::size_t>(x) * 4;
    return {p[0], p[1], p[2], p[3]};
}

bool near(const std::array<uint8_t, 4>& px, uint8_t r, uint8_t g, uint8_t b) {
    return std::abs(px[0] - r) <= 8 && std::abs(px[1] - g) <= 8 && std::abs(px[2] - b) <= 8;
}

std::string rgb(const std::array<uint8_t, 4>& px) {
    return std::to_string(px[0]) + "," + std::to_string(px[1]) + "," + std::to_string(px[2]);
}

void testCApiSurface() {
    uint64_t caps = 0;
    checkAnim(RowlEngine_GetCapabilities(&caps) == ROWL_RESULT_OK &&
                  (caps & ROWL_ENGINE_CAPABILITY_CHARACTER_ANIMATION) != 0,
              "capability bit advertised");

    // Validate (handle-free).
    uint32_t required = 0;
    const std::string good = layeredSpecJson(1).dump();
    checkAnim(RowlEngine_ValidateCharacterAnimationJson(good.c_str(), nullptr, 0, &required) ==
                  ROWL_RESULT_OK,
              "validate size query");
    std::vector<char> buf(required);
    checkAnim(RowlEngine_ValidateCharacterAnimationJson(good.c_str(), buf.data(), required,
                                                        &required) == ROWL_RESULT_OK,
              "validate copy");
    json report = json::parse(buf.data());
    checkAnim(report["ok"] == true && report["normalized"]["expression"] == "neutral" &&
                  report["assets"].size() == 7,
              "validate reports normalized spec + assets: " + report.dump());
    const char* bad = R"({"expressions":{"x":{"frames":["a"],"fps":0}}})";
    RowlEngine_ValidateCharacterAnimationJson(bad, nullptr, 0, &required);
    buf.assign(required, 0);
    RowlEngine_ValidateCharacterAnimationJson(bad, buf.data(), required, &required);
    report = json::parse(buf.data());
    checkAnim(report["ok"] == false && report["error"].get<std::string>().find("fps") !=
                                           std::string::npos,
              "validate explains a bad spec");
    RowlEngine_ValidateCharacterAnimationJson("{not json", nullptr, 0, &required);
    buf.assign(required, 0);
    RowlEngine_ValidateCharacterAnimationJson("{not json", buf.data(), required, &required);
    checkAnim(json::parse(buf.data())["ok"] == false, "unparseable JSON reported, not thrown");
    checkAnim(RowlEngine_ValidateCharacterAnimationJson(nullptr, nullptr, 0, &required) ==
                  ROWL_RESULT_INVALID_ARGUMENT,
              "null input rejected");
    {
        std::string huge(256 * 1024 + 8, 'a');
        checkAnim(RowlEngine_ValidateCharacterAnimationJson(huge.c_str(), nullptr, 0, &required) ==
                      ROWL_RESULT_INVALID_ARGUMENT,
                  "oversized input rejected");
    }

    // Slice (handle-free).
    checkAnim(RowlEngine_SliceSpriteSheetJson(64, 32, 4, 2, 6, nullptr, 0, &required) ==
                  ROWL_RESULT_OK,
              "slice size query");
    buf.assign(required, 0);
    RowlEngine_SliceSpriteSheetJson(64, 32, 4, 2, 6, buf.data(), required, &required);
    const json cells = json::parse(buf.data());
    checkAnim(cells.size() == 6 && cells[5]["x"] == 16.0 && cells[5]["y"] == 16.0,
              "slice JSON row-major: " + cells.dump());
    checkAnim(RowlEngine_SliceSpriteSheetJson(65, 32, 4, 2, 0, nullptr, 0, &required) ==
                  ROWL_RESULT_INVALID_ARGUMENT,
              "slice rejects non-divisible texture");

    // Olu handle.
    RowlEngineHandle dead = RowlEngine_Create();
    RowlEngine_Destroy(dead);
    checkAnim(RowlEngine_GetCharacterAnimationStateJson(dead, nullptr, 0, &required) ==
                      ROWL_RESULT_INVALID_HANDLE &&
                  RowlEngine_SetCharacterAnimationExpression(dead, "a", "b", 0.0f) ==
                      ROWL_RESULT_INVALID_HANDLE &&
                  RowlEngine_SetCharacterAnimationTalking(dead, "a", 1) ==
                      ROWL_RESULT_INVALID_HANDLE &&
                  RowlEngine_SetCharacterAnimationSeed(dead, "a", 1) ==
                      ROWL_RESULT_INVALID_HANDLE &&
                  RowlEngine_SetCharacterAnimationLayerVisible(dead, "a", "b", 1) ==
                      ROWL_RESULT_INVALID_HANDLE &&
                  RowlEngine_GetCharacterAnimationStateJson(nullptr, nullptr, 0, &required) ==
                      ROWL_RESULT_INVALID_HANDLE,
              "dead/null handle -> INVALID_HANDLE");
    TEST_PASS("C API: capability bit, validate/slice helpers, caller buffers, dead handle");
}

struct TempProject {
    std::filesystem::path root;
    TempProject() {
        root = std::filesystem::temp_directory_path() /
               ("rowl_char_anim_" + std::to_string(reinterpret_cast<uintptr_t>(this)) + "_" +
                std::to_string(std::chrono::steady_clock::now().time_since_epoch().count()));
        std::filesystem::create_directories(root / "Assets" / "images");
    }
    ~TempProject() {
        std::error_code ec;
        std::filesystem::remove_all(root, ec);
    }
    std::filesystem::path image(const std::string& name) const {
        return root / "Assets" / "images" / name;
    }
};

std::string characterScene(const std::string& id, const json& animation) {
    return json::array({{{"type", "character"}, {"id", id}, {"enabled", true},
                         {"data", {{"sprite", "legacy_fallback.png"},
                                   {"x", 0}, {"y", 0}, {"width", 1920}, {"height", 1080},
                                   {"animation", animation}}}}})
        .dump();
}

void testEngineEndToEnd() {
    TempProject project;
    // 4 hucreli 32x8 sprite sayfasi: kirmizi, yesil, mavi, beyaz.
    const std::array<uint32_t, 4> sheetColors = {0xFF0000FFu, 0x00FF00FFu, 0x0000FFFFu,
                                                 0xFFFFFFFFu};
    writePng(project.image("anim_sheet.png"), 32, 8,
             [&](int x, int) { return sheetColors[static_cast<std::size_t>(x / 8)]; });
    writeSolid(project.image("anim_pose.png"), 0x808080FFu);
    writeSolid(project.image("anim_mouth_closed.png"), 0x202020FFu);
    writeSolid(project.image("anim_mouth_a.png"), 0xFF00FFFFu);
    writeSolid(project.image("anim_mouth_b.png"), 0x00FFFFFFu);
    writeSolid(project.image("anim_eyes.png"), 0xFFFF00FFu);

    RowlEngineHandle h = RowlEngine_Create();
    checkAnim(h != nullptr && RowlEngine_Init(h, 320, 180, 0) == 1, "engine init");
    RowlEngine_SetProjectDirectory(h, project.root.string().c_str());

    // 1) Sprite sayfasi kare dizisi gercekten ciziliyor (merkez piksel).
    //    320x180, 1920x1080 kutu, kare hucre -> 180x180 merkezde; (160,90).
    RowlEngine_UpdateSceneFromJson(
        h, characterScene("hero", {{"expressions",
                                    {{"run", {{"sheet", "anim_sheet.png"}, {"cols", 4},
                                              {"rows", 1}, {"fps", 8}, {"loop", true}}}}}})
               .c_str());
    checkAnim(RowlEngine_GetLastResultCode(h) == ROWL_RESULT_OK, "scene update OK");
    json st = stateOf(h, "hero");
    checkAnim(st["errors"].empty(), "all sheet assets resolve: " + st.dump());
    const std::array<std::array<uint8_t, 3>, 4> expectRgb = {
        {{255, 0, 0}, {0, 255, 0}, {0, 0, 255}, {255, 255, 255}}};
    RowlEngine_Step(h, 0.001f);
    for (int k = 0; k < 9; ++k) {
        const auto px = pixelAt(h, 160, 90);
        const auto& e = expectRgb[static_cast<std::size_t>(k % 4)];
        checkAnim(near(px, e[0], e[1], e[2]),
                  "sheet frame " + std::to_string(k % 4) + " must be drawn, got " + rgb(px));
        checkAnim(stateOf(h, "hero")["frame"] == k % 4, "state frame tracks the drawn cell");
        RowlEngine_Step(h, 0.125f);
    }
    checkAnim(RowlEngine_IsPreviewFrameStatic(h) == 0, "playing animation keeps preview live");
    TEST_PASS("engine draws sprite-sheet cells frame by frame (pixel-verified)");

    // 2) Katmanli ifade: durus + agiz (konusurken dongu) + gorunurluk.
    const json layered = {
        {"seed", 11},
        {"transition", 0.0},  // onceki "run" ifadesinden aninda gecis
        {"expression", "talking"},
        {"expressions",
         {{"talking",
           {{"layers", json::array({
                {{"name", "pose"}, {"image", "anim_pose.png"}},
                {{"name", "eyes"}, {"role", "blink"}, {"frames", json::array({"anim_eyes.png"})},
                 {"fps", 24}, {"interval", {30, 40}}},
                {{"name", "mouth"}, {"role", "talk"},
                 {"frames", {"anim_mouth_a.png", "anim_mouth_b.png"}}, {"fps", 12},
                 {"idle", "anim_mouth_closed.png"}},
            })}}},
          {"calm", {{"image", "anim_pose.png"}}}}}};
    RowlEngine_UpdateSceneFromJson(h, characterScene("hero", layered).c_str());
    RowlEngine_Step(h, 0.001f);
    checkAnim(near(pixelAt(h, 160, 90), 0x20, 0x20, 0x20),
              "silent: closed mouth on top, got " + rgb(pixelAt(h, 160, 90)));
    checkAnim(RowlEngine_SetCharacterAnimationTalking(h, "hero", 1) == ROWL_RESULT_OK,
              "talking override on");
    RowlEngine_Step(h, 0.001f);
    checkAnim(near(pixelAt(h, 160, 90), 255, 0, 255),
              "talking frame 0 (magenta), got " + rgb(pixelAt(h, 160, 90)));
    RowlEngine_Step(h, 1.0f / 12.0f);
    checkAnim(near(pixelAt(h, 160, 90), 0, 255, 255),
              "talking frame 1 (cyan), got " + rgb(pixelAt(h, 160, 90)));
    checkAnim(RowlEngine_SetCharacterAnimationLayerVisible(h, "hero", "mouth", 0) ==
                  ROWL_RESULT_OK,
              "hide mouth");
    RowlEngine_Step(h, 0.001f);
    checkAnim(near(pixelAt(h, 160, 90), 128, 128, 128),
              "mouth hidden -> pose visible, got " + rgb(pixelAt(h, 160, 90)));
    checkAnim(RowlEngine_SetCharacterAnimationLayerVisible(h, "hero", "nope", 0) ==
                      ROWL_RESULT_INVALID_ARGUMENT &&
                  json::parse(animState(h))["last_error"].get<std::string>().find("nope") !=
                      std::string::npos,
              "unknown layer -> INVALID_ARGUMENT + last_error");
    TEST_PASS("engine draws layered expression: pose + talking mouth + visibility (pixels)");

    // 3) Ifade gecisi: C API + sahne guncellemesi (ayni id).
    checkAnim(RowlEngine_SetCharacterAnimationExpression(h, "hero", "calm", 0.5f) ==
                  ROWL_RESULT_OK,
              "expression change");
    RowlEngine_Step(h, 0.25f);
    st = stateOf(h, "hero");
    checkAnim(st["previous"] == "talking" &&
                  std::abs(st["transition_progress"].get<double>() - 0.5) < 0.01,
              "transition half way: " + st.dump());
    RowlEngine_Step(h, 0.25f);
    RowlEngine_Step(h, 0.05f);
    checkAnim(stateOf(h, "hero")["previous"].is_null(), "transition finished");
    checkAnim(RowlEngine_SetCharacterAnimationExpression(h, "hero", "angry", 0.0f) ==
                      ROWL_RESULT_INVALID_ARGUMENT &&
                  RowlEngine_SetCharacterAnimationExpression(h, "ghost", "calm", 0.0f) ==
                      ROWL_RESULT_INVALID_ARGUMENT,
              "unknown expression / id rejected");

    json next = layered;
    next["expression"] = "talking";
    next["transition"] = 0.4;
    RowlEngine_UpdateSceneFromJson(h, characterScene("hero", next).c_str());
    st = stateOf(h, "hero");
    checkAnim(st["expression"] == "talking" && st["previous"] == "calm",
              "scene update on the same id crossfades: " + st.dump());

    // 4) Sahneye giris belirmesi (yeni id).
    json entering = {{"enter_fade", 1.0}, {"expressions", {{"n", {{"image", "anim_pose.png"}}}}}};
    RowlEngine_UpdateSceneFromJson(h, characterScene("newcomer", entering).c_str());
    checkAnim(stateOf(h, "newcomer")["enter_progress"] == 0.0, "enter starts at 0");
    // Engine::step dt'yi 0.25 sn'ye kirpar: 0.5 sn = iki adim.
    RowlEngine_Step(h, 0.25f);
    RowlEngine_Step(h, 0.25f);
    checkAnim(std::abs(stateOf(h, "newcomer")["enter_progress"].get<double>() - 0.5) < 0.01,
              "enter half way after 0.5 s");
    TEST_PASS("engine expression crossfade (API + scene update) and enter fade-in");

    // 5) Eksik dosya: anlamli tani, sahne yasar.
    RowlEngine_UpdateSceneFromJson(
        h, characterScene("lost", {{"expressions",
                                    {{"idle", {{"frames", {"anim_pose.png", "nope_missing.png"}},
                                               {"fps", 12}}}}}})
               .c_str());
    st = stateOf(h, "lost");
    checkAnim(st["errors"].size() == 1 &&
                  st["errors"][0] ==
                      "missing asset 'nope_missing.png' (expression 'idle', frame 1)",
              "missing frame diagnosed precisely: " + st.dump());
    // Bolunmeyen sprite sayfasi da tanilanir (gercek doku boyutuyla).
    RowlEngine_UpdateSceneFromJson(
        h, characterScene("odd", {{"expressions",
                                   {{"idle", {{"sheet", "anim_sheet.png"}, {"cols", 3},
                                              {"rows", 1}}}}}})
               .c_str());
    st = stateOf(h, "odd");
    checkAnim(st["errors"].size() == 1 &&
                  st["errors"][0].get<std::string>().find("not divisible into a 3x1 grid") !=
                      std::string::npos,
              "non-divisible real sheet diagnosed: " + st.dump());
    // Bozuk animasyon -> legacy sprite'a duser + last_error.
    RowlEngine_UpdateSceneFromJson(
        h, characterScene("broken", {{"expressions", {{"x", {{"frames", json::array({"a.png"})}, {"fps", -1}}}}}})
               .c_str());
    const json root = json::parse(animState(h));
    checkAnim(root["characters"].empty() &&
                  root["last_error"].get<std::string>().find("character 'broken'") !=
                      std::string::npos,
              "broken animation falls back to legacy with a diagnostic: " + root.dump());
    TEST_PASS("engine: missing file + bad sheet diagnosed, broken spec falls back");

    // 6) Determinizm uctan uca: ayni tohum + ayni Step dizisi = ayni kirpma.
    const auto runBlinks = [&](uint64_t seed) {
        RowlEngine_UpdateSceneFromJson(h, characterScene("blinker", layeredSpecJson(1)).c_str());
        RowlEngine_SetCharacterAnimationSeed(h, "blinker", seed);
        std::string trace;
        for (int n = 0; n < 900; ++n) {
            RowlEngine_Step(h, 1.0f / 60.0f);
            trace += stateOf(h, "blinker")["layers"][1]["blinking"].get<bool>() ? '1' : '0';
        }
        // Sahneyi bosalt: sonraki kosu taze animator alsin.
        RowlEngine_UpdateSceneFromJson(h, "[]");
        return trace;
    };
    const std::string t1 = runBlinks(77);
    const std::string t2 = runBlinks(77);
    checkAnim(t1 == t2 && t1.find('1') != std::string::npos,
              "seeded blink schedule reproducible through the engine");
    checkAnim(RowlEngine_SetCharacterAnimationSeed(h, "blinker", 1) == ROWL_RESULT_INVALID_ARGUMENT,
              "seed on a removed character rejected");

    RowlEngine_Shutdown(h);
    RowlEngine_Destroy(h);
    TEST_PASS("engine blink determinism with a seeded RNG");
}

} // namespace

void test_character_animation() {
    TEST_SECTION("Character expression animation (sequence, layered, blink, talk, transitions)");
    testFrameTiming();
    testSpriteSheetSlicing();
    testBlinkRng();
    testTalkAndLayers();
    testTransitionAndEnter();
    testSchema();
    testMissingAssetsAndSkeleton();
    testCApiSurface();
    testEngineEndToEnd();
}
