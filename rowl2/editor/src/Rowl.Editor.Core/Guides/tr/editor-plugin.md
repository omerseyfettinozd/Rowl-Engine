# Editör eklentisi

Eklenti, editöre panel ve komut ekler. Yaptığın oyunun içine girmez ve yalnız bilgisayarda çalışır.

## Kullanmak

{{App.Settings}} içindeki {{Settings.Plugins}} sayfasından `.rowlplugin` dosyasını ekle ve editörü yeniden aç.

> Eklenti, bilgisayarında editörün yapabildiği her şeyi yapabilir. Yalnız yapanına güveniyorsan ekle.

## Yazmak

Bir .NET 10 kitaplığıdır. `Rowl` özelliği editörün kurulu olduğu klasörü göstermeli:

```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0</TargetFramework>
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
| `class` | Birden çok `IEditorPlugin` varsa hangisi |
| `name`, `about` | Tek metin ya da dil dil: `{"en": "…", "tr": "…"}` |
| `author` | İsteğe bağlı |

`IEditorPlugin` arayüzünü taşıyan sınıf `Start` içinde `AddPanel` ve `AddCommand` çağırır. Panel `IEditorServices` alır: projeyi `Project` ile okur, `Commands.DispatchAsync` ile değiştirir. Böyle yapılan her değişiklik geri alınabilir.

## Denemek ve dağıtmak

- Denemek: `rowl-editor --plugin bin/Debug/net10.0`
- Dağıtmak: çıktı klasörünü zip yap ve adını `.rowlplugin` ile bitir.

Hata veren eklenti durdurulur, editör sürer. Editörün açılışını bozan eklenti sonraki açılışta kapalıdır; `rowl-editor --no-plugins` hiçbirini başlatmaz.

Çalışan örnek: motorun kaynağındaki `editor/plugins/WordCount`.
