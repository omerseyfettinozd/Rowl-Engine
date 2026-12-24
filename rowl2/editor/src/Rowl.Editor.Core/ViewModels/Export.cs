// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Exporting;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Makes a game that players get.</summary>
public sealed partial class ExportViewModel : PanelViewModel
{
    private readonly HashSet<string> chosen = [];
    private string? project;
    private int turn;
    private int settled;
    private bool wantsAnyway;

    public ExportViewModel(IEditorServices services)
        : base(services)
    {
        On<ProjectChanged>(_ => Read());
        Services.Issues.Changed += OnIssues;
        Room.PropertyChanged += OnRoom;
        Read();
    }

    [ObservableProperty]
    public partial string Name { get; private set; } = "";

    [ObservableProperty]
    public partial string Version { get; private set; } = "";

    /// <summary>What phones know the game by; the one that the engine makes if nobody chose one.</summary>
    [ObservableProperty]
    public partial string AppId { get; private set; } = "";

    /// <summary>Whether somebody chose it.</summary>
    [ObservableProperty]
    public partial bool HasOwnAppId { get; private set; }

    /// <summary>The picture of the game: an asset.</summary>
    [ObservableProperty]
    public partial string? Icon { get; private set; }

    /// <summary>Whether players can add only mods of this author.</summary>
    [ObservableProperty]
    public partial bool OnlyOwnMods { get; private set; }

    [ObservableProperty]
    public partial IReadOnlyList<ExportTarget> Targets { get; private set; } = [];

    /// <summary>What was written cannot be used.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(Notice))]
    private partial string? Refusal { get; set; }

    /// <summary>Mistakes that the editor knows without playing.</summary>
    [ObservableProperty]
    public partial int KnownMistakes { get; private set; }

    /// <summary>Makes the games, also while this panel is closed.</summary>
    private ExportRoom Room => Services.Exports;

    /// <summary>The system that a game is made for now.</summary>
    public ExportTarget? Now => Room.Now;

    public string Step => Room.Step;

    public double? Progress => Room.Progress;

    public string? Notice => Refusal ?? Room.Notice;

    public IReadOnlyList<ExportMistake> Mistakes => Room.Mistakes;

    public IReadOnlyList<ExportedGame> Made => Room.Made;

    public bool IsBusy => Room.IsBusy;

    /// <summary>Whether there is a secret that the author should keep a copy of.</summary>
    public bool HasKey => File.Exists(KeyFile);

    /// <summary>Whether the last try was given up because of mistakes.</summary>
    public bool IsWarned => !IsBusy && (Mistakes.Count > 0 || wantsAnyway);

    public string Folder => Services.Places.Out;

    /// <summary>Whether the author can go to that folder.</summary>
    public bool IsOpen => Services.Places.IsOpen;

    /// <summary>Another computer or phone of the author may have made games already.</summary>
    public async Task TakeKeyAsync(Stream copy)
    {
        Refusal = await Services.Places.TakeKeyAsync(copy) ? null : Words.Get("Export.NoKey");
        Everything();
    }

    /// <summary>Something did not work outside of the engine.</summary>
    public void Tell(Exception error)
    {
        ArgumentNullException.ThrowIfNull(error);
        Activity.Note(error);
        Refusal = Words.Get("Export.Error.write", error.Message);
        Everything();
    }

    public string KeyFile => Services.Places.Key;

    public string? IconFile => Icon is { } asset ? AssetEntry.FileOf(Services.Project.Folder, asset) : null;

    public bool CanStart => !IsBusy && Targets.Any(one => one.IsThere && chosen.Contains(one.Id));

    /// <summary>Everything that was asked has been answered.</summary>
    public bool IsSettled => settled == turn;

    public bool IsChosen(ExportTarget target) => chosen.Contains(target.Id);

