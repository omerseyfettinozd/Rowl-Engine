namespace K41;

public static class Config
{
    /// Ortam değişkeni; Android'de `setprop debug.k41.<ad>`.
    public static Func<string, string?> Provider = name => Environment.GetEnvironmentVariable("K41_" + name.ToUpperInvariant());
    public static Action<string>? Report;
    public static string? Get(string name) => Provider(name) is { Length: > 0 } v ? v : null;

    /// PR #25'in 5415 karakterlik diyalogu; daha uzunu için bloklar tekrarlanır.
    public static string Dialog()
    {
        using var s = typeof(Config).Assembly.GetManifestResourceStream("dialog.txt")!;
        using var r = new StreamReader(s);
        var source = r.ReadToEnd();
        var chars = int.TryParse(Get("chars"), out var c) ? c : source.Length;
        var text = new System.Text.StringBuilder("Nesne 0\n");
        while (text.Length < chars) text.Append(source).Append('\n');
        var cut = Math.Min(chars, text.Length);
        if (char.IsHighSurrogate(text[cut - 1])) cut--;
        return text.ToString(0, cut);
    }
}
