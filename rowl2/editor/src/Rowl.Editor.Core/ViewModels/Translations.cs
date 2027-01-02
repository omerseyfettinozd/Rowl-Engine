// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.Specialized;
using System.ComponentModel;
using System.Collections.ObjectModel;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Translation;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What of the list is seen.</summary>
public enum TranslationFilter
{
    All,
    Missing,
    Old,
    Wrong,
}

/// <summary>A text in the list. It stays the same thing while what is in it changes.</summary>
public sealed partial class TranslationLine(TranslationRow row) : ObservableObject
{
    [ObservableProperty]
    public partial TranslationRow Row { get; set; } = row;

    public string Icon => Row.Kind switch
    {
        "line" => "Talk",
        "name" => "Person",
        "prompt" or "option" or "hint" => "Choice",
        "title" => "Image",
        "screen" => "UiPanel",
        "word" => "Translate",
        _ => "Book",
    };

    /// <summary>What it is, and where.</summary>
    public string Where
    {
        get
        {
            var kind = Words.Get($"Translate.Kind.{Row.Kind}");
            var who = Row.OwnSpeaker.Length > 0 ? Row.OwnSpeaker : kind;
            return Row.Place.Length > 0 && Row.Kind != "title" ? $"{Row.Place} · {who}" : who;
        }
    }

    /// <summary>What players read now, if anybody has said it.</summary>
    public string Said => Row.Text.Length > 0 ? Row.Text : Row.Usual is { Length: > 0 } usual ? usual : Row.OwnAlt.Length > 0 && Row.Own.Length == 0 ? Row.AltText : "";

    public string Own => Row.Own.Length > 0 ? Row.Own : Row.OwnAlt;

    partial void OnRowChanged(TranslationRow value)
    {
        OnPropertyChanged(nameof(Where));
        OnPropertyChanged(nameof(Said));
        OnPropertyChanged(nameof(Own));
    }
}

/// <summary>Everything that players read, and what it is in each language of the game.</summary>
public sealed partial class TranslationsViewModel : PanelViewModel, IDoes
{
    /// <summary>In bytes; no table of texts is longer.</summary>
    public const int LongestTable = 64 * 1024 * 1024;

    private const string ProjectFile = "file:project.rowl.json";
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(250);
    private static readonly string[] FromRight = ["ar", "arc", "ckb", "dv", "fa", "he", "ps", "sd", "ug", "ur", "yi"];

    /// <summary>More than this many moves of single texts are slower than all of them at once.</summary>
    private const int Many = 50;

    private sealed class Shown : ObservableCollection<TranslationLine>
    {
        public void Replace(IEnumerable<TranslationLine> with)
        {
            Items.Clear();
            ((List<TranslationLine>)Items).AddRange(with);
            OnPropertyChanged(new PropertyChangedEventArgs(nameof(Count)));
            OnPropertyChanged(new PropertyChangedEventArgs("Item[]"));
            OnCollectionChanged(new NotifyCollectionChangedEventArgs(NotifyCollectionChangedAction.Reset));
        }
    }

    private readonly Shown shown = [];
    private readonly Dictionary<string, TranslationLine> lines = [];
    private readonly List<(string Language, TranslationLine Line, string Field, string Text)> waiting = [];
    private IReadOnlyList<KnownLanguage> known = [];
    private List<TranslationLine> all = [];
    private string? game;
    private int turn;
    private bool writing;
    private bool seen;

    /// <summary>The text whose letters are written now; more of them are the same step.</summary>
    private (string, string)? joins;

    /// <summary>The languages of the game, that of the author first.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<GameLanguage> Languages { get; private set; } = [];

    /// <summary>The one that is translated here.</summary>
    [ObservableProperty]
    public partial GameLanguage? Language { get; private set; }

    [ObservableProperty]
    public partial TranslationFilter Filter { get; set; }

    [ObservableProperty]
    public partial string Query { get; set; } = "";

    [ObservableProperty]
    public partial TranslationLine? Selected { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Whether the pictures of the scene and the screens speak this language as long as this is seen.</summary>
    [ObservableProperty]
    public partial bool Previews { get; set; } = true;

    public TranslationsViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(_ => Later(Pause));
        On<HistoryTurned>(_ => joins = null);
        On<SubjectBrought>(_ => Arrive());
        Later(TimeSpan.Zero);
    }