    public void Toggle(ExportTarget target)
    {
        if (!target.IsThere || IsBusy)
        {
            return;
        }
        if (!chosen.Remove(target.Id))
        {
            chosen.Add(target.Id);
        }
        Everything();
    }

    public void MoveTo(string folder)
    {
        Services.Places.Move(folder);
        OnPropertyChanged(nameof(Folder));
    }

    /// <summary>Only what this author signed can be added by players.</summary>
    public Task SetOnlyOwnModsAsync(bool only) => only == OnlyOwnMods ? Task.CompletedTask : WriteAsync(project, "/only_own_mods", only ? true : null);

    public Task RenameAsync(string name) => string.IsNullOrWhiteSpace(name) ? Again() : SetAsync("/name", name.Trim(), Name);

    public Task SetVersionAsync(string version) => string.IsNullOrWhiteSpace(version) ? Again() : SetAsync("/version", version.Trim(), Version);

    /// <summary>Phones take only some names. Nothing goes back to the one that the engine makes.</summary>
    public Task SetAppIdAsync(string id)
    {
        id = id.Trim();
        if (id.Length > 0 && !(id.Length <= 150 && GoodId().IsMatch(id)))
        {
            Refusal = Words.Get("Export.Error.app_id");
            return Again();
        }
        return id == AppId ? Again() : SetAsync("/app_id", id.Length > 0 ? id : null, HasOwnAppId ? AppId : null);
    }

    public Task SetIconAsync(string? asset) => SetAsync("/icon", asset, Icon);

    /// <summary>Lets the author choose one of the pictures of the project.</summary>
    public async void PickIcon()
    {
        IReadOnlyList<AssetEntry> all;
        try
        {
            all = await Services.Project.AssetsAsync();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return;
        }
        if (IsClosed)
        {
            return;
        }
        var pictures = all.Where(one => one.Kind == "image").ToList();
        Services.Events.Publish(new PickAsked(new ChoiceList(
            Words.Get(pictures.Count > 0 ? "Export.PickIcon" : "Inspector.NothingToPick"),
            query => pictures.Where(one => one.Asset.Contains(query, StringComparison.CurrentCultureIgnoreCase))
                .Select(one => new PaletteItem("Image", one.Name, one.Folder, "", () => _ = SetIconAsync(one.Asset))
                {
                    Picture = AssetEntry.FileOf(Services.Project.Folder, one.Asset),
                }),
            () => { })));
    }

    /// <summary>Makes a game for every system that is chosen. With mistakes only if it is wanted <paramref name="anyway"/>.</summary>
    public void Start(bool anyway = false)
    {
        if (!CanStart)
        {
            return;
        }
        Refusal = null;
        Room.Forget();
        wantsAnyway = KnownMistakes > 0 && !anyway;
        if (!wantsAnyway)
        {
            Room.Start([.. Targets.Where(one => one.IsThere && IsChosen(one))], !anyway);
        }
        Everything();
    }

    /// <summary>The author does not want it any more.</summary>
    public void Stop() => Room.Stop();

    /// <summary>Where a browser on this device finds a game that was made for browsers.</summary>
    public Uri Show(ExportedGame game) => Room.Show(game);

    public void ShowMistakes() => Services.Events.Publish(new PanelAsked(BuiltInPanels.Issues));

    public void Go(ExportMistake mistake)
    {
        if (mistake.Scene is { } scene)
        {
            Services.Selection.SelectScene(scene);
            Services.Events.Publish(new PanelAsked(BuiltInPanels.Script));
        }
    }

    public override void Dispose()
    {
        Services.Issues.Changed -= OnIssues;
        comparing++;
        Room.PropertyChanged -= OnRoom;
        base.Dispose();
    }

    [GeneratedRegex("^[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)+$", RegexOptions.CultureInvariant)]
    private static partial Regex GoodId();

    private void OnRoom(object? sender, PropertyChangedEventArgs what)
    {
        OnPropertyChanged(what);
        if (what.PropertyName is nameof(IsBusy) or nameof(Mistakes))
        {
            Everything();
        }
    }

