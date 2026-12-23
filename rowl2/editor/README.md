# editor

Rowl'un editörü: C# / .NET 10 + Avalonia 12. Motorla yalnız `rowl-ffi` üzerinden konuşur. Lisansı motordan ayrıdır (FSL-1.1-MIT).
The editor of Rowl. It talks to the engine through `rowl-ffi` only; its licence differs from that of the engine.

| Proje | İşi |
|---|---|
| `Rowl.Bridge` | Motorun C arayüzü, güvenli hâliyle. `NativeMethods.g.cs` üretilir: `cargo xtask bindings` |
| `Rowl.Editor.Core` | Proje oturumu, komutlar, panel kaydı, panel modelleri. Avalonia bilmez |
| `Rowl.Editor.UI` | Pencere, paneller, sahne görünümü |
| `Rowl.Editor.Desktop` | Masaüstü girişi; uzun metinler AvaloniaEdit ile |
| `Rowl.Editor.Android` | Android girişi; uzun metinler sistemin kutusuyla. Çözümde değil, kendi `build.sh` betiği var |

```bash
dotnet run -c Release --project src/Rowl.Editor.Desktop -- <proje klasörü>
dotnet test --solution Rowl.Editor.slnx
```

Derleme motoru da `cargo` ile derler. `--trial <dosya>` editörü kendi kendine ölçtürür: yazılan harften görüntüye geçen süre.
Kurallar: `docs/design/editor-modulleri.md` §4; `cargo xtask check-layers` denetler.
