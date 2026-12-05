// K3 köprü denemesi: doğruluk kontrolleri + 1 milyon çağrılık ölçüm, üç aday.
// Kullanım: dotnet run -c Release -- [sahne.json] [N]
using System.Diagnostics;
using BridgeBench;

var scenePath = args.Length > 0 ? Path.GetFullPath(args[0])
    : Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "../../../../../testdata/scene.json"));
var n = args.Length > 1 ? int.Parse(args[1]) : 1_000_000;
const int Rounds = 5;
// 3. argüman: yalnız bir aday ölç (a|b|c) — sıra/JIT profil etkisini ayırmak için ayrı süreçte.
var only = args.Length > 2 ? args[2] : null;

Func<string, IBridgeScene>[] openers = [CsbindgenScene.Open, ManualScene.Open, UniffiScene.Open];
var failures = 0;

void Expect(bool ok, string what)
{
    if (!ok) { failures++; Console.WriteLine($"  BAŞARISIZ: {what}"); }
}

Console.WriteLine($"# doğruluk ({scenePath})");
foreach (var open in openers)
{
    using var s = open(scenePath);
    Console.WriteLine($"- {s.Name}");
    s.SetField(1, "Transform", "x", "42");
    Expect(s.GetField(1, "Transform", "x") == "42", "set/get 42");
    Expect(s.GetField(2, "Text", "value") == "\"Merhaba\"", "dosyadan okunan dizgi");
    s.SetField(2, "Text", "value", "\"ğüşıöç ✓ 漢字\"");
    Expect(s.GetField(2, "Text", "value") == "\"ğüşıöç ✓ 漢字\"", "UTF-8 gidiş-dönüş");
    var big = "\"" + new string('a', 5000) + "\"";
    s.SetField(1, "Sprite", "asset", big);
    Expect(s.GetField(1, "Sprite", "asset") == big, "256 bayttan uzun dönüş (tampon büyütme)");

    try { s.SetField(99, "Transform", "x", "1"); Expect(false, "yok nesne hata vermeli"); }
    catch (BridgeException e) { Expect(e.Code == 3 && e.Message.Contains("99"), $"nesne yok hatası: {e.Code} {e.Message}"); }
    try { s.SetField(1, "Transform", "x", "{bozuk"); Expect(false, "bozuk JSON hata vermeli"); }
    catch (BridgeException e) { Expect(e.Code == 2 && e.Message.Contains("JSON"), $"JSON hatası: {e.Code} {e.Message}"); }
    try { s.GetField(1, "Transform", "yok"); Expect(false, "yok alan hata vermeli"); }
    catch (BridgeException e) { Expect(e.Code == 4, $"alan yok: {e.Code} {e.Message}"); }

    var seen = new List<FieldChange>();
    var sub = s.Subscribe(seen.Add);
    s.SetField(1, "Transform", "y", "7");
    // Geri çağırma içinden köprüye dönmek kilitlenmemeli.
    var sub2 = s.Subscribe(ch => { if (ch.Field == "y") _ = s.GetField(1, "Transform", "y"); });
    s.SetField(1, "Transform", "y", "8");
    sub.Dispose();
    sub2.Dispose();
    s.SetField(1, "Transform", "y", "9");
    Expect(seen.Count == 2 && seen[0] == new FieldChange(1, "Transform", "y", "7"), $"olay: {seen.Count}");
}
foreach (var open in openers)
{
    try { open("/yok/sahne.json"); Expect(false, "yok dosya hata vermeli"); }
    catch (BridgeException e) { Expect(e.Code == 1 && e.Message.Contains("/yok/sahne.json"), $"açma hatası: {e.Message}"); }
}
// Çift kapatma: çökmemeli.
foreach (var open in openers) { var s = open(scenePath); s.Dispose(); s.Dispose(); }
Console.WriteLine(failures == 0 ? "doğruluk: TAMAM" : $"doğruluk: {failures} BAŞARISIZ");

Console.WriteLine();
Console.WriteLine($"# ölçüm: N={n:N0}, {Rounds} tur, ortanca ns/çağrı (ayrılan bayt/çağrı)");
Console.WriteLine("| aday | noop | set_field | get_field | set_field + 1 abone |");
Console.WriteLine("|---|---|---|---|---|");
foreach (var open in openers)
{
    using var s = open(scenePath);
    if (only != null && !s.Name.StartsWith(only)) continue;
    var noop = Bench(() => { ulong acc = 0; for (var i = 0; i < n; i++) acc = s.Noop(acc); return acc; });
    var set = Bench(() => { for (var i = 0; i < n; i++) s.SetField(1, "Transform", "x", "42"); return 0; });
    var get = Bench(() => { ulong l = 0; for (var i = 0; i < n; i++) l += (ulong)s.GetField(1, "Transform", "x").Length; return l; });
    long events = 0;
    using (s.Subscribe(_ => events++))
    {
        var setSub = Bench(() => { for (var i = 0; i < n; i++) s.SetField(1, "Transform", "x", "42"); return 0; });
        Console.WriteLine($"| {s.Name} | {noop} | {set} | {get} | {setSub} |");
    }
    if (events < n) Console.WriteLine($"  UYARI: olay sayısı {events} < {n}");
}
return failures == 0 ? 0 : 1;

string Bench(Func<ulong> body)
{
    body(); // ısınma (JIT kademeleri)
    body();
    var times = new double[Rounds];
    long bytes = 0;
    for (var r = 0; r < Rounds; r++)
    {
        var b0 = GC.GetAllocatedBytesForCurrentThread();
        var sw = Stopwatch.StartNew();
        body();
        sw.Stop();
        bytes = GC.GetAllocatedBytesForCurrentThread() - b0;
        times[r] = sw.Elapsed.TotalNanoseconds / n;
    }
    Array.Sort(times);
    return $"{times[Rounds / 2]:F1} ({(double)bytes / n:F0} B)";
}
