# Motor modülleri ve sınırları (K32)

- **Durum:** Kabul edildi (Chaple, 2026-12-05). Açık sorular 1, 2 ve 11 öneriyle kapandı; diğerleri tabloda.
- **Tarih:** 2026-12-05
- **Dayandığı kararlar:**
  - K31 (`kod-duzeni.md`): kod `rowl2/` altında, katman tablosu, `cargo xtask check-layers`.
  - K1 (`veri-modeli.md`): sahne → nesne → bileşen, şema her şeyi anlatır.
  - K2 / ADR 0002: `bevy_ecs = "=0.20.1"`. Dinamik bileşen `ComponentDescriptor` + `insert_by_id` ile yapılır, unsafe tek modülde kalır.
  - ADR 0004 (wgpu + parley), ADR 0005 (cpal + kendi karıştırıcımız + libopus), ADR 0007 (Luau, JIT kapalı).
  - K8: WASM eklentisi wasmtime ile, Faz 5'te gelir. Mimari şimdiden buna uygun kurulur.
  - K11 (`telemetri.md`): her etkinlik veridir.
  - Karar 6: yerleşik = mod. Karar 13: UUID ↔ kısa sayı.
- **Kural:** Editör C#/Avalonia 12'dir. Motorla C ABI üzerinden konuşur (K3).

## 1. Amaç ve kapsam

Motorun parçaları arasındaki sınırları belge değil, derleyici ve CI korumalı. Bu belge o sınırları tek tek yazar.

**K32 şunları kesinleştirir:**
- Her crate'in tek satırlık sorumluluğunu, izinli ve yasak bağımlılıklarını.
- `check-layers` komutunun denetleyeceği kuralları.
- `rowl-scene` ile `rowl-runtime` arasındaki sınırı. Buna bevy_ecs türlerinin dışarı sızmaması dahildir.
- Tek bir `Module` arayüzünü ve kayıt defterlerini. "Yerleşik = mod" ilkesi kodda bu yolla uygulanır.
- Sistem aşamalarını ve sıralama kuralını.
- Olay yolunun anlamını: sıra, ömür, köprüler.
- Hangi mod türünün hangi kayıt defterine yazabileceğini.
- Modül sınırındaki hata ve panik ilkesini.
- Testlerin ve ölçümlerin nerede durduğunu.

**K32 şunları başka kararlara bırakır:**

| Konu | Karar yeri |
|---|---|
| C ABI biçimi, csbindgen, hata kodu ve panik sözleşmesi | K3 (§5a) |
| İş parçacığı, paralel zamanlayıcı, async yükleme, mobilde askıya alma | K19 |
| Motor editörle aynı süreçte mi, ayrı süreçte mi | K23 |
| Mod bildirimi, semver, izin adları, bağımlılık ve çakışma çözümü | K33 |
| Korumalı alan, kota değerleri, imza | K34 |
| Çizim, metin ve sesin iç yapısı | K4, K5, K6 |
| Telemetri biçimi ve `Sink` | K11 |

## 2. Katmanlar ve crate'ler

Temel, `kod-duzeni.md` §3–§4'tür. K32 buna iki yeni crate önerir (bkz. §10, soru 1):
- **`rowl-module`:** `Module` arayüzü, kayıt defterleri, aşamalar ve olay yolu. Hem katman 1'deki `rowl-story`/`rowl-save` hem de katman 2'deki sistemler bunu kullanır. Bu yüzden katman 1'de, `rowl-scene`'den sonra durur.
- **`rowl-frame`:** Kare verisi (çizim listesi, dizilmiş metin, erişilebilirlik ağacı). Sistemler birbirini kullanamaz; `rowl-ui`, `rowl-text` ve `rowl-render` arasındaki ortak veri bu yüzden katman 1'e iner (K31 §4 kuralı).

**Katman 1 sırası (öneri):** `rowl-util` → `rowl-telemetry` → `rowl-vfs`, `rowl-schema`, `rowl-frame` → `rowl-scene` → `rowl-module` → `rowl-story` → `rowl-save`

### 2.1 Crate tablosu

