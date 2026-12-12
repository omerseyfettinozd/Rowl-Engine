// K3 köprü denemesi: doğruluk kontrolleri + 1 milyon çağrılık ölçüm, üç aday.
// Kullanım: dotnet run -c Release -- [sahne.json] [N] [a|b|c]
// Mantık Runner.cs'te (Android ile ortak); burada yalnız argümanlar okunur.
using BridgeBench;

var scenePath = args.Length > 0 ? Path.GetFullPath(args[0])
    : Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "../../../../../testdata/scene.json"));
var n = args.Length > 1 ? int.Parse(args[1]) : 1_000_000;
// 3. argüman: yalnız bir aday ölç (a|b|c) — sıra/JIT profil etkisini ayırmak için ayrı süreçte.
var only = args.Length > 2 ? args[2] : null;

return Runner.Run(scenePath, n, only, Console.WriteLine);