    /// <summary>What is seen of the list.</summary>
    public ObservableCollection<TranslationLine> Lines => shown;

    /// <summary>Whether everything is written and seen.</summary>
    public bool IsSettled { get; private set; }

    /// <summary>Nobody has said yet in which language the story is written.</summary>
    public bool IsUnsaid => IsSettled && !Languages.Any(one => one.IsFirst);

    public bool IsFromRight => Language is { } now && FromRight.Contains(now.Language.Split('-')[0]);

    /// <summary>The list or the languages are other ones, or something in them is.</summary>
    public event Action? Changed;

    /// <summary>Only the control can do this: <c>export</c>, <c>import</c>, or <c>write</c> to go to the box.</summary>
    public event Action<string>? Asked;

    public Func<string, string> KeysOf => Services.KeysOf;

    public int Count(TranslationFilter filter) => all.Count(line => Fits(line, filter));

    private static bool Fits(TranslationLine line, TranslationFilter filter) => filter switch
    {
        TranslationFilter.Missing => line.Row.State == "missing",
        TranslationFilter.Old => line.Row.State == "old",
        TranslationFilter.Wrong => line.Row.Wrong is not null,
        _ => true,
    };

    public void Tell(Exception error) => Notice = error is BridgeException told ? Mistakes.InWords(told) : error.Message;

    // --- What there is ---

