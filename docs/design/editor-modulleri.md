# Editör modülleri ve sınırları (K10)

- **Durum:** Kabul edildi (Chaple, 2026-12-06).
- **Tarih:** 2026-12-06
- **Dayandığı kararlar:**
  - K31 (`docs/design/kod-duzeni.md` §3a): `rowl2/editor/` .NET 10 çözümü (`Bridge` / `Core` / `UI` / `Desktop` / `Android` / `iOS`), C# katman kuralı, `cargo xtask check-layers`.
  - K32 (`docs/design/motor-modulleri.md`): motor modül sınırları, `rowl-schema` ve `rowl-ffi` sınırı.
  - K3 + K23 (`docs/adr/0003-kopru-ve-surec.md`): `csbindgen` köprüsü, aynı süreç (FFI), hata/panik/iş parçacığı sözleşmesi.
  - K41 (`docs/adr/0006-editor-arayuz-dili.md`): Avalonia 12, masaüstünde AvaloniaEdit, Android'de yerel `EditText`.
  - K24 (`docs/adr/0008-sahne-gomme.md`): tek `ISceneView` arayüzü (Android'de `native`, masaüstünde `copy`).
  - K9 (pencere yerleştirme), K12 (her cihazda editör), K27 (eski görünüm temel alınır), K28 (editör eklentileri), K36 (editör çekirdeği), K43 (görsel betik), K45 (yapay zekâ yardımcısı + MCP).
- **Kural:** Motor Rust ile yazılır; editör C# / .NET 10 + Avalonia 12'dir ve motorla yalnız `Rowl.Bridge` (`rowl-ffi`) üzerinden konuşur.

## 1. Amaç ve kapsam

Eski editördeki katman karışmasını ve dev merkez sınıf yapısını tekrarlamamak için editör sınırları belgeye değil, derleyiciye, `.csproj` referanslarına ve CI denetimlerine bağlanır. Bu belge `rowl2/editor/` yapısındaki modül sınırlarını tanımlar.

**K10 şunları kesinleştirir:**
- Eski editörden çıkarılan somut sorunları ve kanıtlarını.
- Yeni editördeki katmanları, projeleri ve mantıksal modülleri (köprü, çekirdek, paneller, kabuk, platformlar).
- `Rowl.Editor.Core` sınıf kitaplığının ViewModel/UI/Avalonia bağımlılıklarından nasıl yalıtılacağını ve bunun nasıl denetleneceğini.
- K9 ("her panel eşit") ve K28 (eklenti panelleri) için tek panel kayıt defterini ve K12 telefon davranışını.
- Modüller arası iletişim kurallarını: komut sistemi (K36), olay/abonelik ve seçim servisi.
- Eski editörden (K27 görünümü korunarak) hangi parçaların taşınacağını, hangilerinin yeniden yazılacağını.

**K10 şunları başka kararlara bırakır:**

| Konu | Karar yeri |
|---|---|
| `Dock.Avalonia` yerleşim ayrıntıları, ölçümleri ve NativeAOT uyumu | K9 |
| Telefon/tablet yerleşim taslakları, mobil sade kip akışı | K12 |
| Eklenti yükleme mekanizması (`AssemblyLoadContext` / ReadyToRun) ve izinleri | K28 |
| Kalıcı geçmiş deposu (`.rowl/history/`), deneme dalı, Oyna modu süreci | K36, K23, K28 |
| Görsel blok betiğin Luau üretimi ve arayüzü | K43 |
| Yapay zekâ sağlayıcı bağlayıcıları ve MCP sunucusunun ayrıntılı protokolü | K45 |
| C ABI işlev listesi, `BridgeException` ve geri çağrı yarışı | K3 (§5a) |

## 2. Eski editörün sorunları

`editor/` altındaki mevcut C# kod tabanı üzerinde yapılan doğrulamada aşağıdaki yapısal sorunlar saptandı:

- **Tek proje, derleme zamanı sınırı yok:** Bütün kod `editor/RowlEngine.Editor.csproj` içinde derlenir. Köprü (`Src/Native/`), iş mantığı (`Services/`), ViewModel'ler (`ViewModels/`), arayüz (`Views/`) ve platform kodu aynı derlemededir; derleyici ters bağımlılığı engelleyemez.
- **Boyut ve yığılma:** `editor/` altında test dışı 291 `.cs` dosyasında **61.623 satır** (~61,6 bin satır) ürün kodu vardır (`editor/Tests/` içindeki 176 dosya ve 33.499 satırla toplam 467 dosya, 95.122 satır).
- **Dev merkez sınıf ("tanrı nesne"):** `editor/ViewModels/MainWindowViewModel.cs` tek başına **2.828 satırdır** (`MainWindowViewModel.NodeLibrary.cs` 61, `.Operations.cs` 50 ve `.Recovery.cs` 67 satırla toplam **3.006 satır**). Aynı sınıf `using Avalonia;` taşır; düğüm grafiği, derleme, oynatma, bileşen düzenleme ve kurtarma mantığı buraya yığılmıştır.
- **Ters katman bağımlılığı (Servis → ViewModel / Avalonia):** `editor/Services/` altındaki **131 `.cs` dosyasının** (26.705 satır):
  - **45'i** doğrudan `using RowlEngine.Editor.ViewModels;` kullanır (ör. `editor/Services/EditorSelectionCoordinator.cs`, `editor/Services/EditorWorkspaceLayoutService.cs`, `editor/Services/EditorBatchOperationService.cs`, `editor/Services/EditorPlayModeCoordinator.cs`).
  - **1 ek dosya** (`editor/Services/EditorHighContrast.cs`) tam adla `ViewModels.SettingsViewModel.ApplyPaletteOnly` çağırır (toplam **46** servis ViewModel katmanına dokunur; önceki 45 sayımındaki fark bu tam ad çağrısıdır).
  - **23'ü** yorum dışı kodda doğrudan `Avalonia` türlerine bağlanır (`EditorSelectionCoordinator.cs` içinde `Avalonia.Rect`/`Point`, `EditorHighContrast.cs` içinde `Dispatcher` vb.).
- **Doğrudan ViewModel → ViewModel ve statik bağlar:** Alt panel ViewModel'leri (`InspectorViewModel`, `HierarchyViewModel`, `NodeGraphViewModel`, `LivePreviewViewModel`, `LuaEditorViewModel`, `SearchViewModel`, `SaveSlotsViewModel`, `BacklogViewModel`, `ProjectIssuesViewModel`, `InspectorSceneViewModel`) kurucuda doğrudan `MainWindowViewModel` alır, `PropertyChanged` dinler ya da `MainWindowViewModel.AssetsPath` / `ProjectRoot` statik alanlarını okur.
- **Yalnız bellekte ve parçalı geri alma:** `editor/Services/UndoRedoService.cs` içinde geçmiş `MaxHistory = 50` adımla sınırlıdır ve yalnız bellekte (`_undoStack` / `_redoStack`) tutulur; editör kapanınca silinir. Kod tabanında **20** elle yazılmış `IUndoAction` sınıfı vardır (önceki 19 sayımına göre 1 fazla):
  - 14'ü `editor/Services/UndoRedoService.cs` içinde,
  - 2'si `editor/Services/EditorBatchOperationService.cs` içinde,
  - 1'i `editor/Services/StoryGraphDragSession.cs` içinde,
  - 1'i `editor/Services/Inspector/InspectorEditUndoRecorder.cs` içinde,
  - 1'i `editor/Services/Scripting/ScriptPathChangeAction.cs` içinde,
  - 1'i `editor/ViewModels/Inspector/InspectorSceneViewModel.cs` içinde (`BulkStringAction<T>`).
  Ayrıca Denetçi değişiklikleri görsel ağaç olaylarıyla (`InspectorEditUndoRecorder`) sonradan yakalanmaya çalışılır; komut katmanı eksiktir.
- **Eşit olmayan paneller:** `editor/Services/Workspace/PanelIds.cs` ve `editor/Services/Workspace/EditorWorkspaceState.cs` içinde alt şerit (`PanelIds.Bottom`) tek yaprak olarak sabit beş sekmeyi (Varlıklar, Günlük, Backlog, Kayıt Slotları, Sorunlar) koda gömer; diğer panellerle eşit şekilde ayrılıp birleşemez.
- **Elle yazılmış bileşen listesi:** `editor/ViewModels/Components/ComponentRegistry.cs` içinde 10 bileşen türü tek tek elle eşlenir; her yeni bileşen için yeni ViewModel ve kayıt satırı gerekir.

## 3. Yeni editörün modülleri

Temel çözüm düzeni `docs/design/kod-duzeni.md` §3a'daki ağaçtır. Motorun C# karşılığı olmayan iş yükü Rust tarafındaki `rowl-editor-core` ve `rowl-ffi` (`kod-duzeni.md` §3) içinde kalır; C# tarafı katmanlara ayrılmış derlemeler ve bunların içindeki bağımsız modüller olarak kurulur.

### 3.1 Derleme katmanları (`.NET` projeleri ve Rust köprü ucu)

| Katman | Proje / Crate | Sorumluluk (tek satır) | Bağımlı olabileceği katmanlar | Yasak |
|---|---|---|---|---|
| 0 (Rust) | `rowl-editor-core` → `rowl-ffi` | Sahne mutasyon komutları, şema/denetçi verisi, sahne görüntüsü motor yarısı, `extern "C"` ABI | Rust katman 0–3 (`kod-duzeni.md` §4) | C# / UI bilgisi |
| 1 | `Rowl.Bridge` | Üretilen `csbindgen` (`NativeMethods.g.cs`) + güvenli sarmalayıcı (`BridgeException`, tutamaklar, tampon büyütme, `[UnmanagedCallersOnly]`) | Yalnız .NET BCL | `Core`, `UI`, Avalonia |
| 2 | `Rowl.Editor.Core` | Proje modeli, komut sistemi (K36), olay yolu, seçim servisi, panel kayıt defteri, servisler ve panel ViewModel'leri | `Rowl.Bridge`, izinli saf .NET paketleri (`CommunityToolkit.Mvvm` vb.) | **Avalonia, Dock, UI, platform projeleri** |
| 3 | `Rowl.Editor.UI` | Avalonia 12 kabuğu, Dock yerleşimi (K9), tema (K27), panel görünümleri, `ISceneView` + `CopySceneView` (K24) | `Rowl.Editor.Core`, `Rowl.Bridge`, Avalonia + Dock | Platforma özgü API'ler (`SurfaceView`, `AvaloniaEdit` vb.) |
| 4 | `Rowl.Editor.Desktop` | Masaüstü giriş noktası; uzun metin `AvaloniaEdit` (ADR 0006), masaüstü dosya/pencere bağlayıcıları | `Rowl.Editor.UI`, `Rowl.Editor.Core`, `Rowl.Bridge` | Diğer platform projeleri |
| 4 | `Rowl.Editor.Android` | Android giriş noktası; `NativeSceneView` (`SurfaceView` + zfix, ADR 0008), yerel `EditText` (ADR 0006), Android SAF (K38) | `Rowl.Editor.UI`, `Rowl.Editor.Core`, `Rowl.Bridge` | Diğer platform projeleri |
| 4 | `Rowl.Editor.iOS` (Faz 4) | iOS giriş noktası; `CAMetalLayer` sahne görünümü, yerel metin bağlayıcısı | `Rowl.Editor.UI`, `Rowl.Editor.Core`, `Rowl.Bridge` | Diğer platform projeleri |

**Notlar:**
- `Rowl.Editor.Core` içinde servisler ve ViewModel'ler ayrı alt ad alanlarında (`Services`, `Commands`, `Panels`, `ViewModels`) durur; alt kuralla **servisler ViewModel'lere bağımlı olamaz** (§4).
- İleride K28 eklentileri haricî `.dll` olarak yüklendiğinde yalnız `Rowl.Editor.Core` (ve görsel panel gerekiyorsa `Rowl.Editor.UI` sözleşme arayüzleri) üzerinden bağlanır.

### 3.2 Editör modülleri (kabuk, çekirdek ve paneller)

`Core` içindeki çekirdek servisler, kabuk ve her panel modülü tek sorumluluk taşır. Her panelin mantık/ViewModel kısmı `Core`'da (veya K28 ile ayrı eklenti derlemesinde), Avalonia görünümü `UI`'da yaşar; paneller birbirine doğrudan bağlanmaz.

| Modül | Katman | Sorumluluk | Bağımlı olabileceği modüller |
|---|---|---|---|
| **Bridge** (`Rowl.Bridge`) | 1 | FFI çağrıları, hata kodu → `BridgeException`, bellek/tampon yönetimi, motor olay aboneliği | Yok |
| **Editör Çekirdeği** (`Core` servisleri) | 2 | Proje yaşam döngüsü, komut yolu (`ICommandBus`, K36), kalıcı geçmiş istemcisi, olay yolu (`IEventBus`), seçim servisi (`ISelectionService`), şema önbelleği, linter, genel arama, yerelleştirme dizgileri, panel kayıt defteri (`IPanelRegistry`) | `Bridge` |
| **Kabuk ve Yerleşim** (K9, K12, K27) | 2 + 3 | Ana pencere, üst menü/araç çubuğu, kısayollar, isimli yerleşimler ("Yazma", "Test"), `Dock.Avalonia` kutuları, telefon/tablet uyarlanır yerleşimi (K12), tema ve ölçek | `Core` (kayıt defteri, komut, olay) |
| **Sahne Görünümü** (K24) | 2 + 3 (+4) | `ISceneView` üzerinden motor karesini gösterir, gizmo/seçim/sürükleme girdisini komuta çevirir; "yalnız değişince çiz" tetiklemesi | `Core` (komut, seçim, olay) |
| **Hiyerarşi** | 2 + 3 | Seçili sahnenin nesne ve bileşen ağacını gösterir, sıralar, ekle/sil/kapat komutlarını yollar | `Core` (proje/sahne sorgusu, komut, seçim) |
| **Denetçi** (K1, K32) | 2 + 3 | `rowl-schema` şemalarından dinamik alan kartları kurar; satır içi doğrulama gösterir; alan düzenlemeyi tek tip komutla yollar | `Core` (şema, komut, seçim, doğrulama) |
| **Hikâye Grafiği** | 2 + 3 | Düğüm tuvali, sanallaştırma, mini harita, gruplar, alt graflar ve kablo bağlantıları | `Core` (komut, seçim, olay) |
| **Varlıklar** (K14) | 2 + 3 | Proje ve mod varlık klasörleri taraması, içe aktarma akışı, sürükle-bırak kimlik eşlemesi | `Core` (komut, seçim, varlık servisi) |
| **Konsol / Çıktı Günlüğü** | 2 + 3 | Motor olayları (`error`, `warn`, `script.error`), editör bildirimleri ve K11 telemetri süzgeci | `Core` (olay yolu, günlüğe yazma) |
| **Sorunlar** (K36) | 2 + 3 | Proje denetleyicisi (linter) bulgularını listeler; tıklanınca seçim + odak olayı yayınlar | `Core` (denetçi servisi, seçim, olay) |
| **Yerelleştirme / Çeviri Masası** (K18) | 2 + 3 | Katalog karşılaştırma, `source_hash` bayatlık denetimi, CSV/JSON alışverişi, sahte yerel ayar | `Core` (çeviri servisleri, komut) |
| **Genel Arama** (K36) | 2 + 3 | Önekli sorgu (`speaker:`, `tag:`, `asset:`…), dizin tarama ve sonuca odaklama | `Core` (arama dizini, seçim, olay) |
| **Geçmiş Zaman Çizelgesi** (K36 §5b) | 2 + 3 | `.rowl/history/` otomatik/isimli noktaları, fark önizlemesi, geri dönüş ve deneme dalı yönetimi | `Core` (geçmiş servisi, komut) |
| **Betik ve Blok Editörü** (K7, K43) | 2 + 3 (+4) | Luau dosyası düzenleme (`AvaloniaEdit` / `EditText` arayüzü üzerinden) ve görsel blok betik düzenleyici | `Core` (komut, seçim, olay) |
| **Oyna ve Hata Ayıklayıcı** (K36 §5b) | 2 + 3 | Başlat/duraklat/adım/geri sar, düğüm kesme noktaları, değişken izleme ve test profili | `Core` (komut, olay, motor oturumu) |
| **Yapay Zekâ Yardımcısı** (K45) | 2 + 3 | Sağlayıcı arayüzü (OpenAI/Gemini/Claude/Ollama), kullanıcı onaylı bağlam ve komut sistemi üzerinden düzenleme; MCP kapısı | `Core` (komut, seçim, okuma servisleri, güvenli depo arayüzü) |
| **Platform Bağlayıcıları** | 4 | `ITextEditorHost`, `ISceneView`, `IFilePickerService`, `ISecureStorage` gibi arayüzlerin Desktop/Android/iOS karşılıkları | `UI`, `Core`, `Bridge` |

### 3.3 Rust çekirdeğiyle sınır (`rowl-editor-core` ↔ `Rowl.Editor.Core`)

- **Rust (`rowl-editor-core` + `rowl-ffi`):** Sahnenin gerçek tek sahibi, bileşen şeması doğrulaması, sahne düzenleme mutasyonları, `.rowl/history/` içerik adresli geçmiş deposu (Faz 3/K36), linter'ın motor kuralları ve `ISceneView` kare üretimi.
- **C# (`Rowl.Editor.Core`):** Editör oturumu, pencere/panel durumu, çoklu seçim ve gezinme, arama dizini, çeviri masası iş akışı, komut kuyruğu yönetimi ve ViewModel'ler.
- Ağır veri (sahne kareleri, büyük metin/varlık ağacı) her karede C#'a kopyalanmaz; yalnızca görünen alanlar ve olaylar `Rowl.Bridge` üzerinden geçer.

## 4. Katman kuralı ve denetimi

Katman sınırları belgeyle değil, derleme ve otomatik testlerle korunur.

**Katman kuralları:**
1. **`Rowl.Editor.Core` hiçbir UI çatısına bağımlı olamaz:** `Core` içinde `Avalonia`, `Dock.Avalonia`, `Window`, `Control`, `Dispatcher` veya `AvaloniaEdit` başvurusu bulunamaz.
2. **Servisler ViewModel'lere bağımlı olamaz:** `Core.Services`, `Core.Commands` ve `Core.Models` ad alanları `Core.ViewModels` içindeki hiçbir türü kullanamaz (eski editördeki 45/46 ters bağımlılığın önlenmesi).
3. **Paneller birbirini tanımaz:** Bir panelin ViewModel'i başka bir panelin ViewModel'ini kurucuda alamaz, doğrudan metodunu çağıramaz ve `MainWindowViewModel` benzeri tek dev sınıfa bağlanamaz.
4. **Kabuk içerik bilmez:** Kabuk (`Shell` / `Dock`) panelleri somut sınıflarıyla değil, yalnız `IPanelRegistry` ve panel arayüzleriyle yönetir.
5. **Platform kodu giriş noktalarında kalır:** `#if ANDROID`, `SurfaceView`, `EditText`, `CAMetalLayer`, `AvaloniaEdit` yalnız katman 4 (`Desktop`, `Android`, `iOS`) projelerinde yer alır; `Core` ve `UI` bunları soyut arayüzlerle kullanır.
6. **Köprü sözleşmesi:** `Rowl.Bridge` dışında `[LibraryImport]` / `[DllImport]` / `NativeMethods` çağrısı yapılamaz.

**Nasıl denetlenir:**
- **Derleme zamanı `.csproj` sınırları:** Tek yönlü `ProjectReference` zinciri (`Platform` → `UI` → `Core` → `Bridge`). `Core` içinde UI türü kullanmak derleme hatasıdır.
- **`cargo xtask check-layers` (`kod-duzeni.md` §3a):**
  - `rowl2/editor/src/*/*.csproj` dosyalarındaki `ProjectReference` ve `PackageReference` girişlerini doğrular (`Rowl.Editor.Core.csproj` içinde `Avalonia*`, `Dock*` varsa CI kırılır; `Rowl.Bridge.csproj` içinde proje referansı varsa CI kırılır).
  - Kaynak taramasıyla `Rowl.Editor.Core` içinde `using Avalonia` ve `Rowl.Bridge` dışında `DllImport`/`LibraryImport` kullanımını engeller.
- **Mimari birim testleri (`Rowl.Editor.Core.Tests`):** Yansıma (reflection) testi ile derlenmiş `Rowl.Editor.Core.dll` üzerinde şunları doğrular:
  - `*.Services.*` ve `*.Commands.*` ad alanlarındaki hiçbir tipin alan, parametre veya dönüş türü `*.ViewModels.*` içermez.
  - Bir panel ViewModel'i başka bir panel ViewModel'ine doğrudan referans tutmaz.
- **ABI senkron denetimi (`kod-duzeni.md` §3a):** CI `rowl-ffi` üzerinden `NativeMethods.g.cs` dosyasını yeniden üretip `git diff --exit-code` ile C#–Rust sözleşmesinin kopmadığını doğrular.

## 5. Panel kaydı (K9, K12, K28)

K9 kararı uyarınca **"her panel eşit, her kutu sekme grubudur"**. Eski editördeki alt şerit (`PanelIds.Bottom`) ile yan/merkez paneller arasındaki ayrım kaldırılır.

**Tek kayıt ilkesi:**
- Yerleşik paneller (`Hierarchy`, `Inspector`, `SceneView`, `StoryGraph`, `Assets`, `Console`, `Issues`, `Localization`, `Search`, `History`, `Debugger`, `AiAssistant`) ve K28 eklenti panelleri **aynı `IPanelRegistry` kaydından** gelir.
- Kayıtlı her panel:
  - Herhangi bir sekme grubuna bırakılabilir veya ayrılabilir.
  - Kenara sürüklenerek kutuyu bölebilir.
  - Masaüstünde ayrı pencereye (ikinci monitöre) çıkarılabilir.
  - Kapatılıp açılabilir ve isimli yerleşimlere (`"Yazma"`, `"Test"` vb.) kaydedilebilir.

**Panel tanımlayıcı sözleşmesi:**
- ViewModel üretimi `Core`'da (`IPanelDescriptor`), görsel `Control` eşlemesi `UI`'da (`IPanelViewRegistry`) durur; böylece `Core` Avalonia'ya bağımlı olmadan tüm panel kayıtlarını tutar.

```csharp
// TASLAK — Rowl.Editor.Core içinde
public interface IPanelDescriptor
{
    string Id { get; }                // Kararlı kimlik: "rowl.hierarchy", "yazar.mod.panel"
    string TitleKey { get; }          // Çeviri anahtarı (veya eklenti başlığı)
    string IconKey { get; }
    PanelCategory Category { get; }   // Document | Tool | Utility
    DockZone DefaultZone { get; }     // Center | Left | Right | Bottom
    bool CanClose { get; }
    bool AllowMultiple { get; }       // Örn. birden çok Sahne Görünümü (ADR 0008)
    PhonePanelBehavior PhoneBehavior { get; } // K12; iş 101'de kaldırıldı: telefonda her panel ekranı kaplar
    IPanelViewModel CreateViewModel(IEditorServices services);
}

public enum PhonePanelBehavior
{
    PrimaryTab,        // Telefonda ana sekme çubuğunda gösterilir (ör. Sahne, Graf)
    BottomSheet,       // Alttan açılan sayfa olarak açılır (ör. Denetçi)
    ModeOnly,          // Yalnız ilgili çalışma kipinde görünür
    DesktopTabletOnly  // Telefon sade kipinde gizlenir (Karar 3)
}
```

- **Çalışma zamanı görünüm eşlemesi (`Rowl.Editor.UI`):** `IPanelViewRegistry`, `panel.Id` veya `ViewModel` tipini Avalonia `Control` üreticisine bağlar. Eklenti panelleri (K28) kendi `IPanelDescriptor` ve görünüm şablonunu aynı kayıt noktasına yazar.
- **ADR 0008 kısıtı:** `NativeSceneView` kullanan Sahne Görünümü paneli Android'de kaydırılan bir listenin içine gömülmez; kabuk bu kuralı panel yerleşiminde korur.

## 6. Modüller arası iletişim (K36, K45)

Paneller arasında doğrudan `ViewModel → ViewModel` çağrısı, paylaşılan `MainWindowViewModel` alanı veya statik tekil (`UndoRedoService.Instance`) kullanımı yasaktır. İletişim yalnız `Core`'daki üç sözleşme üzerinden yürür:

### 6.1 Komut sistemi (`ICommandBus`, K36)

- **Tek yazma kapısı:** Projeyi veya sahneyi değiştiren her işlem (alan düzenleme, düğüm ekleme/taşıma/silme, bileşen ekleme, varlık bağlama, yapay zekâ/MCP müdahalesi) `IEditorCommand` olarak `ICommandBus.DispatchAsync(...)` ile gönderilir.
- **Eski 20 `IUndoAction` sınıfının sonu:** Eski editördeki gibi her işlem için ayrı elle `Undo()`/`Redo()` sınıfı yazılmaz; mutasyonlar `rowl-editor-core` ve şema tabanlı komut tipleriyle (ör. `SetFieldCommand`, `GraphEditCommand`, `CompositeCommand`) yürütülür.
- **Kazanımlar:**
  - Her komut atomik olarak diske yazılır ("kaydedilmemiş değişiklik" durumu kalmaz, K36 §5b).
  - Her komut kalıcı geçmişe (`.rowl/history/`) kaydedilir; kapatıp açınca geri alma yığını sürer.
  - Dış ajanlar (MCP sunucusu, K45) ve yapay zekâ yardımcısı doğrudan model nesnelerine yazmaz, aynı komut yolundan geçer; böylece ajan değişiklikleri öncesinde otomatik kayıt noktası açılır ve her adımı geri alınabilir.
  - Her komut telemetriye (K11) olay olarak akar.

### 6.2 Olay ve abonelik yolu (`IEventBus`)

- **Durum değişimi bildirimi:** Komutlar tamamlandığında veya motor `Rowl.Bridge` üzerinden olay (`scene.enter`, `story.line_shown`, `error`, `script.error`, K32 §6.2) ilettiğinde `IEventBus` yayın yapar.
- **Örnek akışlar:**
  - `ProjectLintCompleted` → Sorunlar paneli listeyi günceller, Kabuk hata sayısını gösterir.
  - `NodeFocusRequested` (Arama, Sorunlar veya Hata Ayıklayıcı'dan) → Hikâye Grafiği odaklanır, Sahne Görünümü ilgili sahneye geçer.
  - `HistoryRestored` → Açık tüm paneller güncel model anlık görüntüsünü yeniler.
- **Ömür kuralı:** Her panel `IPanelViewModel` kapandığında aboneliklerini `IDisposable` üzerinden temizler; sızıntı kalmaz.

### 6.3 Seçim servisi (`ISelectionService`)

- **Ortak bağlam:** Hiyerarşi, Hikâye Grafiği, Sahne Görünümü, Denetçi ve Varlıklar arasındaki bağ doğrudan değil `ISelectionService` üzerinden kurulur.
- **Durum:** Aktif sahne, seçili düğümler, seçili nesne/bileşen kimlikleri ve seçili varlık yolu burada tutulur (yalnız saf kimlikler ve veri türleri; `Avalonia.Rect` veya `Control` yok).
- **Akış:** Kullanıcı Hiyerarşi'de bir nesneyi seçer → `ISelectionService.SelectObjects(...)` çağrılır → `SelectionChanged` olayı yayınlanır → Denetçi şemaya göre kartları kurar, Sahne Görünümü gizmo'yu o nesneye taşır.

## 7. Eski editörden geçiş (K27, K30)

K27 kararı gereği yeni editör, **eski editörün bugünkü görünümünü** (sade arayüz, Hiyerarşi, düğüm Denetçisi, TR/EN; `main` dalı) temel alır. Eski `editor/` bakım modunda kalır; kod `rowl2/editor/` altına katman kurallarına göre taşınır ya da yeniden yazılır.

| Eski parça (`editor/`) | Karar | Hedef (`rowl2/editor/`) ve gerekçe |
|---|---|---|
| `Assets/locales/editor.{en,tr}.json`, `Services/Strings/EditorStrings.cs` | **Taşınır (uyarlanarak)** | `Core` (katalog + biçimlendirme) ve `UI` (`{l:T}` işaretlemesi). Mevcut ~1274 anahtar korunur; K18 Fluent değerlendirmesiyle genişler |
| `Styles/ThemeStyles.axaml`, renk/ölçek sabitleri, `EditorUiScale` | **Taşınır** | `UI` tema ve kaynak sözlükleri; K27 görsel dili korunur. `EditorHighContrast`'taki `ViewModels` ve `Dispatcher` bağı temizlenir |
| `Services/Search/*` | **Taşınır (temizlenerek)** | `Core.Search`; sorgu ayrıştırıcısı ve önek kuralları Avalonia/ViewModel bağımsızdır |
| `Services/Localization/*` (`SourceCatalogSyncService`, `TranslationExchangeService`, `PseudoLocaleGenerator`, `TranslationStatusService`) | **Taşınır (temizlenerek)** | `Core.Localization`; `source_hash` bayatlık denetimi ve CSV/JSON alışverişi saf C# olarak taşınır |
| `Services/CanvasSpatialIndex.cs`, `Controls/MinimapProjection.cs`, `Services/EditorShortcutCatalog.cs` | **Taşınır** | Sırasıyla `Core`/`UI` graf ve kısayol katalogu. Kısayol çalıştırma doğrudan komut yoluna bağlanır |
| `Services/ProjectLintService.cs` kuralları | **Bölünür / uyarlanır** | Sahne/varlık/erişilebilirlik kuralları Rust'a (`rowl-storybot` / şema denetimi) iner; editöre özgü kurallar `Core`'da kalır |
| `Services/Workspace/*` | **Kavram taşınır, kod yeniden yazılır** | İsimli yerleşim fikirleri ve panel kimlikleri `Dock.Avalonia` üzerine yeniden kurulur (K9) |
| `Src/Native/*` (`EngineHost.cs`, `NativeBridge.cs`, …) | **Yeniden yazılır** | Yerini `csbindgen` üretimli `Rowl.Bridge` ve Rust `rowl-editor-core` + `rowl-ffi` alır (K3, ADR 0003) |
| `ViewModels/MainWindowViewModel*.cs` (3.006 satır) | **Atılır / parçalanır** | Kabuk, `ISelectionService`, `ICommandBus` ve panel ViewModel'lerine dağıtılır |
| `Services/UndoRedoService.cs` + 20 `IUndoAction` | **Yeniden yazılır** | Kalıcı geçmiş (`.rowl/history/`) ve genel komut sistemi (K36) |
| `ViewModels/Components/*`, `ComponentRegistry.cs` | **Yeniden yazılır** | `rowl-schema` şemalarından dinamik üretilen Denetçi (K1, K32) |
| `Views/EnginePreviewControl`, `LivePreviewControl` gömme kısmı | **Yeniden yazılır** | `ISceneView` (`CopySceneView` + Android `NativeSceneView`, ADR 0008) |
| Ters bağımlı 45 (46) servis (`EditorSelectionCoordinator`, `EditorBatchOperationService`, `EditorPlayModeCoordinator`…) | **Yeniden yazılır / temizlenir** | `Core.Services` içinde `ViewModels` ve `Avalonia` referansı olmadan kurulur |
| `Views/Panels/*` (XAML düzenleri ve görsel yerleşim) | **Yeniden yazılır (K27 görünümüyle)** | `Rowl.Editor.UI` altında Avalonia 12 + telefon uyarlaması (K12) ile; görsel görünüm eski editörü izler |

## 8. Test ve denetim

`docs/design/kod-duzeni.md` §3a düzeninde üç ayrı test projesi ve otomatik betikler çalışır:

| Test / Denetim | Yer | Kapsam |
|---|---|---|
| **Köprü sözleşme testleri** | `tests/Rowl.Bridge.Tests/` | Hata kodları (`BridgeException`), panik sonrası kapanma, `BufferTooSmall` büyütme, `[UnmanagedCallersOnly]` geri çağrılar |
| **Çekirdek ve mimari testleri** | `tests/Rowl.Editor.Core.Tests/` | Avalonia'sız hızlı birim testleri: komut/geri alma, seçim servisi, panel kaydı, arama, linter, çeviri; **ek olarak yansıma (reflection) katman testleri** (§4) |
| **Arayüz testleri** | `tests/Rowl.Editor.UITests/` | `Avalonia.Headless` ile panel kaydı bağlama, Dock yerleşim kaydet/yükle, Denetçi kart üretimi, kısayol ve odak sırası |
| **Katman ve ABI CI kapısı** | `cargo xtask check-layers` + CI | `.csproj` referans/paket denetimi, `Core`'da `Avalonia` yasağı, `NativeMethods.g.cs` `git diff --exit-code` |
| **Android gömme denetimi** | `scripts/android-checks.sh` | Avalonia sürümü değiştiğinde koşulan ADR 0008 hız dışı denetimleri (z-sırası, döndürme, arka plan, `rowl_view_snapshot`) |

## 9. Açık sorular ve kalanlar

| # | Konu | Durum / Öneri | İlgili |
|---|---|---|---|
| 1 | `Core` ve `UI` içi panel modülleri tek `Rowl.Editor.Core` / `Rowl.Editor.UI` içinde ad alanı mı, panel başına ayrı `.csproj` mu olsun? | Başlangıçta (Faz 3) `Core` ve `UI` içinde sıkı kurallı ad alanları + yansıma testi; K28 eklenti API'si açılırken sözleşme arayüzleri `Rowl.Editor.Abstractions` olarak ayrılabilir | K10, K28 |
| 2 | Komut yürütme ve `.rowl/history/` deposunun tek sahibi C# `Core` mu Rust `rowl-editor-core` mu? | K36 ADR'sinde kesinleştirilir; tek gerçek kaynak için geçmiş deposu ve sahne mutasyonunun Rust'ta, editör oturum orkestrasyonunun C# `Core`'da olması önerilir | K36 |
| 3 | `Dock.Avalonia` NativeAOT kırpma ayarları ve `Newtonsoft.Json` bağımlılığı (ADR 0006 notu) | K9 denemesinde ölçümle ve lisans kontrolüyle kesinleştirilir; K28 için masaüstünde ReadyToRun alternatifi açık | K9, K28, K41 |
| 4 | Android'de yerel `EditText` odak/erişilebilirlik düzeltmeleri (`DescendantFocusability`) ve iOS `UITextView` + `CAMetalLayer` | Platform katmanına (`Rowl.Editor.Android` / `iOS`) izole edilir; gerçek cihaz kanıtı Faz 3/4 | K12, K24, K41 |
| 5 | Telefon sade kipinde (Karar 3) hangi paneller gizlenir, hangileri sekme / alttan sayfa olur? | İş 101'de kapandı: hiçbiri gizlenmez; her panel ekranı kaplar, panel adının yanındaki listeden seçilir | K12, K9 |
| 6 | Yapay zekâ sağlayıcı anahtar deposu (`ISecureStorage`) ve MCP sunucusunun bağlantı noktası | `ISecureStorage` arayüzü `Core`'da, uygulaması katman 4'te durur; MCP sunucusunun C# komut yoluna bağlanması K45 tasarımında belirlenir | K45, K36 |
| 7 | Görsel (blok) betik düzenleyicisinin Luau üretimi nerede yaşar? | Soyut blok ağacı ve Luau üretiminin test edilebilirlik için Rust'ta (`rowl-script` / `rowl-editor-core`), görsel düğüm/blok arayüzünün editörde durması değerlendirilir | K43, K7 |
| 8 | Oyna modu ayrı süreçte çalışırsa editör arayüzü sahne görüntüsünü nasıl alır? | `ISceneView` arayüzü değişmez; süreç kararını K23/K28/K36 ölçümü verir | K23, K24, K36 |