| Katman | Crate | Sorumluluk (tek satır) | İzinli iç bağımlılıklar | Yasak |
|---|---|---|---|---|
| 0 | `rowl-platform` | Pencere, giriş, dosya/depo, yaşam döngüsü, DPI | Yok (yalnız dış kütüphaneler) | Bütün `rowl-*` crate'leri |
| 1 | `rowl-util` | Kimlikler (UUID, `ShortId`), hata kodu, ortak küçük türler | Yok | Diğer bütün `rowl-*` |
| 1 | `rowl-telemetry` | `tracing` → JSONL, `Sink` arayüzü, halka tampon | util | vfs ve üstü |
| 1 | `rowl-vfs` | Dosya, `.rowlpkg` ve mod katmanları | platform, util, telemetry | schema, scene ve üstü |
| 1 | `rowl-schema` | Bileşen şeması, şema kayıt defteri, `ComponentTypeId`, `Value`, JSON Schema üretimi. Dosya okumaz; bayt ya da metin alır | util, telemetry | vfs, scene ve üstü |
| 1 | `rowl-frame` (yeni) | Kare verisi: çizim listesi, glif listesi, erişilebilirlik ağacı. Yalnız veri, mantık yok | util | Diğer bütün `rowl-*` |
| 1 | `rowl-basis` | Sıkıştırılmış resimler: KTX2 okuma ve çevirme, Basis Universal (Faz 1'de eklendi) | — | Bütün diğer crate'ler |
| 1 | `rowl-scene` | bevy_ecs sarmalayıcısı, sahne dosyası → dünya, hiyerarşi, dinamik bileşen | util, telemetry, schema | vfs, module ve üstü |
| 1 | `rowl-module` (yeni) | `Module`, `Registrar`, kayıt defterleri, `Stage`, `System`, olay yolu, hizmetler | platform, util, telemetry, vfs, schema, frame, scene | story, save ve üstü |
| 1 | `rowl-story` | Hikâye akışı, değişkenler, koşul çağrısı (trait üzerinden). Hikâye şemalarını ve sistemlerini kaydeden modül | 0 + katman 1'de solundakiler | save ve üstü |
| 1 | `rowl-save` | Kayıt, profil, geri sarma, yönlendirmeler | 0 + katman 1'de solundakiler (story dahil) | Katman 2 ve üstü |
| 2 | `rowl-render` | wgpu ile çizim; kare verisini çizer | 0, 1 | Diğer bütün sistemler |
| 2 | `rowl-text` | parley ile metin dizme ve zengin metin → `rowl-frame` glif listesi | 0, 1 | Diğer sistemler |
| 2 | `rowl-audio` | cpal, karıştırıcı, çözücüler (libopus, Symphonia) | 0, 1 | Diğer sistemler |
| 2 | `rowl-script` | Luau; betik API'sini VM'e bağlar; koşul değerlendirici; kota | 0, 1 | Diğer sistemler |
| 2 | `rowl-ui` | Oyun içi arayüz ve tema; girdiyi arayüz eylemine çevirir; düzeni kare verisine yazar | 0, 1 | Diğer sistemler |
| 2 | `rowl-anim` | Bileşen alanlarını zamana göre değiştirir | 0, 1 | Diğer sistemler |
| 2 | `rowl-video` | Ara sahne videosu | 0, 1 | Diğer sistemler |
| 2 | `rowl-a11y` | Erişilebilirlik ağacını platforma verir | 0, 1 | Diğer sistemler |
| 2 | `rowl-l10n` | Çeviri kataloğu; `TextCatalog` hizmetini sağlar | 0, 1 | Diğer sistemler |
| 2 | `rowl-wasm` (Faz 5) | wasmtime eklenti barındırıcısı (K8) | 0, 1 | Diğer sistemler |
| 3 | `rowl-runtime` | Modül listesi, kayıt ve dondurma, aşama çalıştırıcı, oyun döngüsü, hizmet bağlama | 0–2 | 4, 5 |
| 3 | `rowl-game` | Proje klasörünü ya da imzalı paketi oyun olarak açar (Faz 1'de eklendi) | 0–2, `rowl-runtime` | 4, 5 |
| 3 | `rowl-stage` | Penceresiz oynanan oyun ve resmi; oyuncu ile editör önizlemesi bunu paylaşır (Faz 1'de eklendi) | 0–2, `rowl-runtime`, `rowl-game` | 4, 5 |
| 4 | `rowl-ffi` | C ABI; editör köprüsü; panik yakalama (K3). Oyunu editörün içinde oynatır (`rowl_play`, `rowl_play_frame`); ses dinletir (`rowl_hear`), oyunu dışa aktarır (`rowl_export`) | 0–3 | Diğer katman 4 crate'leri |
| 4 | `rowl-convert` | Eski proje ve kayıt dönüştürücü | 0–3 | Diğer katman 4 crate'leri |
| 4 | `rowl-pack` | Paketleme ve dışa aktarma: imzalı paket, Linux/Windows zip, imzalı APK | 0–3 | Diğer katman 4 crate'leri (`rowl-editor-core` hariç) |
| 4 | `rowl-telemetry-cli` | Yerel sorgu + MCP sunucusu | 0–3 | Diğer katman 4 crate'leri |
| 4 | `rowl-storybot` | Bütün dalları gezen bot; çalışma zamanını çizim ve ses olmadan kurar | 0–3 | Diğer katman 4 crate'leri |
| 4 | `rowl-online` | Çevrim içi hizmet istemcisi (K58; çıkıştan sonra yazılır, Faz 1'de yalnız yeri) | 0–3 | Diğer katman 4 crate'leri |
| 5 | `rowl-player-*` | Platform uygulamaları | 0–4 | — |
| 5 | Editör (C#) | Motoru yalnız `rowl-ffi` C ABI'si üzerinden kullanır | Cargo bağımlılığı yok | Rust iç crate'lerine doğrudan erişim |

**Notlar:**
- `rowl-platform` `rowl-telemetry`'yi kullanamaz. Olaylarını doğrudan `tracing` ile yazar; `rowl-telemetry` bunları toplar.
- Bir sistem başka bir sistemden bir şey isterse üç yol vardır:
  1. Veri `rowl-frame`'e iner.
  2. Haberleşme olay yolundan geçer (§6).
  3. Katman 1'de bir hizmet trait'i tanımlanır, sistem bunu uygular, `rowl-runtime` ikisini bağlar (§4.3).

### 2.2 Dış kütüphanelerin sahibi

Her ağır dış kütüphanenin tek bir sahibi vardır. Kütüphane yükseltilince yalnız o crate değişir.

| Dış kütüphane | Tek sahip crate | Not |
|---|---|---|
| `bevy_ecs` | `rowl-scene` | ADR 0002 |
| `mlua` | `rowl-script` | ADR 0007: motorun geri kalanı mlua türü görmez |
| `wgpu` | `rowl-render` | Yüzey `raw-window-handle` ile kurulur |
| `winit` | `rowl-platform` | |
| `parley` | `rowl-text` | |
| `cpal`, `opusic-sys`, `symphonia` | `rowl-audio` | |
| `wasmtime` | `rowl-wasm` (Faz 5) | |

### 2.3 `cargo xtask check-layers` denetimleri

| # | Kural | Nasıl |
|---|---|---|
| 1 | Bağımlılık yalnız aşağı katmana gider | `cargo metadata` ↔ `layers.toml` |
| 2 | Aynı katmanda yalnız soldaki crate kullanılır (katman 1 sırası) | `layers.toml` içindeki sıra |
| 3 | Katman 2 crate'leri birbirini kullanmaz | Yan bağlantı varsa CI kırılır |
| 4 | Katman 4 crate'leri birbirini kullanmaz | Aynı |
| 5 | Tablo 2.2'deki dış kütüphanelere yalnız sahibi bağlanır | `layers.toml` → `owned_deps` |
| 6 | Sahip crate'in genel API'sinde yabancı tür görünmez. Örnek: `rowl-scene`'de `bevy_ecs::*` yok | rustdoc JSON taraması; yöntem uygulamada seçilir |
| 7 | Her crate `#![deny(unsafe_code)]` ile başlar. `#[allow(unsafe_code)]` yalnız `layers.toml`'da listelenen modüllerde olur. `rowl-scene` için tek izinli modül `dynamic` | Kaynak taraması + `clippy::undocumented_unsafe_blocks` |
| 8 | Bileşen türü adları (`"rowl.` ile başlayan dize sabitleri) yalnız `rowl2/schemas/` altında ve yerleşik modüllerin kayıt dosyasında (`src/module.rs`) geçer. `rowl-scene`, `rowl-schema`, `rowl-module`, `rowl-runtime`, `rowl-save`, `rowl-vfs`, `rowl-ffi` içinde geçmez. Tek istisna, `rowl-schema`'daki ayrılmış ad alanı sabitidir | Kaynak taraması |
| 9 | Ortak sürümler çalışma alanında durur. Crate'ler `workspace = true` kullanır; `bevy_ecs`'i kendi başına sürümle yazan crate olmaz | `Cargo.toml` taraması |

## 3. `rowl-scene` ile `rowl-runtime` sınırı

### 3.1 İlke

- bevy_ecs **yalnız** `rowl-scene`'nin içinde yaşar.
- Dışarıya kendi türlerimiz açılır.
- bevy_ecs'in zamanlayıcısı (`Schedule`) **kullanılmaz**. Aşama sırasını `rowl-runtime` kendisi yürütür.
  - Neden: bevy'de sürümden sürüme en çok değişen yerlerden biri zamanlayıcıdır. Kullanmazsak bevy yüzeyimiz dünya, bileşen, sorgu ve değişiklik takibiyle sınırlı kalır.

### 3.2 Hangi tür nerede

| Tür | Yer | Dışarı açık mı |
|---|---|---|
| `World`, `Entity`, `ComponentId`, `Tick`, `QueryState`, `ComponentDescriptor` | `rowl-scene` içi | Hayır |
| `ObjectUuid`, `SceneUuid`, `ShortId` (karar 13) | `rowl-util` | Evet |
| `ComponentTypeId`, `FieldId`, `Field<T>`, `Schema`, `Value` | `rowl-schema` | Evet |
| `EntityId` (opak canlı tutamaç) | `rowl-scene` | Evet; iç düzeni gizli |
| `Scene`, `SceneView`, `SceneMut`, `ComponentRef`, `ComponentMut` | `rowl-scene` | Evet |
| `QuerySpec`, `PreparedQuery`, `Commands`, `Res<T>` | `rowl-scene` | Evet |
| `Module`, `Registrar`, `System`, `Stage`, `SystemCtx`, olay türleri | `rowl-module` | Evet |
| Aşama çalıştırıcı, oyun döngüsü, modül listesi | `rowl-runtime` | Yalnız kurucu (`RuntimeBuilder`) |

**Kimlik katmanları:**
- **UUID:** Dosyada ve kayıtta durur, kalıcıdır.
- **`ShortId`:** UUID'nin oturum içindeki kısa karşılığıdır (karar 13). `ref:` alanları çalışma anında bunu taşır.
- **`EntityId`:** Canlı nesne tutamacıdır. Nesne silinip yeniden yüklenince değişebilir. Kayda hiçbir zaman yazılmaz.
- `rowl-scene`, `ObjectUuid ↔ ShortId ↔ EntityId` eşlemesini tutar.
- `EntityId` C ABI'den geçerken `u64` bitlerine çevrilir. Bitlerin anlamı sözleşme değildir.

### 3.3 Yüzey (taslak)

```rust
// TASLAK — derlenmesi gerekmez
pub struct EntityId(/* gizli */);
impl EntityId {
    pub fn to_bits(self) -> u64;
    pub fn from_bits(bits: u64) -> Option<Self>;
}

pub struct Scene { /* gizli: bevy World + kimlik eşlemeleri */ }
impl Scene {
    pub fn new(schemas: Arc<SchemaRegistry>) -> Self;
    pub fn load_scene(&mut self, doc: &[u8]) -> Result<SceneUuid, SceneError>;
    pub fn prepare(&mut self, q: &QuerySpec) -> Result<PreparedQuery, SceneError>;
    pub fn apply(&mut self, cmds: Commands) -> Result<(), SceneError>;
    pub fn view(&self) -> SceneView<'_>;
}

impl SceneView<'_> {
    pub fn get(&self, e: EntityId, ty: ComponentTypeId) -> Option<ComponentRef<'_>>;
    pub fn iter<'q>(&'q self, q: &'q PreparedQuery) -> impl Iterator<Item = (EntityId, Row<'q>)>;
    pub fn by_uuid(&self, id: ObjectUuid) -> Option<EntityId>;
    pub fn parent(&self, e: EntityId) -> Option<EntityId>;
}

impl ComponentRef<'_> {
    pub fn read<T: FieldType>(&self, f: Field<T>) -> T::Ref<'_>; // hızlı, ad araması yok
    pub fn value(&self, f: FieldId) -> ValueRef<'_>;              // genel yol (betik, editör)
}

pub struct QuerySpec { /* with, without, changed */ }
impl QuerySpec {
    pub fn with(self, ty: ComponentTypeId) -> Self;
    pub fn without(self, ty: ComponentTypeId) -> Self;
    pub fn changed(self, ty: ComponentTypeId) -> Self; // "bu sistemin son koşusundan beri"
}

impl Commands { // yapısal değişiklikler; aşama sonunda uygulanır
    pub fn spawn(&mut self, uuid: ObjectUuid) -> PendingEntity;
    pub fn despawn(&mut self, e: EntityId);
    pub fn insert(&mut self, e: EntityId, ty: ComponentTypeId, data: ComponentData);
    pub fn remove(&mut self, e: EntityId, ty: ComponentTypeId);
}
```

**Kurallar:**
- **Alan adı bir kez çözülür.** Sistem, kayıt anında `Field<T>` tutamacını alır. Örnek: `schemas.field::<Vec2>(transform, "position")`. Tür uyuşmazsa kayıt hata verir. Kare içinde ad araması yapılmaz.
- **Alan yazma:** Yalnız sistemin bildirdiği yazma erişimi içinde, `SceneMut::get_mut` ile hemen yapılır. Değişiklik takibi işaretlenir.
- **Yapısal değişiklik** (nesne doğurma ya da silme, bileşen ekleme ya da çıkarma) yalnız `Commands` ile yapılır. Aşama sonunda, sistem sırasıyla uygulanır.
- **Değişiklik takibi:** Dışarıya yalnız `changed(ty)` süzgeci açılır. Her sistemin son koşu anını `rowl-scene` içeride tutar; bevy `Tick` dışarı çıkmaz.
- **Kaynaklar** (`Res<T>`): Modülün Rust durumu (ör. karıştırıcı tutamacı) için kullanılır. İçeride bevy kaynağı olarak tutulur, ama bevy'nin `Resource` trait'i dışarıdan istenmez. Koşul: `T: Send + Sync + 'static`.

### 3.4 Dinamik bileşen modülü (`rowl-scene/src/dynamic.rs`)

- Unsafe kodun izinli olduğu **tek** yerdir (ADR 0002, kural 2.3-7).
- **Görevleri:**
  - Şemadan bellek düzeni hesaplamak.
  - `ComponentDescriptor` kurmak.
  - `insert_by_id` ile bileşen eklemek.
  - Ham işaretçiyi `ComponentRef` / `ComponentMut` içine güvenli biçimde sarmak.
- **Değişken boyutlu alanlar** (`string`, `list`, `map`, `struct`) sahipli işaretçi olarak durur. Descriptor'ın drop işlevi bunları serbest bırakır. Düzenin ayrıntısı ilk uygulamada belirlenir ve dışarıya hiç görünmez.
- **Statik Rust bileşeni yok.** Motorun kendi bileşenleri de bu modülden geçer ("Yerleşik = mod").
- Çalışma anında oluşan geçici veri (ör. hesaplanmış dünya dönüşümü) modülün kendi `Res<T>`'sinde ya da "geçici" işaretli şema bileşeninde tutulur (§10, soru 3).
- **Testler:** ekleme, okuma, değiştirme, değişiklik takibi, silme/drop. Miri ile koşturulması denenir.

## 4. Kayıt defterleri

### 4.1 Defterler

| Defter | Ne kaydolur | Yer | Kim okur |
|---|---|---|---|
| Bileşen şeması | `rowl.component-schema/1` belgeleri → `ComponentTypeId` | `rowl-schema` | scene, save, convert, editör (FFI üzerinden), betik |
| Sistem | `SystemDesc` + `Box<dyn System>` | `rowl-module` | runtime |
| Varlık yükleyici | `AssetLoader`. Şemadaki `asset:<tür>` ile eşleşir | `rowl-module` | runtime, vfs üzerinden yükleme |
| Olay türü | Ad + veri şeması + `EventPolicy` | `rowl-module` | olay yolu, telemetri köprüsü, editör köprüsü, betik |
| Betik API'si | VM'den bağımsız işlev tanımları (`ScriptApiDesc`) | `rowl-module` | `rowl-script` (Luau'ya bağlar), ileride `rowl-wasm` |
| Dışa aktarıcı | `ExportStep`: hedef + varlık dönüştürme adımı | `rowl-module` | `rowl-pack` |
| Hizmet | Katman 1'de tanımlı trait'in uygulaması (`Arc<dyn TextCatalog>` gibi) | `rowl-module` | Sistemler, `rowl-story`, `rowl-schema` göçleri |

Yeni defter gerekirse (arayüz bileşeni, geçiş efekti, gölgelendirici) aynı kalıpla `Registrar`'a eklenir.

### 4.2 Tek giriş: `Module` (taslak)

```rust
// TASLAK — derlenmesi gerekmez
pub trait Module: Send + 'static {
    fn manifest(&self) -> &ModuleManifest;
    fn register(&mut self, r: &mut Registrar<'_>) -> Result<(), RegisterError>;
}

pub struct ModuleManifest {
    pub id: ModuleId,              // "rowl.audio", "yazar.mod"
    pub version: Version,
    pub depends: Vec<Dependency>,  // çözümü K33
    pub kind: ModuleKind,
}
pub enum ModuleKind { Builtin, Content, Script, Plugin /* WASM, Faz 5 */ }

impl Registrar<'_> {
    pub fn component_schema(&mut self, src: SchemaSource) -> Result<ComponentTypeId, RegisterError>;
    pub fn lookup_component(&self, name: &str) -> Result<ComponentTypeId, RegisterError>;
    pub fn system(&mut self, desc: SystemDesc, sys: Box<dyn System>) -> Result<SystemId, RegisterError>;
    pub fn asset_loader(&mut self, l: Box<dyn AssetLoader>) -> Result<(), RegisterError>;
    pub fn event_type(&mut self, desc: EventTypeDesc) -> Result<EventTypeId, RegisterError>;
    pub fn script_api(&mut self, api: ScriptApiDesc) -> Result<(), RegisterError>;
    pub fn exporter(&mut self, step: Box<dyn ExportStep>) -> Result<(), RegisterError>;
    pub fn service<S: ?Sized + Send + Sync + 'static>(&mut self, s: Arc<S>) -> Result<(), RegisterError>;
    pub fn resource<T: Send + Sync + 'static>(&mut self, value: T);
}
```

**"Yerleşik = mod" kodda şöyle uygulanır:**
- Her yerleşik crate tek bir `Module` uygular (`AudioModule`, `StoryModule`…).
- Yerleşik şemalar `rowl2/schemas/rowl.*.json` dosyalarındadır. Mod şemalarıyla **aynı** `component_schema` çağrısıyla, aynı ayrıştırıcıdan geçer. Gömülü olmaları (`include_str!`) yolu değiştirmez.
- Modlar Rust kodu taşımaz. `rowl-runtime` onları uyarlayıcılarla `Module`'e çevirir:
  - `ContentModule`: şema + VFS katmanı.
  - `ScriptModule`: `rowl-script` içinde.
  - `PluginModule`: `rowl-wasm` içinde, Faz 5.
  - Sonra hepsi **aynı** `Registrar`'dan geçer.
- Bir sistem başka bir modülün bileşenini adıyla bir kez arar (`lookup_component`). Bunun için o modülü `depends` içinde bildirir. Crate bağımlılığı gerekmez.
- Motorun çekirdeğinde (`rowl-scene`, `rowl-save`, `rowl-runtime`, editör köprüsü) bileşen adına göre dallanan kod yoktur (kural 2.3-8).
- Yerleşik modülleri listeleyen tek yer `rowl-runtime`'daki kurucudur. Örneğin `rowl-storybot` çizim ve sesi listeye eklemez.

**Yerleşik bileşenlerin sahibi (öneri):**

| Bileşenler | Kaydeden modül |
|---|---|
| `rowl.transform`, `rowl.sprite`, `rowl.camera`, `rowl.transition` | `rowl-render` |
| `rowl.dialogue`, `rowl.choice`, `rowl.set_variables`, `rowl.character` | `rowl-story` |
| `rowl.music`, `rowl.sound` | `rowl-audio` |
| `rowl.script` | `rowl-script` |

### 4.3 Hizmetler: sistemler arası bağ

- Bir katman 1 crate'i ihtiyacını trait olarak tanımlar. Bir katman 2 crate'i bu trait'i uygular. `rowl-runtime` ikisini bağlar.
- **Örnekler:**
  - `rowl-story::StoryScripts` (taslakta `ConditionEval`): basit olmayan `when` ifadeleri ve sahne betikleri için. `rowl-script` uygular. Betikler `Script` aşamasında değil, hikâye akışının içinde koşar.
  - `rowl-schema::MigrationRunner`: şema göç betikleri için. `rowl-script` uygular.
  - `rowl-module::TextCatalog`: `content_id` → metin. `rowl-l10n` uygular, `rowl-ui` kullanır.
- Hizmet bulunamazsa dondurma aşaması hata verir. Kare içinde "yok" durumu olmaz.

### 4.4 Kayıt sırası, bağımlılık, çakışma

1. **Toplama:**
   - Önce yerleşik modüller, `depends` grafına göre sıralanır. Eşitlikte `id` sırası kullanılır.
   - Sonra projenin kendi içeriği (`MyGame/schemas/`, `scripts/`) proje modülü olarak gelir.
   - En son modlar, `project.rowl.json` → `mods` sırasıyla gelir (K1 §10).
2. **Dondurma** (bir hata çıkarsa açılış durur ve rapor hatanın kaynağı olan modülü adıyla gösterir):
   - Ad alanı denetimi: `rowl.*` yalnız `Builtin` türü modüllere ayrılmıştır. Modlar yalnız kendi ad alanlarına yazar.
   - Aynı ad iki kez kaydedilemez (bileşen, olay, sistem, betik işlevi). Bilinçli üzerine yazma izni K33'te çözülür.
   - Şemadaki her `requires`, her `asset:<tür>` ve her `ref:<tür>` karşılığını bulmalıdır.
   - Sistemlerin `before`/`after` ilişkileri döngü kurmamalıdır.
   - Gereken bütün hizmetler kaydedilmiş olmalıdır.
3. **Kurma:** `rowl-scene`, `ComponentTypeId → bevy ComponentId` tablosunu ve hazır sorguları kurar.
4. **Çalışma:** Defterler artık salt okunurdur (`Arc<Registry>`). Editörde yeniden yükleme yeni bir defter ve yeni bir dünya kurar (§10, soru 9).

## 5. Sistem arayüzleri

### 5.1 Trait'ler (taslak)

```rust
// TASLAK — derlenmesi gerekmez
pub trait System: Send + 'static {
    fn run(&mut self, cx: &mut SystemCtx<'_>) -> Result<(), SystemError>;
}

pub struct SystemDesc {
    pub name: SystemName,          // "rowl.ui.layout"
    pub stage: Stage,
    pub after: Vec<SystemName>,
    pub before: Vec<SystemName>,
    pub access: Access,            // okunan/yazılan bileşen türleri, kaynaklar, olaylar
}

pub enum Stage { Input, Story, Script, Anim, Audio, RenderPrep }

pub struct SystemCtx<'a> {
    pub scene: SceneMut<'a>,       // yalnız bildirilen erişim
    pub cmds: &'a mut Commands,
    pub events: EventCtx<'a>,
    pub res: ResCtx<'a>,
    pub frame: &'a mut FrameData,  // yalnız RenderPrep aşamasında yazılabilir
    pub time: FrameTime,
}

pub trait AssetLoader: Send + Sync + 'static {
    fn kind(&self) -> AssetKind;                // şemadaki "asset:image" ile eşleşir
    fn extensions(&self) -> &[&'static str];
    fn load(&self, bytes: &[u8], cx: &LoadCtx) -> Result<AssetData, AssetError>;
}

pub trait EventSink: Send + 'static {
    fn accept(&mut self, ev: &EventRecord);    // telemetri ve editör köprüsü
}

pub trait ExportStep: Send + Sync + 'static {
    fn targets(&self) -> &[ExportTarget];
    fn run(&self, cx: &mut ExportCtx<'_>) -> Result<(), ExportError>;
}
```

### 5.2 Aşamalar

| Sıra | Aşama | İş | Tipik sistemler |
|---|---|---|---|
| — | Kare başı (runtime) | Platform olaylarını olay yoluna çevirir; biten varlık yüklemelerini teslim eder | Modül sistemi değil |
| 1 | `Input` | Girdiyi eyleme çevirir (ilerle, seç, menü) | `rowl-ui` (önce arayüz), `rowl-a11y` (ekran okuyucu eylemleri) |
| 2 | `Story` | Akış, satır, seçim, değişkenler | `rowl-story` |
| 3 | `Script` | Luau işleyicileri (`on_enter`, `on_line`, mod kancaları) | `rowl-script` |
| 4 | `Anim` | Zamana bağlı alan değişimi, geçişler, kamera | `rowl-anim`, `rowl-video` (zaman) |
| 5 | `Audio` | Ses komutlarını karıştırıcı halkasına yazar | `rowl-audio`, `rowl-video` (ses) |
| 6 | `RenderPrep` | Dünya dönüşümü, arayüz düzeni, metin dizme, erişilebilirlik ağacı → `FrameData` | `rowl-render`, `rowl-ui`, `rowl-text`, `rowl-a11y`, `rowl-video` |
| — | Kare sonu (runtime) | `rowl-render` kareyi çizer; olay yolu köprülere boşaltılır; `frame.stats` olayı yazılır | Modül sistemi değil |

**Sıralama kuralları:**
- Aşamalar arası sıra sabittir.
- Aşama içinde önce `before`/`after` ilişkilerine bakılır. Eşitlikte modül kayıt sırası, sonra sistemin kayıt sırası geçerlidir. Sonuç belirlenimcidir.
- `before`/`after` yalnız aynı aşamadaki sistemleri bağlar.
- `Commands` her aşamanın sonunda, sistem sırasıyla uygulanır.

### 5.3 İş parçacığı (ayrıntısı K19'da)

- **K32'nin koyduğu şartlar:**
  - `Module` ve `System` → `Send`.
  - `AssetLoader`, `ExportStep`, kaynaklar ve hizmetler → `Send + Sync`.
  - `System` için `Sync` istenmez.
- Her sistem erişimini (`Access`) bildirir. İlk sürüm sistemleri sırayla çalıştırır. K19 paralel çalıştırmayı bu bildirime dayandırabilir.
- `Send` olmayan nesneler (pencere, bazı GPU nesneleri, web'de JS nesneleri) sistemlere verilmez. Bunları `rowl-runtime` ve `rowl-render` ana iş parçacığında tutar.
- Sistemler kendi iş parçacığını açmaz. Tek istisna `rowl-audio`'nun cpal geri çağrısıdır: bu iş parçacığı tahsis ve kilit yapmaz, halka tampon kullanır (ADR 0005).
- Web'de iş parçacığı olmadığı varsayılır. Tasarım tek iş parçacığında da eksiksiz çalışır.

## 6. Olay yolu

### 6.1 Olay kaydı

```rust
// TASLAK — derlenmesi gerekmez
pub struct EventRecord {
    pub seq: u64,          // oturum içinde artan sıra numarası
    pub frame: u64,
    pub stage: Stage,
    pub kind: EventTypeId, // ad: "scene.enter", "yazar.mod.olay"
    pub source: ModuleId,
    pub data: Value,       // olay türünün şemasına uyar
}

pub struct EventPolicy {
    pub script_visible: bool,   // betikler abone olabilir mi
    pub editor_visible: bool,
    pub telemetry: TelemetryLevel, // Off | Dev
}
```

- Her olay **veridir**. Şemalı `Value` taşır; JSON'a, telemetriye ve C ABI'ye çevrilebilir.
- Olay şemasında `private` işaretli alanlar (ör. oyuncunun yazdığı metin) telemetri köprüsünde atılır (K11 "Toplanmayanlar").

### 6.2 Motor içi olaylar (ilk liste)

| Olay | Kaynak | Veri | Betik | Editör | Telemetri |
|---|---|---|---|---|---|
| `scene.enter` / `scene.exit` | `rowl-story` | sahne UUID, yükleme süresi | ✓ | ✓ | Dev |
| `story.line_shown` | `rowl-story` | sahne, `content_id`, satır sırası (metin yok) | ✓ | ✓ | Dev |
| `story.choice_made` | `rowl-story` | sahne, seçenek UUID | ✓ | ✓ | Dev |
| `choice.all_false` | `rowl-story` | sahne | — | ✓ | Dev |
| `save.write` / `save.load` / `save.fallback` | `rowl-save` | süre, boyut, geri dönülen sahne | ✓ (yalnız ilk ikisi) | ✓ | Dev |
| `asset.load` | runtime | tür, boyut, süre, önbellekten mi | — | ✓ | Dev |
| `script.error` / `script.slow` | `rowl-script` | dosya:satır, mesaj, süre | — | ✓ | Dev |
| `error` / `warn` | runtime (sistem `Err` döndürünce) | modül, kod, mesaj | — | ✓ | Dev |
| `input.*` | runtime (kare başı) | eylem | ✓ (süzülmüş) | — | Dev |

- `story.*` olayları telemetri kataloğunda yok; katalog bu belgeyle birlikte genişletilir (K11).
- **Uygulanan adlar (D4):** Hepsi `rowl.` ile başlar.
  - Hikâye duyurur: `rowl.scene.enter/exit/resume`, `rowl.story.line_shown/menu_shown/choice_made/end/problem`.
  - Hikâye dinler: `rowl.story.start{scene?}`, `rowl.story.advance`, `rowl.story.choose{option}`.
  - Kayıt dinler: `rowl.save.write/load{slot}`, `rowl.save.back`, `rowl.save.flush`; duyurur: `rowl.save.written/loaded/failed`.
  - `choice.all_false`, `rowl.story.problem` olayının kodudur; `save.fallback`, `rowl.save.loaded` olayının `via` alanıdır.
- Olay adlarında ad alanı kuralı §10, soru 12'de açıktır.

### 6.3 Abonelik

- **Rust sistemleri:** Kayıt anında `Access` içinde okuyacakları olay türlerini bildirir. Okumak için `cx.events.read::<T>()`, yazmak için `cx.events.emit(...)` kullanırlar.
- **Betikler:** `rowl.on("story.line_shown", fn)`. Yalnız `script_visible` olaylara abone olabilirler.
  - Betik modu yalnız kendi ad alanında olay üretebilir. `rowl.*` ya da motor olayı üretemez (sahte olay yok).
- **Telemetri köprüsü:** `rowl-runtime` bir `EventSink` takar. `telemetry = Dev` olan olaylar `tracing` olayına çevrilir. Halka tampon, JSONL ve çökme dökümü K11'dedir.
- **Editör köprüsü:** `rowl-ffi` bir `EventSink` takar. Editör abone olacağı türleri çalışma anında seçer. Taşıma biçimi ve taşma politikası K3 ve K23'e aittir. K32'nin şartı: taşma olursa sessizce kayıp olmaz; düşen olay sayısı bildirilir.
- **Oyuncu analitiği:** Bu yoldan otomatik akmaz. Ayrı kanaldır (K11 §7, K38).

### 6.4 Sıra ve ömür garantisi

- `seq` oturum boyunca tek ve artandır.
- Bir sistemin ürettiği olaylar üretim sırasını korur.
- Aynı aşamadaki sistemlerin olayları sistem sırasıyla birleşir. K19 paralel çalıştırmaya geçse de bu sıra değişmez. Bu sayede aynı girdi aynı olay dizisini verir (storybot ve geri sarma için gerekli).
- **Görünürlük:**
  - N. aşamada üretilen olay, aynı karede N'den sonraki aşamalarda görünür.
  - N ve öncesindeki aşamalarda bir sonraki karede görünür.
- Her abone her olayı **en çok bir kez** ve `seq` sırasıyla alır.
- **Ömür:** Olay iki kare sonra yoldan silinir.
- **Kalıcılık yok:**
  - Olay yolu bellekte durur.
  - Kalıcılığı telemetri `Sink`'i sağlar.
  - Oyun durumu olaylardan değil kayıttan gelir; olaylar kayda yazılmaz.

## 7. Modların erişim yüzeyi

**Yerel (Rust dinamik kütüphane) mod yolu yoktur.** Nedenleri: kararsız ABI, iOS ve web. Yerel kod yalnız yerleşik modüllerde bulunur. Onayı K33'te (§10, soru 11).

| Defter | Yerleşik modül | Proje (yazar) | İçerik modu | Betik modu | Eklenti (WASM, Faz 5) |
|---|---|---|---|---|---|
| Bileşen şeması | ✓ `rowl.*` | ✓ proje ad alanı | ✓ kendi ad alanı | ✓ kendi ad alanı | ✓ kendi ad alanı |
| Sistem | ✓ her aşama | Betik işleyicisi | ✗ | Yalnız `Script` aşamasında işleyici | K33: izin verilen aşamalar |
| Varlık yükleyici | ✓ | ✗ | ✗ (mevcut türlerde varlık ekler) | ✗ | K33/K34: izinle |
| Olay türü | ✓ | ✓ proje ad alanı | ✗ | ✓ kendi ad alanı | ✓ kendi ad alanı |
| Betik API'si (sağlama) | ✓ | ✗ | ✗ | K33 | K33 |
| Betik API'si (kullanma) | — | ✓ | ✗ | ✓ | ✓ (kendi bağlamasıyla) |
| Dışa aktarıcı | ✓ | ✗ | ✗ | ✗ | K33 |
| Hizmet | ✓ | ✗ | ✗ | ✗ | ✗ |
| VFS katmanı (sahne, varlık, locales) | — | ✓ | ✓ | ✓ | ✓ |

- **İçerik modu:** Yalnız veri ve şema getirir. Şema göç betikleri varsa korumalı alanda, `MigrationRunner` hizmetiyle çalışır.
- **Betik modu:**
  - Luau API'sini kullanır.
  - Motor durumunu doğrudan değiştiremez; değişiklik API'den komut olarak geçer.
  - Koşullar salt okunur ortamda çalışır. Salt okunur işlevler `ScriptFn.readonly` ile işaretlenir.
  - Kota ve korumalı alan kuralları ADR 0007'de ve K34'te: VM başına bellek sınırı, çağrı başına süre sınırı, silinen genel adlar, yalnız kaynak metin.
  - Mod başına ayrı ortam mı, ayrı VM mi: K33/K34.
- **Eklenti (WASM):**
  - Mimari şimdiden şuna uygundur: `Registrar`'dan geçen her veri şemalı `Value`'dur.
  - Betik API'si VM'den bağımsız tanımlanır.
  - Böylece `rowl-wasm` aynı defterlere ikinci bir bağlayıcı olarak eklenir; çekirdek değişmez.
- **Okuma:** Herkes şemaları okuyabilir. Betik ve eklenti, bileşen ve olaylara yalnız API'nin açtığı kadar erişir.
- **Projenin kendi betikleri de kotaya tabidir.** "Yazar özelleştirir" ilkesi yetki değil, içerik özgürlüğü demektir.

`ScriptApiDesc` taslağı:

```rust
// TASLAK — derlenmesi gerekmez
pub struct ScriptApiDesc { pub namespace: ModuleId, pub functions: Vec<ScriptFn> }
pub struct ScriptFn {
    pub name: &'static str,
    pub params: Vec<ValueType>,
    pub ret: ValueType,
    pub readonly: bool, // koşul ortamında kullanılabilir
    pub call: Arc<dyn Fn(&mut ScriptCallCtx<'_>, &[Value]) -> Result<Value, ScriptError> + Send + Sync>,
}
```

Aynı tanımdan `.d.luau` tanım dosyaları üretilir (ADR 0007, K43).

## 8. Hata ve panik politikası

### 8.1 Hata: her sınırda `Result`

- Modül sınırındaki her çağrı `Result` döndürür: `register`, `System::run`, `AssetLoader::load`, `ExportStep::run`, hizmet çağrıları.
- Her crate kendi hata türünü tanımlar. Ortak biçim `rowl-util`'dedir:
  - kararlı kod (ör. `audio.decode_failed`),
  - modül kimliği,
  - geliştirici mesajı (İngilizce),
  - ciddiyet: `Warn` | `Recoverable` | `Fatal`.
- Kullanıcıya giden metin hiçbir zaman hata mesajı değildir. Çeviri kataloğundan gelir (K31 §6).
- Sistem `Err` döndürünce runtime `error` olayı üretir:
  - `Recoverable`: kare devam eder. Aynı hata tekrar ederse olaylar seyreltilir ve sayılır.
  - `Fatal`: döngü düzgünce durur. Oyuncuya çevrili hata ekranı gösterilir, telemetri yazılır.
- Betik hatası, WASM tuzağı, bozuk varlık ve bozuk kayıt **panik değildir**. `Result` olarak döner, oyun devam eder.

### 8.2 Panik: hata ayıklama bulgusu, denetim akışı değil

- Öneri: ürün kodunda `clippy::unwrap_used` ve `expect_used` yasak olsun. Testlerde serbesttir.
- **Sistem sınırında `catch_unwind` yoktur.** Gerekçeler:
  - Panik dünyayı yarım değişmiş bırakabilir.
  - Böyle bir durumla devam etmek kaydı bozabilir.
  - wasm hedefinde çözme (unwind) yoktur.
- **Panik kancası:** Uygulama (`rowl-player-*`) kurar. Halka tamponu diske döker; `panic` olayı yazar (K11).
- **C ABI sınırı** (`rowl-ffi`): Her dışa açık işlev `catch_unwind` ile sarılır. Panik C sınırını hiçbir zaman geçmez.
  - Yakalanan panik özel bir hata koduna çevrilir.
  - Motor örneği "zehirli" işaretlenir. Sonraki her çağrı, motor yeniden kurulana kadar hata döner.
  - Kodların listesi, son hata bilgisinin nasıl alınacağı ve iş parçacığı kuralları K3 §5a'dadır.
- Yayın profilinde `panic = "abort"` mı `"unwind"` mı seçileceği K23'e bağlıdır (§10, soru 6).

## 9. Test ve denetim

| Ne | Nerede | Not |
|---|---|---|
| Birim testleri | Her crate'in `src/` (iç) ve `tests/` (dış API) klasörleri | Dış dünya gerekmez: bellek içi VFS, sahte platform |
| Dinamik bileşen testleri | `rowl-scene/tests/dynamic.rs` | Ekleme, okuma, değiştirme, değişiklik takibi, drop; Miri denenir |
| Sözleşme testleri | `rowl-runtime/tests/` | Aşağıdaki liste |
| Katman denetimi | `cargo xtask check-layers` (§2.3), CI'de her `rowl2/**` PR'ında | Kırılırsa birleştirme olmaz |
| Dış bağımlılık | `deny.toml` | Lisans, yasaklı crate, çift sürüm |
| Ölçüm | `rowl2/benches/` (criterion), crate başına dosya | Eşikler `butceler.md`'de. `spikes/ecs/` görevleri buraya taşınır; bevy_ecs yükseltmesinde yeniden koşulur (ADR 0002) |
| Fuzz | `rowl2/fuzz/` | Sahne, kayıt, paket okuyucuları |
| Altın testler | `rowl2/tests/golden/` | `rowl-convert` |
| Başsız uçtan uca | `rowl-storybot` | Çizim ve ses olmadan. Gerçek pencere kabulü sayılmaz (ilke 7) |

**Sözleşme testleri:**
- **Yerleşik = mod:** `rowl.sprite` ile aynı şemaya sahip bir test içerik modu kaydedilir. Sorgu, değişiklik takibi, kayıt ve geri yükleme ikisinde aynı sonucu verir.
- **Ad alanı:** Bir mod `rowl.*` kaydetmeye çalışırsa dondurma reddeder.
- **Sıra:** Aynı modül listesi her koşuda aynı sistem sırasını verir.
- **Olay:** Aynı girdi aynı `seq` dizisini verir; görünürlük kuralı (§6.4) tutar.
- **Sızma:** `rowl-scene` genel API'sinde bevy türü yoktur (kural 2.3-6).

## 10. Açık sorular

| # | Soru | Öneri | Kim / hangi K |
|---|---|---|---|
| 1 | `rowl-module` ve `rowl-frame` yeni crate'leri eklensin mi? | ✅ **Evet (Chaple, 2026-12-05).** `kod-duzeni.md` §3 ve `layers.toml` güncellenir | Chaple, K31 |
| 2 | Katman 1'de `rowl-story` → `rowl-save` sırası | ✅ **Evet (Chaple, 2026-12-05):** `rowl-save` `rowl-story`'yi kullanır | Chaple, K31 |
| 3 | Şemaya "geçici" (kayda ve dosyaya girmeyen) bileşen işareti | `transient: true` alanı | K1 |
| 4 | Paralel zamanlayıcı, `Send` olmayan kaynaklar, async varlık yükleme, askıya alma | Bu belgedeki `Access` bildirimi temel alınır | K19 |
| 5 | Editör olay köprüsünün biçimi, taşma politikası, hata kodları | Düşen olay sayısı mutlaka bildirilir | K3 §5a, K23 |
| 6 | Yayın profilinde `panic = abort` mı `unwind` mu | Aynı süreçse `unwind` + C ABI'de yakalama | K23, K3 |
| 7 | Betik modu başka modlara betik API'si açabilir mi; eklentilerin aşama izinleri; bilinçli üzerine yazma | — | K33 |
| 8 | Mod başına ayrı Luau ortamı mı, ayrı VM mi | — | K33, K34 (ADR 0007) |
| 9 | Editörde sıcak yeniden yükleme: defter ve dünya yeniden kurulurken durum nasıl korunur | Kayıt biçimiyle anlık görüntü alıp yeniden yükleme | K32 eki, K19, K33 |
| 10 | Glif atlasının sahibi `rowl-text` mi `rowl-render` mı | `rowl-text` bitmap üretir, `rowl-render` yükler | K4, K5 |
| 11 | Yerel (Rust dinamik kütüphane) mod yolunun kapalı olduğu onaylansın | ✅ **Kapalı (Chaple, 2026-12-05)** | Chaple, K33 |
| 12 | Olay adlarında ad alanı: kayıtta `rowl.scene.enter` mi, katalogdaki `scene.enter` mi | Kayıtta tam ad; telemetri kataloğu buna göre güncellenir | K11 |
| 13 | `rowl-wasm` crate'inin adı ve yeri | Katman 2, Faz 5 | K8 |
| 14 | Oyuncu analitiği olaylarının ayrı kanalı | — | K38 |
| 15 | Miri bevy_ecs ile dinamik modül testlerinde çalışıyor mu | Faz 1'in ilk adımlarında denenir | Uygulama; sonuç ADR 0002'ye eklenir |

## 11. İlk uygulama sırası (Faz 1)

Her adım ayrı, küçük bir PR'dır ve CI'dan geçer.

1. **İskelet:** `rowl2/Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `layers.toml`. Crate'ler boş olarak açılır.
2. **Katman denetimi:** `xtask check-layers`, önce kural 1–5, 7 ve 9. CI işi `rowl2/**` yoluna bağlanır.
3. **`rowl-util`:** UUID, `ShortId`, hata kodu ve ciddiyet.
4. **`rowl-telemetry`:** En küçük JSONL `Sink`'i ve halka tampon (K11 denemesiyle uyumlu).
5. **`rowl-schema`:** Şema ayrıştırma, şema defteri, `ComponentTypeId`, `Field<T>`, `Value`.
6. **`rowl-scene`:** `EntityId`, `Scene`, `dynamic.rs` (tek unsafe modül) ve testleri. Miri denenir. Kural 6 (bevy sızması) ve kural 8 (bileşen adı) denetime eklenir.
7. **`rowl-module`:** `Module`, `Registrar`, dondurma denetimleri, olay yolu. Tek iş parçacığında çalışır.
8. **`rowl-runtime`:** Sıralı aşama çalıştırıcı, `RuntimeBuilder`, başsız koşu. Telemetri köprüsü (`EventSink`) burada takılır.
9. **İlk yerleşik modül, `rowl-story`:** `rowl.dialogue`, `rowl.choice` ve `rowl.set_variables` şemaları. `scene.enter`, `story.line_shown` ve `story.choice_made` olayları. `ConditionEval` trait'i, testte sahte uygulamayla.
10. **Sözleşme testleri (§9):** İlk sürüm "yerleşik = mod" testidir.
11. **Ölçüm:** `spikes/ecs/` görevleri `rowl2/benches/` altına taşınır; sahne değişimi ölçümü runtime üzerinden yapılır.
12. **Sonra, her biri kendi modülüyle:** `rowl-script` (`ConditionEval` uygulaması), `rowl-l10n`, `rowl-text` + `rowl-frame`, `rowl-render`, `rowl-ui`, `rowl-audio`. `rowl-ffi`, K3 kesinleşince gelir.
