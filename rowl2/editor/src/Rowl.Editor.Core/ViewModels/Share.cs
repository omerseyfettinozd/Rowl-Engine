// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sharing;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>How one side of a conflict is shown.</summary>
/// <param name="IsMissing">It is not there on that side.</param>
/// <param name="Picture">A file to show, for pictures.</param>
/// <param name="Color">Such as <c>#ff8800</c>, for colors.</param>
public sealed record ShareSide(string Text, bool IsMissing = false, string? Picture = null, string? Color = null);

/// <summary>Something that both changed.</summary>
/// <param name="Where">Such as <c>Harbour › Guard · Line 2 · Text</c>.</param>
/// <param name="Written">What somebody who writes their own begins with; null where nothing can be written.</param>
public sealed record ConflictRow(string Key, string Where, ShareSide Before, ShareSide Mine, ShareSide Theirs, string? Written);

/// <summary>Works on the project together with others.</summary>
public sealed partial class ShareViewModel : PanelViewModel
{
    private static readonly TimeSpan Pause = TimeSpan.FromMilliseconds(700);
    private IReadOnlyList<ComponentKind>? kinds;
    private int changes;
    private int shown;

    public ShareViewModel(IEditorServices services)
        : base(services)
    {
        Who = Room.Who;
        On<ProjectChanged>(_ => Later());
        On<HistoryChanged>(_ => Later());
        Room.PropertyChanged += OnRoom;
        _ = RowsAsync();
    }

    /// <summary>Goes on while this panel is closed.</summary>
    public ShareRoom Room => Services.Shares;

    // --- What somebody writes ---

    /// <summary>Where the common place is, as somebody writes it.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(Host), nameof(NeedsSecret), nameof(NeedsName), nameof(TokenPage), nameof(HasSecret))]
    public partial string Address { get; set; } = "";

    /// <summary>What the others see.</summary>
    [ObservableProperty]
    public partial string Who { get; set; } = "";

    /// <summary>The name at a server that the editor does not know.</summary>
    [ObservableProperty]
    public partial string Name { get; set; } = "";

    /// <summary>A new access token; empty keeps the one that is there.</summary>
    [ObservableProperty]
    public partial string Secret { get; set; } = "";

    [ObservableProperty]
    public partial bool IsSettingsOpen { get; set; }

    public string? Host => ShareAddress.HostOf(Address);

    public bool NeedsSecret => Host is not null;

    public bool NeedsName => Host is not null && ShareAddress.TokenPage(Host) is null;

    public Uri? TokenPage => ShareAddress.TokenPage(Host);

    /// <summary>Whether a token is kept for that server already.</summary>
    public bool HasSecret => Room.Keys.For(Address) is { Secret.Length: > 0 };

    partial void OnAddressChanged(string oldValue, string newValue)
    {
        // What was typed for one server is not for another one.
        if (ShareAddress.HostOf(oldValue) is { } before && before != ShareAddress.HostOf(newValue))
        {
            (Name, Secret) = ("", "");
        }
        if (ShareAddress.HostOf(oldValue) != ShareAddress.HostOf(newValue) && Room.Keys.For(newValue) is { } key)
        {
            Name = key.Name;
        }
    }

    // --- How it stands ---

    public bool IsConnected => Room.Address is not null;

    /// <summary>Whether a folder of this device can be a common place.</summary>
    public bool IsOpen => Services.Places.IsOpen;

    /// <summary>Whether nobody has said yet who they are; then their name is asked for before anything goes out.</summary>
    public bool AsksWho => Room.Keys.Who.Length == 0;

    /// <summary>Whether it is known what the others see; nothing is done without a name.</summary>
    public bool HasWho => !AsksWho || !string.IsNullOrWhiteSpace(Who);

    public string Waiting => Room.Files == 0 && Room.Unsent == 0 ? Words.Get("Share.Waiting.none")
        : string.Join(' ', new[]
        {
            Room.Files == 0 ? null : Words.Get("Share.Waiting.files", Room.Files),
            Room.Unsent == 0 ? null : Words.Get("Share.Waiting.unsent", Room.Unsent),
        }.OfType<string>());

    /// <summary>What a look found; null while nobody looked.</summary>
    public string? Coming => Room.Coming is not { } all ? null
        : all.Count == 0 ? Words.Get("Share.Coming.none")
        : all.Select(one => one.Who).Distinct().Count() == 1 ? Words.Get("Share.Coming.one", all[0].Who, all.Count)
        : Words.Get("Share.Coming.many", all.Count);

    /// <summary>What both changed.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<ConflictRow> Rows { get; private set; } = [];

    /// <summary>What the column of the other side is called.</summary>
    public string Theirs => Room.Conflicts?.From is [var one] ? Words.Get("Share.TheirsOf", Endings.Of(one)) : Words.Get("Share.Theirs");

    /// <summary>How many are left to decide.</summary>
    public int Left => Rows.Count(row => !Room.Answers.ContainsKey(row.Key));