    private void OnIssues()
    {
        KnownMistakes = Services.Issues.Mistakes;
        if (KnownMistakes == 0 && wantsAnyway)
        {
            wantsAnyway = false;
            Everything();
        }
    }

    private void Everything()
    {
        OnPropertyChanged(nameof(IsBusy));
        OnPropertyChanged(nameof(IsWarned));
        OnPropertyChanged(nameof(CanStart));
    }

    /// <summary>What was written cannot be used; the boxes show again what there is.</summary>
    private Task Again()
    {
        OnPropertyChanged(nameof(Name));
        return Task.CompletedTask;
    }

    /// <remarks>Without the spaces around it, it may be what was there.</remarks>
    private Task SetAsync(string path, string? value, string? before) => value == before ? Again() : WriteAsync(project, path, value);

    private async Task WriteAsync(string? target, string path, JsonNode? value)
    {
        if (target is null)
        {
            await Again();
            return;
        }
        Refusal = null;
        var command = new JsonObject { ["do"] = value is null ? "unset" : "set", ["target"] = target, ["path"] = path };
        if (value is not null)
        {
            command["value"] = value;
        }
        try
        {
            await Services.Commands.DispatchAsync(new EngineCommand(command));
        }
        catch (BridgeException error)
        {
            Refusal = ViewModels.Mistakes.InWords(error);
            await Again();
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private async void Read()
    {
        var own = ++turn;
        try
        {
            var outline = await Services.Project.OutlineAsync();
            if (own != turn)
            {
                return;
            }
            project = outline.Project?.Id;
            var written = project is null ? null : await Services.Project.WrittenAsync(project);
            try
            {
                await Services.Places.Prepare();
            }
            catch (Exception error) when (error is IOException or UnauthorizedAccessException)
            {
                Tell(error);
            }
            if (IsClosed || own != turn)
            {
                return;
            }
            var about = await Services.Project.ExportAsync(new JsonObject { ["export"] = "about", ["players"] = Services.Places.Players });
            if (IsClosed || own != turn)
            {
                return;
            }
            await ReadModAsync(own);
            if (IsClosed || own != turn)
            {
                return;
            }
            var there = (about?["targets"] as JsonArray ?? []).Select(one => (string?)one).ToHashSet();
            var isFirst = Targets.Count == 0;
            var targets = new[] { ("setup", "Desktop"), ("windows", "Folder"), ("linux", "Terminal"), ("android", "Phone"), ("play", "Bag"), ("web", "Globe"), ("macos", "Desktop"), ("ios", "Phone"), ("update", "Refresh"), ("mod", "Puzzle") }
                .Where(one => (one.Item1 == "mod") == IsMod)
                // Their players can only be made on a Mac, so few authors have them.
                .Where(one => one.Item1 is not ("macos" or "ios") || there.Contains(one.Item1))
                .Select(one => new ExportTarget(one.Item1, one.Item2, there.Contains(one.Item1))).ToList();
            if (!Targets.SequenceEqual(targets))
            {
                Targets = targets;
            }
            if (isFirst && (targets.Find(one => one is { IsThere: true, Id: "android" } && !IsOpen) ?? targets.Find(one => one is { IsThere: true, Id: not "update" })) is { } first)
            {
                chosen.Add(first.Id);
            }
            (Name, Version) = ((string?)written?["name"] ?? "", (string?)written?["version"] ?? "");
            (Icon, HasOwnAppId) = ((string?)written?["icon"], written?["app_id"] is not null);
            OnlyOwnMods = written?["only_own_mods"] is JsonValue only && only.TryGetValue(out bool isOnly) && isOnly;
            AppId = (string?)written?["app_id"] ?? (string?)about?["app_id"] ?? "";
            Everything();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
        }
        if (own == turn)
        {
            settled = own;
        }
        OnIssues();
    }
}
