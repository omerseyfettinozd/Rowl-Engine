# Decameron: resim dili

Karar (Chaple, 27 Aralık 2026): her şey çizim olacak ve veba döneminin kendi üslubuyla, kendi perspektifiyle yapılacak. Gerçekçi yüz, gravür, 1900'ler kitap resmi ve çizgi roman tarzı yok. Çocuksu da değil.

## Kaynak alınan eserler

| Eser | Nerede, ne zaman | Ne alıyoruz |
|---|---|---|
| Giovanni Villani, *Nuova Cronica*, Vatikan Chigi L VIII 296 | Floransa, 14. yüzyıl | **Ana üslup.** Mürekkep kontur, düz boya, kırmızı çerçeve, boş parşömen |
| Buffalmacco, *Ölümün Zaferi* | Pisa, 1336–41 | Ölüm sahneleri; bahçede oturan gençler, on anlatıcının bahçesi için örnek |
| Andrea di Bonaiuto, İspanyol Şapeli | Santa Maria Novella, 1365–67 | Kalabalıklar, giysiler, kilisenin kendisi |
| Gilles li Muisis, KBR 13076-77, y. 24v | Tournai, yaklaşık 1349–53 | Veba ölülerinin gömülmesi ([kayıt](https://utpictura18.univ-amu.fr/en/node/25209)) |
| Decameron, BnF Italien 482 | Floransa, yaklaşık 1360 | Eserin resimli en eski kopyası; görüntülerine henüz ulaşılamadı ([BnF](https://www.bnf.fr/fr/mediatheque/les-plus-anciens-temoins-illustres-du-decameron-de-boccace)) |

İlk üçünün görüntüleri Wikimedia Commons'tan, kamu malı olanlardan alındı ve oyun klasöründe `cizim/ornek` altında duruyor. Oyuna girmezler, yalnız çizime kaynak olurlar.

## Kurallar

1. **Ekran bir kitap sayfasıdır.** Minyatür üstte, yazı altında, başında süslü harf. Yazı resmi örtmez.
2. **Kaçış noktası yok.** Doğrusal perspektif 15. yüzyılın işidir. Binalar köşeden, iki yüzü birden görünür; oyuncak kadar küçüktür.
3. **İç mekân ön duvarı kaldırılmış bir kutudur.** Çatısı ve çan kulesi de görünür.
4. **Boyut önem gösterir.** Konuşan kişi büyüktür, çerçeveyi aşabilir. İnsanlar kapı boyundadır.
5. **Gökyüzü boş parşömendir**, zemin tek renk bir şerittir. Yere düşen gölge yok.
6. **Yüz birkaç çizgidir:** uzun oval, tek çizgi burun, badem göz, küçük ağız. Duyguyu kaş, ağız ve **el** anlatır.
7. **Boyalar:** vermilyon, azurit mavisi, toprak yeşili, aşı boyası, kurşun beyazı, kömür siyahı, altın.
8. **Kalabalık üst üste dizilen başlardır.**
9. **Giysi:** düz uzun kıvrımlar; kadında toplanmış örgü ve ince örtü, yasta siyah. Düğmeli korse, kabarık kürk gibi sonraki yüzyılların eşyası yok.
10. **Metinden taşmaz:** resimde yalnız kitabın anlattığı olur.

2, 3, 4, 5, 6 ve 8 yukarıdaki eserlere bakılarak çıkarıldı. Dönemin yüz boyama usulü (yeşil toprak alt boya, üstüne üç kademe ten) Cennini'nin [el kitabında](https://noteaccess.com/Texts/Cennini/3.htm) yazılıdır; modelde denendiğinde yüzler yemyeşil çıktı, bu yüzden istemde kullanılmıyor.

Vebanın resmi sertleştirdiği savı (Meiss, 1951) [tartışmalıdır](https://www.oneonta.edu/faculty/farberas/arth/Arth213/blackdeath.html); üslubu ona dayandırmıyoruz.

## Nasıl üretiliyor

FLUX.2 klein 4B, gerçek minyatür kaynak gösterilerek (`-r`). Önce kompozisyon, sonra "aynı elden, yıpranmış" diye ikinci geçiş. Yeni kişi ve yer, onaylanmış bir sayfa kaynak gösterilerek çizilir ki hepsi aynı elden çıksın. Yüz ifadesi, kişinin asıl resmi kaynak gösterilerek değiştirilir. İstemler ve kaynaklar oyun klasöründe: `cizim/kaynak`; kırpma ve kesme: `cizim/yerlestir.sh`, `cizim/kes.py`.