    /// <summary>The answer to one of them: <c>mine</c>, <c>theirs</c>, <c>value</c> or nothing.</summary>
    public string? ChoiceOf(string key) => Room.Answers.GetValueOrDefault(key) switch
    {
        null => null,
        JsonObject => "value",
        var one => (string?)one,
    };

    /// <summary>What somebody wrote instead.</summary>
    public string? WrittenFor(string key) => (Room.Answers.GetValueOrDefault(key) as JsonObject)?["value"]?.GetValue<string>();

    public void Choose(string key, bool mine) => Room.Answer(key, JsonValue.Create(mine ? "mine" : "theirs"));

    public void Write(string key, string text) => Room.Answer(key, new JsonObject { ["value"] = text });

    public void ChooseAll(bool mine)
    {
        foreach (var row in Rows)
        {
            Choose(row.Key, mine);
        }
    }

    // --- What can be done ---

    /// <summary>The panel is seen: what is there is asked for, and what the others did.</summary>
    public async Task OpenedAsync()
    {
        await Room.RefreshAsync();
        if (IsClosed)
        {
            return;
        }
        ShowPlace();
        // Nothing goes out before somebody saw under which name.
        if (IsConnected && !AsksWho && Room.Conflicts is null)
        {
            await Room.LookAsync();
        }
    }

    public async Task ConnectAsync()
    {
        if (string.IsNullOrWhiteSpace(Address) || string.IsNullOrWhiteSpace(Who) || !await Room.BeginAsync(Address, Who, NeedsName ? Name : "", NeedsSecret ? Secret : ""))
        {
            return;
        }
        (Secret, IsSettingsOpen) = ("", false);
        ShowPlace();
        OnPropertyChanged(nameof(HasSecret));
        OnPropertyChanged(nameof(AsksWho));
        await Room.LookAsync();
    }

    /// <summary>The token of that server is not kept any more.</summary>
    public void ForgetSecret()
    {
        Room.Keys.Forget(Address);
        OnPropertyChanged(nameof(HasSecret));
    }

    public async Task LeaveAsync()
    {
        await Room.EndAsync();
        IsSettingsOpen = false;
    }

    public Task LookAsync()
    {
        Remember();
        return HasWho ? Room.LookAsync() : Task.CompletedTask;
    }

    public Task TakeAsync()
    {
        Remember();
        return HasWho ? Room.TakeAsync() : Task.CompletedTask;
    }

    public Task SendAsync()
    {
        Remember();
        return HasWho ? Room.SendAsync() : Task.CompletedTask;
    }

    public override void Dispose()
    {
        Room.PropertyChanged -= OnRoom;
        base.Dispose();
    }

    /// <summary>The name that was seen in its box is the one that goes out.</summary>
    private void Remember()
    {
        if (AsksWho && HasWho && Room.Address is { } address)
        {
            Room.Keys.Keep(Who, address, Room.Keys.For(address)?.Name ?? "", "");
            OnPropertyChanged(nameof(AsksWho));
        }
    }

    private void ShowPlace()
    {
        if (Room.Address is { } address)
        {
            Address = address;
            Name = Room.Keys.For(address)?.Name ?? Name;
        }
    }

    /// <summary>Somebody who writes changes what waits to be sent with every letter.</summary>
    private async void Later()
    {
        var own = ++changes;
        await Task.Delay(Pause);
        if (own == changes && !IsClosed && IsConnected && !Room.IsBusy)
        {
            await Room.RefreshAsync();
        }
    }

