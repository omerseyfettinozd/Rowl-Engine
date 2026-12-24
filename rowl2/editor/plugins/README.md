# Editör eklentileri

Eklenti, editöre panel ve komut ekleyen bir .NET kitaplığıdır. Yalnız masaüstünde çalışır; telefon mağazaları uygulamanın sonradan kod yüklemesine izin vermez. Oyunun içine girmez. Oyuna işlev eklemek için WASM eklentisi vardır (`docs/design/mod-api.md`).

`WordCount/` çalışan bir örnektir. `Misbehaving/` sınamalar içindir: her sınıfı bir şeyi yanlış yapar.

## Kendi eklentin

`Eklentim.csproj` (`Rowl` klasörü editörün kurulu olduğu yerdir):

```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0</TargetFramework>
    <Nullable>enable</Nullable>
    <ImplicitUsings>enable</ImplicitUsings>
    <EnableDynamicLoading>true</EnableDynamicLoading>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Avalonia" Version="12.2.2" ExcludeAssets="runtime" />
    <Reference Include="$(Rowl)/Rowl.Editor.UI.dll;$(Rowl)/Rowl.Editor.Core.dll;$(Rowl)/Rowl.Bridge.dll" Private="false" />
    <None Include="plugin.rowl.json" CopyToOutputDirectory="PreserveNewest" />
  </ItemGroup>
</Project>
```

`plugin.rowl.json`:

| Alan | Ne |
|---|---|
| `id` | `ada.kelime-sayaci` gibi; hiç değişmez |
| `version` | `1.0.0` gibi |
| `editor` | İstediği arayüz sürümü, `^1.0` gibi |
| `file` | Kodun `.dll` dosyası |
| `class` | İsteğe bağlı: birden çok `IEditorPlugin` varsa hangisi |
| `name`, `about` | Tek metin ya da dil dil: `{"en": "…", "tr": "…"}` |
| `author` | İsteğe bağlı |

Başlayan sınıf `Rowl.Editor.UI.Plugins.IEditorPlugin` arayüzünü taşır. `Start` içinde `AddPanel` ve `AddCommand` çağrılır. Panel `IEditorServices` alır: projeyi okur (`Project`), değişikliği `Commands.DispatchAsync(new EngineCommand(…))` ile yapar. Böyle yapılan her değişiklik geri alınabilir.

Denemek:

```bash
rowl-editor --plugin bin/Debug/net10.0
```

Dağıtmak: çıktı klasörünü zip yap, adını `.rowlplugin` ile bitir. Kullanıcı Ayarlar → Eklentiler'den ekler.

## Bir eklenti hata verirse

- Başlarken, panelini yaparken, çizerken ya da bir düğmesinde hata verirse o eklenti durdurulur, panelinde nedeni yazar. Editör sürer.
- Bir komutu hata verirse yalnız iletisi görünür.
- Editör eklentiyle açılamadan kapanırsa eklenti sonraki açılışta kapalıdır. `rowl-editor --no-plugins` hiçbirini başlatmaz.
- Kendi açtığı bir iş parçacığında yakalanmayan hata .NET'te bütün programı kapatır; bunu yalnız eklentinin yazarı önleyebilir.