    private async void Later(TimeSpan pause)
    {
        var own = ++turn;
        IsSettled = false;
        if (pause > TimeSpan.Zero)
        {
            await Task.Delay(pause);
        }
        // What is being written comes first, and changes the project once more.
        if (own != turn || IsClosed || writing)
        {
            return;
        }
        try
        {
            await ReadAsync(own);
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private async Task ReadAsync(int own)
    {
        var answer = await Services.Project.LanguagesAsync();
        var wanted = answer.Languages.FirstOrDefault(one => one.Language == Language?.Language)
            ?? answer.Languages.FirstOrDefault(one => !one.IsFirst) ?? (answer.Languages.Count > 0 ? answer.Languages[0] : null);
        var rows = wanted is null ? [] : await Services.Project.TranslationsAsync(wanted.Language);
        game ??= (await Services.Project.OutlineAsync()).Project?.Id;
        if (own != turn || IsClosed)
        {
            return;
        }
        if (wanted?.Language != Language?.Language)
        {
            lines.Clear();
            Selected = null;
        }
        (Languages, known) = (answer.Languages, answer.Known);
        Language = wanted;
        all = [];
        foreach (var row in rows)
        {
            if (!lines.TryGetValue(row.Key, out var line))
            {
                lines[row.Key] = line = new TranslationLine(row);
            }
            line.Row = row;
            all.Add(line);
        }
        var there = all.ToHashSet();
        foreach (var gone in lines.Where(one => !there.Contains(one.Value)).Select(one => one.Key).ToList())
        {
            lines.Remove(gone);
        }
        IsSettled = true;
        OnPropertyChanged(nameof(IsUnsaid));
        Fill();
        Preview();
        Arrive();
    }

    partial void OnFilterChanged(TranslationFilter value)
    {
        // Whoever wants to see other lines is done with this one.
        if (Selected is { } line && !Fits(line, value))
        {
            Choose(null);
        }
        Fill();
    }

    partial void OnQueryChanged(string value) => Fill();

    private void Fill()
    {
        var words = Words.Fold(Query.Trim());
        bool Has(string text) => Words.Fold(text).Contains(words, StringComparison.Ordinal);
        if (Selected is { } old && !all.Contains(old))
        {
            Selected = null;
        }
        // What somebody writes at stays, also when it is done with that.
        var wanted = all.Where(line => line == Selected
            || (Fits(line, Filter) && (words.Length == 0 || Has(line.Own) || Has(line.Said) || Has(line.Where)))).ToList();
        if (!wanted.SequenceEqual(Lines))
        {
            Put(wanted);
        }
        Changed?.Invoke();
    }

    /// <summary>Only what is different moves, so that nobody loses the place in the list.</summary>
    private void Put(List<TranslationLine> wanted)
    {
        var start = 0;
        while (start < Lines.Count && start < wanted.Count && Lines[start] == wanted[start])
        {
            start++;
        }
        var end = 0;
        while (end < Lines.Count - start && end < wanted.Count - start && Lines[^(end + 1)] == wanted[^(end + 1)])
        {
            end++;
        }
        if (Lines.Count + wanted.Count - (2 * (start + end)) > Many)
        {
            shown.Replace(wanted);
            return;
        }
        for (var at = Lines.Count - end - 1; at >= start; at--)
        {
            Lines.RemoveAt(at);
        }
        for (var at = start; at < wanted.Count - end; at++)
        {
            Lines.Insert(at, wanted[at]);
        }
    }

    /// <summary>Somebody sees this panel, or does not see it any more.</summary>
    public void See(bool isSeen)
    {
        seen = isSeen;
        Preview();
    }

    partial void OnPreviewsChanged(bool value) => Preview();

    private void Preview() =>
        Services.Selection.SelectLanguage(seen && Previews && Language is { IsFirst: false } now ? now.Language : null);

    // --- One text ---

    /// <summary>Goes to a text. The scene shows where players read it.</summary>
    public void Choose(TranslationLine? line)
    {
        if (line == Selected)
        {
            return;
        }
        Selected = line;
        joins = null;
        if (line?.Row is { Scene: { } scene } row)
        {
            Services.Selection.SelectScene(scene);
            Services.Selection.SelectLine(row.Kind switch { "line" => row.Id, "title" => null, _ => row.About });
        }
        if (line is not null)
        {
            Notice = null;
        }
        Changed?.Invoke();
    }

    /// <summary>Writes the letters of a text: <c>text</c>, <c>speaker</c> or <c>alt_text</c>.</summary>
    public void Write(TranslationLine line, string field, string text)
    {
        var old = field switch { "speaker" => line.Row.Speaker, "alt_text" => line.Row.AltText, _ => line.Row.Text };
        if (Language is not { } language || text == old)
        {
            return;
        }
        // The list shows it at once; the engine says a little later how it is.
        line.Row = field switch
        {
            "speaker" => line.Row with { Speaker = text },
            "alt_text" => line.Row with { AltText = text },
            _ => line.Row with { Text = text, State = line.Row.State == "old" && text.Trim().Length > 0 ? "done" : line.Row.State },
        };
        // An answer that is on its way does not know this yet.
        turn++;
        waiting.RemoveAll(one => one.Line == line && one.Field == field && one.Language == language.Language);
        waiting.Add((language.Language, line, field, text));
        _ = WriteAsync();
    }

    private async Task WriteAsync()
    {
        if (writing)
        {
            return;
        }
        (writing, IsSettled) = (true, false);
        while (waiting.Count > 0 && !IsClosed)
        {
            var (language, line, field, text) = waiting[0];
            waiting.RemoveAt(0);
            if (await IdAsync(language, line) is { } id)
            {
                var step = (language, id + field);
                var isSame = joins == step;
                joins = step;
                await RunAsync(new JsonObject
                {
                    ["do"] = "translate",
                    ["language"] = language,
                    ["texts"] = new JsonArray(new JsonObject { ["id"] = id, [field] = text }),
                    ["join"] = isSame,
                });
            }
        }
        writing = false;
        Later(Pause);
    }

    /// <summary>A text gets an id when somebody translates it for the first time.</summary>
    private async Task<string?> IdAsync(string language, TranslationLine line)
    {
        if (line.Row.Id is { } id)
        {
            return id;
        }
        var place = line.Row.Key;
        if (!await RunAsync(new JsonObject { ["do"] = "name_texts" }))
        {
            return null;
        }
        var rows = await AskAsync(project => project.TranslationsAsync(language));
        // Also when another language is open by now.
        if (rows?.FirstOrDefault(row => row.About + row.At == place) is { Id: { } made })
        {
            line.Row = line.Row with { Id = made };
        }
        foreach (var row in rows ?? [])
        {
            if (row.Id is not null && lines.Remove(row.About + row.At, out var old))
            {
                old.Row = old.Row with { Id = row.Id };
                lines[row.Id] = old;
            }
        }
        return line.Row.Id;
    }

    /// <summary>What was said is still right for what the author has written since.</summary>
    public void Confirm()
    {
        if (Selected is { Row: { State: "old" } row } && Language is { } language)
        {
            Selected.Row = row with { State = "done" };
            joins = null;
            turn++;
            waiting.Add((language.Language, Selected, "text", row.Text));
            _ = WriteAsync();
            Changed?.Invoke();
        }
    }

    /// <summary>Begins with what the author wrote.</summary>
    public void TakeOwn()
    {
        if (Selected is { } line)
        {
            Write(line, "text", line.Row.Own);
            Changed?.Invoke();
        }
    }

    /// <summary>What was written a moment ago is not counted by the engine yet.</summary>
    private static bool IsOpen(TranslationRow row) => row.State == "old" || (row.State == "missing"
        && ((row.Own.Trim().Length > 0 && row.Text.Trim().Length == 0) || (row.OwnAlt.Trim().Length > 0 && row.AltText.Trim().Length == 0)));

    /// <summary>Goes to the next text that is not done, after the last one to the first.</summary>
    public void Next()
    {
        var at = Selected is null ? -1 : all.IndexOf(Selected);
        var next = Enumerable.Range(1, all.Count).Select(step => all[(at + step + all.Count) % all.Count])
            .FirstOrDefault(line => line != Selected && IsOpen(line.Row));
        if (next is null)
        {
            Notice = Words.Get("Translate.AllDone");
            return;
        }
        Choose(next);
        Fill();
        Asked?.Invoke("write");
    }

    public bool Can(string what) => what switch
    {
        "follow" => all.Count > 0,
        "menu" => true,
        _ => false,
    };

    public void Do(string what)
    {
        if (!Can(what))
        {
            return;
        }
        if (what == "follow")
        {
            Confirm();
            Next();
        }
        else
        {
            Asked?.Invoke(what);
        }
    }

    // --- Languages ---

    private static JsonObject Translate(string language, params JsonNode[] texts) =>
        new() { ["do"] = "translate", ["language"] = language, ["texts"] = new JsonArray(texts) };

    private async Task<bool> RunAsync(JsonObject command)
    {
        try
        {
            await Services.Commands.DispatchAsync(new EngineCommand(command));
            Notice = null;
            return true;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return false;
        }
    }

    private async Task<T?> AskAsync<T>(Func<IProject, Task<T>> ask)
        where T : class
    {
        try
        {
            return await ask(Services.Project);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
            return null;
        }
    }

    /// <summary>Somebody was brought to a language, for what is left to do in it.</summary>
    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Translations, id => Languages.Any(one => $"language:{one.Language}" == id)) is { } subject)
        {
            (Query, Filter) = ("", TranslationFilter.All);
            Go(subject.Id["language:".Length..]);
        }
    }

    public void Go(string language)
    {
        if (Languages.FirstOrDefault(one => one.Language == language) is { } there && there.Language != Language?.Language)
        {
            lines.Clear();
            all = [];
            (Selected, Language, joins) = (null, there, null);
            // Nobody writes at what is still seen of the one before.
            Fill();
            Later(TimeSpan.Zero);
        }
    }

    /// <summary>The languages, and what can be done with the one that is open.</summary>
    public IReadOnlyList<Offer> LanguageOffers() =>
    [
        .. Languages.Select(one => new Offer(
            one == Language ? "Check" : "", one.IsFirst ? Words.Get("Translate.First", one.Name) : $"{one.Name}  %{one.Percent}", "", () => Go(one.Language))),
        new Offer("Plus", Words.Get("Translate.Add"), "", AskForLanguage),
    ];

    public IReadOnlyList<Offer> Offers()
    {
        var offers = new List<Offer> { new("Plus", Words.Get("Translate.Add"), "", AskForLanguage) };
        if (Language is { IsFirst: false } now)
        {
            offers.Add(new Offer("Save", Words.Get("Translate.Export"), "", () => Asked?.Invoke("export")));
        }
        offers.Add(new Offer("Down", Words.Get("Translate.Import"), "", () => Asked?.Invoke("import")));
        offers.AddRange(Tables().Select(file => new Offer("Down", $"{Words.Get("Translate.Here")}: {Path.GetFileName(file)}", "", () => _ = TakeAsync(file))));
        offers.Add(new Offer("Search", Words.Get("Translate.Trial"), "", () => _ = TryAsync()));
        if (Languages.FirstOrDefault(one => one.IsFirst) is not null)
        {
            offers.Add(new Offer("Book", Words.Get("Translate.WriteIn"), "", () => Pick("Translate.WriteIn", code => _ = RunAsync(new JsonObject { ["do"] = "write_in", ["language"] = code }), all: true)));
        }
        if (Language is { IsFirst: false } own)
        {
            offers.Add(new Offer(own.IsShown ? "EyeOff" : "Eye", Words.Get(own.IsShown ? "Translate.Hide" : "Translate.Show"), "", () => _ = ShowAsync(own)));
            offers.Add(new Offer("Trash", Words.Get("Translate.Remove", own.Name), "", () => _ = RunAsync(new JsonObject { ["do"] = "remove_language", ["language"] = own.Language }), IsDanger: true));
        }
        return offers;
    }

    /// <summary>Lets somebody choose a language that the game does not have yet; the first one is that of the author.</summary>
    public void AskForLanguage() => Pick(IsUnsaid ? "Translate.PickFirst" : "Translate.Pick", null, all: false);

    private void Pick(string hint, Action<string>? take, bool all)
    {
        IEnumerable<PaletteItem> Find(string query)
        {
            query = query.Trim();
            var there = all ? [] : Languages.Select(one => one.Language).ToHashSet();
            var fitting = known.Where(one => !there.Contains(one.Language) && (Words.Fold(one.Name).Contains(Words.Fold(query), StringComparison.Ordinal)
                || one.Language.StartsWith(query, StringComparison.OrdinalIgnoreCase) || NameHere(one.Language).Contains(Words.Fold(query), StringComparison.Ordinal))).ToList();
            foreach (var one in fitting)
            {
                yield return new PaletteItem("Translate", one.Name, one.Language, "", () => Take(one.Language, null));
            }
            // Any other language there is, and those that somebody makes up: a code, and what it calls itself.
            var (code, name) = query.Split(' ', 2) is [var first, var rest] ? (first, rest.Trim()) : (query, "");
            if (code.Length is >= 2 and <= 35 && code.All(letter => char.IsAsciiLetterOrDigit(letter) || letter is '-' or '_') && fitting.All(one => one.Language != code))
            {
                yield return new PaletteItem("Plus", Words.Get("Translate.Other", name.Length > 0 ? name : code), code, "", () => Take(code, name.Length > 0 ? name : null));
            }
        }
        void Take(string code, string? name)
        {
            if (take is not null)
            {
                take(code);
            }
            else
            {
                _ = AddAsync(code, name);
            }
        }
        Services.Events.Publish(new PickAsked(new ChoiceList(Words.Get(hint), Find, () => { })));
    }

    /// <summary>What people who use the editor call a language, as far as the system knows it.</summary>
    private static string NameHere(string code)
    {
        try
        {
            return Words.Fold(System.Globalization.CultureInfo.GetCultureInfo(code).DisplayName);
        }
        catch (System.Globalization.CultureNotFoundException)
        {
            return "";
        }
    }

    public async Task AddAsync(string code, string? name)
    {
        if (await RunAsync(new JsonObject { ["do"] = "add_language", ["language"] = code, ["name"] = name }))
        {
            await OpenAsync(code);
        }
    }

    private static bool IsSame(string one, string other) =>
        string.Equals(one.Replace('_', '-'), other.Replace('_', '-'), StringComparison.OrdinalIgnoreCase);

    /// <summary>Opens a language that is there since a moment ago.</summary>
    private async Task OpenAsync(string code)
    {
        if (await AskAsync(project => project.LanguagesAsync()) is { } answer && !IsClosed)
        {
            Languages = answer.Languages;
            var same = Languages.FirstOrDefault(one => IsSame(one.Language, code));
            Go(same?.Language ?? "");
        }
    }

    /// <summary>Players can choose it, or cannot yet.</summary>
    private Task ShowAsync(GameLanguage language)
    {
        var shown = Languages.Where(one => one.Language == language.Language ? !one.IsShown : one.IsShown).Select(one => (JsonNode)one.Language);
        return RunAsync(new JsonObject { ["do"] = "set", ["target"] = game ?? ProjectFile, ["path"] = "/languages", ["value"] = new JsonArray([.. shown]) });
    }

    /// <summary>Makes the language that shows what does not fit, or makes it anew.</summary>
    public async Task TryAsync()
    {
        const string Code = TrialLanguage.Code;
        if (!Languages.Any(one => one.IsFirst))
        {
            Notice = Words.Get("Translate.FirstMissing");
            return;
        }
        if (!await RunAsync(new JsonObject { ["do"] = "name_texts" }))
        {
            return;
        }
        var commands = new JsonArray();
        if (Languages.All(one => one.Language != Code))
        {
            commands.Add(new JsonObject { ["do"] = "add_language", ["language"] = Code, ["name"] = Words.Get("Translate.TrialName") });
            // Players never see it.
            var shown = Languages.Where(one => one.IsShown).Select(one => (JsonNode)one.Language);
            commands.Add(new JsonObject { ["do"] = "set", ["target"] = game ?? ProjectFile, ["path"] = "/languages", ["value"] = new JsonArray([.. shown]) });
        }
        if (await AskAsync(project => project.TranslationsAsync(Code)) is not { } rows)
        {
            return;
        }
        commands.Add(Translate(Code, [.. rows.Where(row => row.Id is not null).Select(row => new JsonObject
        {
            ["id"] = row.Id,
            ["text"] = row.Own.Length > 0 ? TrialLanguage.Of(row.Own) : null,
            ["alt_text"] = row.OwnAlt.Length > 0 ? TrialLanguage.Of(row.OwnAlt) : null,
        })]));
        if (await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "translate", ["commands"] = commands }))
        {
            await OpenAsync(Code);
        }
    }

    // --- Tables for others ---

    /// <summary>What the file is called, such as <c>Fener-de.csv</c>.</summary>
    public async Task<(string Name, string Text)?> ExportAsync()
    {
        if (Language is not { } language || !await RunAsync(new JsonObject { ["do"] = "name_texts" }))
        {
            return null;
        }
        var rows = await AskAsync(project => project.TranslationsAsync(language.Language));
        var name = (await AskAsync(project => project.OutlineAsync()))?.Project?.Name ?? "";
        var kept = string.Concat(name.Select(letter => char.IsLetterOrDigit(letter) ? letter : '-')).Trim('-');
        return rows is null ? null : ($"{(kept.Length > 0 ? kept : "rowl")}-{language.Language}.csv", TranslationSheet.Write(language.Language, rows));
    }

    /// <summary>The tables that lie in the folder of the project, as when a translator works in the same place.</summary>
    private IReadOnlyList<string> Tables()
    {
        try
        {
            return [.. Directory.EnumerateFiles(Services.Project.Folder, "*.csv").Order(StringComparer.Ordinal)];
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return [];
        }
    }

    private async Task TakeAsync(string file)
    {
        try
        {
            await ImportAsync(new FileInfo(file).Length <= LongestTable ? await File.ReadAllTextAsync(file) : "");
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Tell(error);
        }
    }

    /// <summary>Takes what somebody sent back into the language that it is in.</summary>
    public async Task ImportAsync(string text)
    {
        if (TranslationSheet.Read(text) is not { } sheet)
        {
            Notice = Words.Get("Translate.NoTable");
            return;
        }
        var code = sheet.Language ?? Language?.Language;
        if (code is null || !Languages.Any(one => one.IsFirst))
        {
            Notice = Words.Get("Translate.FirstMissing");
            return;
        }
        var isThere = Languages.Any(one => IsSame(one.Language, code));
        if (await AskAsync(project => project.TranslationsAsync(code)) is not { } rows)
        {
            return;
        }
        var changes = TranslationSheet.Changes(sheet, rows, out var unknown);
        var count = changes.Count;
        var commands = new JsonArray();
        if (!isThere)
        {
            commands.Add(new JsonObject { ["do"] = "add_language", ["language"] = code });
        }
        if (count > 0)
        {
            commands.Add(new JsonObject { ["do"] = "translate", ["language"] = code, ["texts"] = changes });
        }
        if (commands.Count > 0 && !await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "translate", ["commands"] = commands }))
        {
            return;
        }
        await OpenAsync(code);
        Notice = Words.Get(unknown > 0 ? "Translate.TakenSome" : "Translate.Taken", count, unknown);
    }
}
