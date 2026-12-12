# Mobil editör prototipi (Avalonia 12.2.1)

K12 taslaklarının tıklanabilir prototipi: genişlik 600 dp altında Taslak A
(telefon sade kip), 600 dp ve üstünde Taslak B (tablet tam kip). `docs/design/k12-mobil-editor-arastirma.md` kaynak taslaktır.

## Yapı

- `Shared/EditorMobile.csproj` — net10.0 kütüphanesi. Kabuklar kodla kurulur (XAML yalnız `App.axaml`).
- `Desktop/Desktop.csproj` — masaüstü yürütücü. `--shot <genişlik>x<yükseklik> <png>` ile pencere o boyda açılır, `RenderTargetBitmap` ile PNG kaydedilir ve çıkış yapılır.
- `Android/Android.csproj` — net10.0-android, `Avalonia.Android` 12.2.1, ApplicationId `com.rowl.editormobile`.

Panel davranışı `Shared/Registry.cs` içindeki `PhonePanelBehavior` kayıt defterinde tanımlanır (`PrimaryTab`, `BottomSheet`, `ModeOnly`, `DesktopTabletOnly`); kabuklar yerleşimi bu kayıttan okur.

Örnek veri `spikes/slice/game/` altından gömülü kaynak olarak alınır ve yalnız okunur. Düzenlemeler bellekte kalır, dosyaya yazılmaz.

## Davranış

- Telefon (< 600 dp): tek düğmelik üst menü, alt sekme çubuğu [Sahne][Yazma][Seçim][Sına], seçime göre bağlam çubuğu, seçimde yarı açılan Denetçi alt sayfası (tutamacından sürüklenebilir). Dokunma hedefleri en az 48 dp'dir (taslak en az 44 ister).
- Tablet (≥ 600 dp): sol Hiyerarşi, merkez sekmeler, sağ Denetçi/Geçmiş/Yapay Zekâ, alt Varlıklar/Konsol/Sorunlar. Dikeyde merkez üstte, Hiyerarşi ve Denetçi altta yan yana gelir.
- Penceresi yeniden boyutlandırılınca 600 dp eşiği iki kip arasında geçiş yapar.

## Derleme

Bu makinede sistem `dotnet`'inin iş yükü kümesi bozuk (10.0.111.1 kümesi, silinmiş
manifestlere işaret ediyor). Sisteme dokunmadan iki yol:

Masaüstü (doğrulandı, 2026-12-12):

```sh
MSBuildEnableWorkloadResolver=false dotnet build spikes/editor-mobile-a12/Desktop/Desktop.csproj -c Release -o spikes/editor-mobile-a12/out/desktop
dotnet spikes/editor-mobile-a12/out/desktop/EditorMobile.Desktop.dll --shot 360x800 phone.png
```

`--shot` kipi kabuğu istenen boyda kurup PNG yazar ve çıkar (döşeyen pencere
yöneticisi pencere boyunu yok sayabildiği için). Not: görüntünün saydam
bölgelerinde yazılar konturlu görünür; gerçek pencerede ve Android'de düzgündür.

Android (doğrulandı, 2026-12-12): kendi manifest kökünü kur — sistemdeki
`sdk-manifests/10.0.100/workloadsets/10.0.111.1` kümesi aynen kalır, mono
toolchain ve emscripten manifestleri 10.0.114'ten kopyalanıp paket sürümleri
yerelde kurulu 10.0.11'e çevrilerek `<kök>/10.0.100/<manifest>/10.0.111/`
altına konur. Sonra:

```sh
DOTNETSDK_WORKLOAD_MANIFEST_ROOTS=<kök> ANDROID_HOME=~/Android/Sdk \
  dotnet build spikes/editor-mobile-a12/Android/Android.csproj -c Release -p:LatestSupportedJavaVersion=27.0.99
```

`LatestSupportedJavaVersion`, sistemdeki JDK 27'nin kabulü içindir (.NET Android
JDK 21 ister). Doğrulanmamış seçenek: `JAVA_HOME=~/Android/jdk-21` ile aynı komut.
Kalıcı çözüm `dotnet workload repair` (sistem SDK'sı değişir; Chaple'ın kararı).

Not: `Avalonia.Android` 12.2.1 ve mono Android çalışma zamanı paketleri ilk
restore'da indirilir.

## Android denemesi (2026-12-12, emülatör 3 GB, API 36)

- Telefon (320×640 px, 160 dpi): açılış 3,0 sn (soğuk), satıra dokununca Denetçi alttan açılır, sekmeler değişir.
- Tablet (`wm size 1280x800`): Taslak B bölmeleri doğru; ikinci açılış 1,3 sn.
- Bellek: toplam PSS 128 MB, yerel yığın 59 MB.
- **Kenar payı (düzeltildi, 2026-12-12):** Android 15+ uygulamayı kenardan kenara çizer; Avalonia 12'de otomatik güvenli alan payı bu kabukta uygulanmadı, üst çubuk durum çubuğunun, alt sekmeler hareket çubuğunun altına giriyordu. `MobileShell` artık `InsetsManager.SafeAreaPadding`'i kenar payı olarak uygular ve değişimi izler (`results/emu-phone-kenar.png`, `results/emu-tablet-kenar.png`).
- Ekran görüntüleri: `results/emu-phone.png`, `results/emu-phone2.png`, `results/emu-tablet.png`.