    private void OnRoom(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(Room.Conflicts))
        {
            _ = RowsAsync();
        }
        OnPropertyChanged(what.PropertyName);
    }

    private async Task RowsAsync()
    {
        var own = ++shown;
        if (Room.Conflicts is not { } asked)
        {
            Rows = [];
            return;
        }
        try
        {
            kinds ??= await Services.Project.TypesAsync();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Without them things keep the names that their files give them.
        }
        if (own == shown && !IsClosed)
        {
            Rows = [.. asked.All.Select(one => RowOf(one, asked.Others))];
        }
    }

    private ConflictRow RowOf(JsonObject one, IReadOnlyDictionary<string, string> others)
    {
        var (key, file, path) = ((string?)one["key"] ?? "", (string?)one["file"] ?? "", (string?)one["path"] ?? "");
        var isData = (bool?)one["is_data"] == true;
        var (before, mine, theirs) = (one["base"], one["mine"], one["theirs"]);
        var title = (string?)one["title"] is { Length: > 0 } called ? called : NameOf(file);
        var where = Trail([.. (one["trail"] as JsonArray)?.Select(step => (string?)step).OfType<string>() ?? []]);
        var isPicture = isData && Path.GetExtension(file).ToLowerInvariant() is ".png" or ".jpg" or ".jpeg" or ".webp" or ".gif" or ".bmp";
        string? Picture(JsonNode? side, string? there) => isPicture && side is not null && File.Exists(there) ? there : null;
        var written = isData ? null : Text(mine) ?? Text(theirs);
        return new(
            key,
            where.Length > 0 ? $"{title} › {where}" : title,
            SideOf(before, isData, path, Words.Get("Share.WasNot")),
            SideOf(mine, isData, path, Words.Get("Share.Gone")) with { Picture = Picture(mine, Path.Combine(Services.Project.Folder, file)) },
            SideOf(theirs, isData, path, Words.Get("Share.Gone")) with { Picture = Picture(theirs, others.GetValueOrDefault(key)) },
            written is null || (path.Length == 0 && Parts(written) is not null) ? null : written);
    }

    private static string? Text(JsonNode? node) => node is JsonValue value && value.TryGetValue<string>(out var text) ? text : null;

    /// <summary>A whole file that is told as text, such as one that was taken away on the other side.</summary>
    private static JsonNode? Parts(string text)
    {
        if (!text.TrimStart().StartsWith('{') && !text.TrimStart().StartsWith('['))
        {
            return null;
        }
        try
        {
            return JsonNode.Parse(text);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    private ShareSide SideOf(JsonNode? value, bool isData, string path, string missing)
    {
        if (value is null)
        {
            return new(missing, IsMissing: true);
        }
        switch (value)
        {
            case JsonValue when isData:
                var size = (long?)value ?? 0;
                return new(size < 1 << 20 ? Words.Get("Share.Size.kb", Math.Max(1, size >> 10))
                    : Words.Get("Share.Size.mb", (size / 1024.0 / 1024).ToString("0.0", CultureInfo.CurrentCulture)));
            case JsonValue when Text(value) is { } text:
                if (path.Length == 0 && Parts(text) is { } parts)
                {
                    return SideOf(parts, false, "-", missing);
                }
                return text.Length == 0 ? new(Words.Get("Share.Empty"), IsMissing: true)
                    : kinds?.FirstOrDefault(kind => kind.Type == text) is { } known ? new(Words.Get(known.Label))
                    : new(text, Color: ColorShape().IsMatch(text) ? text : null);
            case JsonValue when value.GetValueKind() is JsonValueKind.True or JsonValueKind.False:
                return new(Words.Get(value.GetValueKind() == JsonValueKind.True ? "History.Yes" : "History.No"));
            case JsonValue:
                return new(value.ToJsonString());
            case JsonArray list:
                return new(Words.Get("Share.Items", list.Count));
            case JsonObject thing:
                return new(Text(thing["title"]) ?? Text(thing["name"])
                    ?? (Text(thing["type"]) is { } type && kinds?.FirstOrDefault(kind => kind.Type == type) is { } of ? Words.Get(of.Label) : null)
                    ?? Words.Get("Share.Details", thing.Count));
            default:
                return new(value.ToJsonString());
        }
    }

    /// <summary>What a file is called that has no title of its own.</summary>
    private static string NameOf(string file) => file switch
    {
        "project.rowl.json" => Words.Get("Share.File.project"),
        "variables.json" => Words.Get("Panel.Variables"),
        "extras/achievements.json" => Words.Get("Panel.Achievements"),
        "extras/items.json" => Words.Get("Panel.Items"),
        "extras/chats.json" => Words.Get("Panel.Chats"),
        "extras/gallery.json" => Words.Get("Panel.Gallery"),
        "extras/music-room.json" => Words.Get("Panel.MusicRoom"),
        "extras/endings.json" => Words.Get("Panel.Endings"),
        "ui/theme.json" => Words.Get("Share.File.theme"),
        _ when file.StartsWith("locales/", StringComparison.Ordinal) => Words.Get("History.Locale", Path.GetFileNameWithoutExtension(file)),
        _ => Path.GetFileName(file),
    };

    /// <summary>The way to a value inside its file, the way the history tells it.</summary>
    private string Trail(IReadOnlyList<string> steps)
    {
        var where = new List<string>();
        ComponentKind? kind = null;
        IReadOnlyList<FieldSchema>? fields = null;
        for (var at = 0; at < steps.Count; at++)
        {
            var step = steps[at];
            switch (step.Length > 0 ? step[0] : ' ')
            {
                case '=':
                    where.Add(step[1..]);
                    break;
                case '@':
                    kind = kinds?.FirstOrDefault(one => one.Type == step[1..]);
                    where.Add(kind is null ? step[1..] : Words.Get(kind.Label));
                    break;
                case '#':
                    var item = Words.Get("History.Item", where.Count > 0 ? where[^1] : "", step[1..]).Trim();
                    if (where.Count > 0)
                    {
                        where.RemoveAt(where.Count - 1);
                    }
                    where.Add(item);
                    break;
                default:
                    // A thing in a list is named by itself.
                    if (at + 1 < steps.Count && steps[at + 1] is ['=' or '@', ..])
                    {
                        break;
                    }
                    if (step == "data" && kind is not null)
                    {
                        fields = kind.Fields;
                        break;
                    }
                    var field = fields?.FirstOrDefault(one => one.Name == step);
                    where.Add(field?.Label is { } label ? Words.Get(label) : Words.Has($"History.At.{step}") ? Words.Get($"History.At.{step}") : step);
                    fields = field?.Fields;
                    break;
            }
        }
        return string.Join(" · ", where);
    }

    [GeneratedRegex("^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$")]
    private static partial Regex ColorShape();
}
