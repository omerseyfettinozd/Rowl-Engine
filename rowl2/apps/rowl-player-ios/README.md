# rowl-player-ios

Oyunu iPhone ve iPad'de oynatır. **Hiçbir cihazda denenmedi**; yalnız kodun Apple hedefi için tutarlı olduğu denetlendi (`check-apple.sh`).

```bash
./players.sh oyuncular macos ios      # Mac'te, Xcode 26 ile
cargo run --release -p rowl-pack -- <proje> <çıktı> --key anahtar.key --players oyuncular --for ios
```

## İmzalama (Mac'te)

`security find-identity -v -p codesigning` imza adlarını gösterir.

- **iPhone:** `sign.sh <oyun>-ios-unsigned.ipa "Apple Distribution: …" <dosya>.mobileprovision`. İzin dosyası Apple geliştirici sitesinden, oyunun telefondaki kimliğiyle alınır (alt çizgi yerine tire). Çıkan IPA, Transporter ile App Store Connect'e yüklenir.
- **Mac:** `sign.sh <oyun>-macos.zip "Developer ID Application: …"`, ardından
  `xcrun notarytool submit <oyun>-macos-signed.zip --keychain-profile <profil> --wait`. Onaydan sonra zip'i aç, `xcrun stapler staple <ad>.app` de ve yeniden sıkıştır.

Hesap parolası betiğe verilmez; `notarytool` onu anahtar zincirinden okur.
