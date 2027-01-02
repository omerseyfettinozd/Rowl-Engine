// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Something with a picture that is made of layers: a character, or one of its expressions.</summary>
/// <param name="Id">The id of the character, or the name of the expression; empty for how the character always is.</param>
/// <param name="Key">Another one when it looks different.</param>
public sealed record CastTile(string Id, string Name, string Detail, string Key, IReadOnlyList<Look> Looks, string Color = "")
{
    public bool Equals(CastTile? other) => other is not null && (Id, Name, Detail, Key, Color) == (other.Id, other.Name, other.Detail, other.Key, other.Color);

    public override int GetHashCode() => HashCode.Combine(Id, Name, Key);
}

/// <summary>A layer in the expression that is seen.</summary>
/// <param name="Detail">What the expression does with it.</param>
public sealed record LayerTile(int At, string Name, LayerState State, string Image, string Detail);

/// <summary>Which of its lists somebody is in.</summary>
public enum CastList
{
    Characters,
    Expressions,
    Layers,
}

/// <summary>What the preview shows.</summary>
public enum CastMode
{
    Calm,
    Speaking,

    /// <summary>Somebody else speaks.</summary>
    Quiet,
}

/// <summary>The characters of the project with any number of layers and expressions. Their values are in the inspector.</summary>
public sealed partial class CharactersViewModel : PanelViewModel, IDoes
{
    private readonly NewObjects maker;
    private Dictionary<string, CharacterSheet> sheets = [];
    private IReadOnlyList<CharacterEntry> entries = [];
    private string? wanted;
    private bool reading;
    private int imports;
    private Task running = Task.CompletedTask;
    private bool stale;

    /// <summary>The character that is seen.</summary>
    [ObservableProperty]
    public partial CharacterSheet? Current { get; private set; }

    /// <summary>The expression that is seen; empty for how the character always is.</summary>
    [ObservableProperty]
    public partial string Expression { get; private set; } = "";

    /// <summary>The place of the selected layer.</summary>
    [ObservableProperty]
    public partial int? Layer { get; private set; }

    [ObservableProperty]
    public partial CastMode Mode { get; set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Files are on their way into the project.</summary>
    [ObservableProperty]
    public partial bool IsBusy { get; private set; }

    public CharactersViewModel(IEditorServices services)
        : base(services)
    {
        maker = new NewObjects(services, told => Notice = told, command => _ = PutAsync(command), () => IsClosed);
        On<ProjectChanged>(what =>
        {
            // One value of something else, such as an object of a scene, changes nobody here.
            if (what.Id is not { } id || sheets.ContainsKey(id))
            {
                Read();
            }
        });
        On<Returned>(_ => PicturesChanged?.Invoke());
        On<SubjectBrought>(_ => Arrive());
        Read();
    }

    public ObservableCollection<CastTile> Characters { get; } = [];

    /// <summary>The first one is how the character always is.</summary>
    public ObservableCollection<CastTile> Expressions { get; } = [];

    /// <summary>The front one first, as they are seen from above.</summary>
    public ObservableCollection<LayerTile> Layers { get; } = [];

    public CastList List { get; set; }

    public bool IsWriting { get; set; }

    /// <summary>Whether all that has changed is seen.</summary>
    public bool IsSettled => !reading;

    public bool IsEmpty => sheets.Count == 0;

    public Func<string, string> KeysOf => Services.KeysOf;

    /// <summary>What is to be seen in the preview.</summary>
    public IReadOnlyList<Look> Seen => Current?.Looks(Expression) ?? [];

    public Manner Manner => Current is not { } sheet ? Manner.Plain : Mode switch
    {
        CastMode.Speaking => sheet.Speaking,
        CastMode.Quiet => sheet.Quiet,
        _ => Manner.Plain,
    };

    /// <summary>Something is seen in another way, or something else is selected.</summary>
    public event Action? Changed;

    public event Action? PicturesChanged;

    /// <summary>The panel is asked for something that only it can do: rename, menu, import.</summary>
    public event Action<string>? Asked;

    public string FileOf(string asset) => AssetEntry.FileOf(Services.Project.Folder, asset);

    // --- What is there ---

    private async void Read()
    {
        stale = true;
        if (reading)
        {
            return;
        }
        reading = true;
        try
        {
            await ReadAllAsync();
        }
        finally
        {
            (reading, wanted) = (false, null);
        }
        if (!IsClosed)
        {
            Changed?.Invoke();
        }
    }

    private async Task ReadAllAsync()
    {
        while (stale && !IsClosed)
        {
            stale = false;
            try
            {
                var known = (await Services.Project.OutlineAsync()).Characters;
                var next = new Dictionary<string, CharacterSheet>();
                foreach (var (entry, written) in known.Zip(await Task.WhenAll(known.Select(one => WrittenAsync(one.Id)))))
                {
                    if (written is not null)
                    {
                        next[entry.Id] = new CharacterSheet(entry.Id, written);
                    }
                }
                if (!stale && !IsClosed)
                {
                    (entries, sheets) = (known, next);
                    Fill();
                }
            }
            catch (Exception error) when (error is BridgeException or ObjectDisposedException)
            {
                // What is shown stays. After a new start of the engine everything is read anew.
                break;
            }
        }
    }

    private async Task<JsonObject?> WrittenAsync(string id)
    {
        try
        {
            return await Services.Project.WrittenAsync(id) as JsonObject;
        }
        catch (BridgeException error) when (error.Code == BridgeError.NotFound)
        {
            // It was taken away while this asked.
            return null;
        }
    }

    private void Fill()
    {
        var order = StringComparer.CurrentCultureIgnoreCase;
        var all = sheets.Values.OrderBy(one => one.Name, order).ThenBy(one => one.Id, StringComparer.Ordinal).ToList();
        if (wanted is not null && sheets.TryGetValue(wanted, out var asked))
        {
            (Current, Expression, Layer, wanted) = (asked, "", null, null);
        }
        else
        {
            Current = Current is { } old && sheets.TryGetValue(old.Id, out var same) ? same : all.FirstOrDefault();
        }
        if (Expression.Length > 0 && Current?.Expressions.Contains(Expression) != true)
        {
            Expression = "";
        }
        if (Layer >= (Current?.LayerNames.Count ?? 0))
        {
            Layer = null;
        }
        Put(Characters, [.. all.Select(one => Tile(one.Id, one.Name, Words.Get("Character.Count", one.Expressions.Count, one.LayerNames.Count), one.Looks(), one.Color))]);
        FillCurrent();
        OnPropertyChanged(nameof(IsEmpty));
        Arrive();
    }

    private void Arrive()
    {
        if (Services.Selection.Take(BuiltInPanels.Characters, sheets.ContainsKey) is { } subject)
        {
            ChooseCharacter(subject.Id);
            if (Current is { } sheet && Enumerable.Range(0, sheet.LayerNames.Count).Where(at => CharacterCards.WayOf(sheet, at, "") == subject.Part).ToList() is [var layer])
            {
                ChooseExpression("");
                ChooseLayer(layer);
            }
        }
    }

    private static CastTile Tile(string id, string name, string detail, IReadOnlyList<Look> looks, string color = "") =>
        new(id, name, detail, string.Join('\n', looks.Select(look => $"{look} {string.Join('|', look.Talk)} {string.Join('|', look.Blink)}")), looks, color);

    private void FillCurrent()
    {
        Put(Expressions, Current is not { } sheet ? [] :
        [
            Tile("", Words.Get("Character.Always"), "", sheet.Looks()),
            .. sheet.Expressions.Select(name => Tile(name, name, "", sheet.Looks(name))),
        ]);
        Put(Layers, [.. (Current?.Layers(Expression) ?? []).Reverse().Select(one => new LayerTile(
            one.At, one.Name, one.State, one.Look?.Image ?? "", Expression.Length > 0 ? Words.Get($"Character.State.{one.State}") : one.Look is null ? Words.Get("Character.NoImage") : ""))]);
        Changed?.Invoke();
    }

    /// <summary>Only what is different changes.</summary>
    private static void Put<T>(ObservableCollection<T> list, IReadOnlyList<T> next)
    {
        for (var at = 0; at < next.Count; at++)
        {
            if (at == list.Count)
            {
                list.Add(next[at]);
            }
            else if (!EqualityComparer<T>.Default.Equals(list[at], next[at]))
            {
                list[at] = next[at];
            }
        }
        while (list.Count > next.Count)
        {
            list.RemoveAt(list.Count - 1);
        }
    }

    // --- What is selected ---

    public void ChooseCharacter(string id)
    {
        if (Current?.Id != id && sheets.TryGetValue(id, out var sheet))
        {
            (Current, Expression, Layer, Notice, wanted) = (sheet, "", null, null, null);
            FillCurrent();
        }
        Tell();
    }

    public void ChooseExpression(string name)
    {
        if (Expression != name && (name.Length == 0 || Current?.Expressions.Contains(name) == true))
        {
            (Expression, Notice) = (name, null);
            FillCurrent();
        }
        Tell();
    }

    public void ChooseLayer(int? at)
    {
        if (at is null || (at >= 0 && at < Current?.LayerNames.Count))
        {
            Layer = at;
            Changed?.Invoke();
            Tell();
        }
    }

    /// <summary>The inspector shows what is selected here from now on.</summary>
    public void Tell()
    {
        if (Current is { } sheet)
        {
            Services.Selection.SelectSubject(new Subject(sheet.Id, Layer is { } at ? CharacterCards.WayOf(sheet, at, Expression) : ""));
        }
    }

    // --- What can be done ---

    private async Task<EngineCommand?> RunAsync(JsonObject command)
    {
        var done = new EngineCommand(command);
        try
        {
            Notice = null;
            await Services.Commands.DispatchAsync(done);
            return done;
        }
        catch (BridgeException error)
        {
            Notice = error.Code == BridgeError.Refused ? Words.Get("Character.Refused") : Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
        return null;
    }

    private async Task<bool> RunAsync(string label, IReadOnlyList<JsonObject> commands) =>
        commands.Count > 0 && await RunAsync(new JsonObject { ["do"] = "many", ["label"] = label, ["commands"] = new JsonArray([.. commands]) }) is not null;

    private async Task PutAsync(JsonObject command)
    {
        if (await RunAsync(command) is { Made: [var first, ..] })
        {
            Services.Selection.SelectObject(first);
            Services.Events.Publish(new PanelAsked(BuiltInPanels.Scene));
        }
    }

    private static JsonObject SetTo(string id, string path, JsonNode? value) =>
        new() { ["do"] = "set", ["target"] = id, ["path"] = path, ["value"] = value };

    private static JsonObject Asset(string name, string image) => new() { ["name"] = name, ["image"] = image };

    /// <summary>A new character that waits for its name.</summary>
    public async Task AddCharacterAsync()
    {
        var name = CharacterSheet.Free(Words.Get("Character.New"), entries.Select(one => one.Name));
        if (await RunAsync(new JsonObject { ["do"] = "add_file", ["kind"] = "character", ["name"] = name }) is { Made: [var id, ..] })
        {
            await SeeAsync(id);
            if (Current?.Id == id)
            {
                Asked?.Invoke("rename");
            }
        }
    }

    private async Task SeeAsync(string id)
    {
        (wanted, List) = (id, CastList.Characters);
        await WaitAsync();
        Tell();
    }

    /// <summary>Until all that was done is seen. What tells of it may come later than the answer to a command.</summary>
    private async Task WaitAsync()
    {
        Read();
        while (reading && !IsClosed)
        {
            await Task.Delay(5);
        }
    }

    public async Task AddExpressionAsync()
    {
        if (Current is not { } sheet)
        {
            return;
        }
        var name = CharacterSheet.Free(Words.Get("Character.NewExpression"), sheet.Expressions);
        if (await RunAsync(SetTo(sheet.Id, $"/expressions/{Json.Step(name)}", new JsonObject())) is not null)
        {
            await WaitAsync();
            if (Current?.Id == sheet.Id)
            {
                List = CastList.Expressions;
                ChooseExpression(name);
                Asked?.Invoke("rename");
            }
        }
    }

    public async Task AddLayerAsync()
    {
        if (Current is not { } sheet)
        {
            return;
        }
        var name = CharacterSheet.Free(Words.Get("Character.NewLayer"), sheet.LayerNames);
        if (await RunAsync(new JsonObject { ["do"] = "insert", ["target"] = sheet.Id, ["path"] = "/layers", ["value"] = new JsonObject { ["name"] = name } }) is not null)
        {
            await WaitAsync();
            if (Current?.Id == sheet.Id)
            {
                List = CastList.Layers;
                ChooseLayer(Current.LayerNames.Count - 1);
                Asked?.Invoke("rename");
            }
        }
    }

    /// <summary>Takes images into the project and uses them where they were dropped.</summary>
    public async Task ImportAsync(IReadOnlyList<string> paths, CastList where)
    {
        // They go where they were dropped, whatever is selected by the time they are there.
        var (sheet, layer) = (where == CastList.Characters ? null : Current, Layer);
        imports++;
        IsBusy = true;
        try
        {
            var done = await AssetImport.RunAsync(Services.Commands, paths, "", text => Notice = text);
            var told = AssetsViewModel.InWords(done);
            var images = (await Services.Project.AssetsAsync()).Where(one => one.Kind is "image" or "video").ToDictionary(one => one.Asset);
            await UseAsync([.. done.Assets.Where(images.ContainsKey)], where, done.Names, sheet, layer);
            Notice ??= told;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
        finally
        {
            imports--;
            IsBusy = imports > 0;
        }
    }

    /// <summary>
    /// Every image becomes a character, a layer of this one, or an expression in which the selected layer
    /// (without one the front layer) is this image.
    /// </summary>
    public Task UseAsync(IReadOnlyList<string> images, CastList where) =>
        UseAsync(images, where, new Dictionary<string, string>(), where == CastList.Characters ? null : Current, Layer);

    /// <param name="called">The names of those that just came from outside.</param>
    private async Task UseAsync(IReadOnlyList<string> images, CastList where, IReadOnlyDictionary<string, string> called, CharacterSheet? sheet, int? layerAt)
    {
        if (images.Count == 0 || IsClosed)
        {
            return;
        }
        string NameOf(string image)
        {
            var name = (called.GetValueOrDefault(image) ?? Path.GetFileNameWithoutExtension(image[(image.LastIndexOfAny(['/', ':']) + 1)..])).Replace(',', ' ').Replace('-', ' ').Replace('_', ' ').Trim();
            return name.Length > 0 ? name : image;
        }
        if (sheet is not null && !sheets.TryGetValue(sheet.Id, out sheet))
        {
            // The character is gone. The images are in the project all the same.
            return;
        }
        if (sheet is null)
        {
            var names = entries.Select(one => one.Name).ToList();
            var made = new List<JsonObject>();
            foreach (var image in images)
            {
                names.Add(CharacterSheet.Free(NameOf(image), names));
                made.Add(new JsonObject
                {
                    ["do"] = "add_file",
                    ["kind"] = "character",
                    ["name"] = names[^1],
                    ["data"] = new JsonObject { ["layers"] = new JsonArray(Asset(Words.Get("Character.Body"), image)) },
                });
            }
            if (await RunAsync(new JsonObject { ["do"] = "many", ["label"] = "add_file", ["commands"] = new JsonArray([.. made]) }) is { Made: [var first, ..] })
            {
                await SeeAsync(first);
            }
            return;
        }
        var commands = new List<JsonObject>();
        if (where == CastList.Layers)
        {
            var names = sheet.LayerNames.ToList();
            foreach (var image in images)
            {
                names.Add(CharacterSheet.Free(NameOf(image), names));
                commands.Add(new JsonObject { ["do"] = "insert", ["target"] = sheet.Id, ["path"] = "/layers", ["value"] = Asset(names[^1], image) });
            }
            if (await RunAsync("add_layer", commands))
            {
                await WaitAsync();
                if (Current?.Id == sheet.Id)
                {
                    List = CastList.Layers;
                    ChooseLayer(Current.LayerNames.Count - 1);
                }
            }
            return;
        }
        var layer = sheet.LayerNames.Count == 0 ? Words.Get("Character.Body") : sheet.LayerNames[Math.Min(layerAt ?? int.MaxValue, sheet.LayerNames.Count - 1)];
        if (sheet.LayerNames.Count == 0)
        {
            commands.Add(new JsonObject { ["do"] = "insert", ["target"] = sheet.Id, ["path"] = "/layers", ["value"] = Asset(layer, images[0]) });
        }
        var taken = sheet.Expressions.ToList();
        foreach (var image in images)
        {
            taken.Add(CharacterSheet.Free(NameOf(image), taken));
            commands.Add(SetTo(sheet.Id, $"/expressions/{Json.Step(taken[^1])}", new JsonObject { [layer] = image }));
        }
        if (await RunAsync("add_expression", commands))
        {
            await WaitAsync();
            if (Current?.Id == sheet.Id)
            {
                List = CastList.Expressions;
                ChooseExpression(taken[sheet.Expressions.Count]);
            }
        }
    }

    /// <summary>The name of what is selected, for the box in which it is written anew.</summary>
    public string? NameToWrite => List switch
    {
        CastList.Characters => Current?.Name,
        CastList.Expressions => Expression.Length > 0 ? Expression : null,
        _ => Layer is { } at && at < Current?.LayerNames.Count ? Current.LayerNames[at] : null,
    };

    /// <summary>Gives what is selected another name.</summary>
    public Task RenameAsync(string name) => Renaming()?.Invoke(name) ?? Task.CompletedTask;

    /// <summary>
    /// What gives another name to that which is selected now, whatever is selected by then. Whatever uses it
    /// knows the new name.
    /// </summary>
    public Func<string, Task>? Renaming()
    {
        if (Current is not { } sheet || NameToWrite is not { } old)
        {
            return null;
        }
        var (list, layer) = (List, Layer);
        return async name =>
        {
            name = name.Trim();
            if (name == old)
            {
                return;
            }
            if (name.Length == 0 || (list == CastList.Expressions && name.Contains(',', StringComparison.Ordinal)))
            {
                Notice = Words.Get("Character.BadName");
                return;
            }
            var command = list switch
            {
                CastList.Characters => SetTo(sheet.Id, "/name", name),
                CastList.Expressions => Rename(sheet, old, name),
                _ => new JsonObject { ["do"] = "rename_layer", ["character"] = sheet.Id, ["at"] = layer, ["to"] = name },
            };
            var isSeen = Current?.Id == sheet.Id && (list != CastList.Expressions || Expression == old);
            if (await RunAsync(command) is null || !isSeen || list == CastList.Characters)
            {
                return;
            }
            // The old name is gone, and with it what was selected.
            await WaitAsync();
            if (list == CastList.Expressions && Current?.Id == sheet.Id && Expression.Length == 0)
            {
                ChooseExpression(name);
            }
            else if (Current?.Id == sheet.Id)
            {
                Retell();
            }
        };
    }

    private static JsonObject Rename(CharacterSheet sheet, string from, string? to) =>
        new() { ["do"] = "rename_expression", ["character"] = sheet.Id, ["from"] = from, ["to"] = to };

    /// <summary>
    /// One after the other, so that keys that are pressed fast do not mean what was there before.
    /// </summary>
    private async void InTurn(Func<Task> work)
    {
        var (before, done) = (running, new TaskCompletionSource());
        running = done.Task;
        try
        {
            await before;
            if (!IsClosed)
            {
                await work();
            }
        }
        finally
        {
            done.SetResult();
        }
    }

    /// <summary>The inspector goes on with what is selected here, unless it shows something else by now.</summary>
    private void Retell()
    {
        if (Services.Selection.Subject is not null)
        {
            Tell();
        }
    }

    private void Remove()
    {
        var (list, id, name) = (List, Current?.Id, NameToWrite);
        InTurn(async () =>
        {
            // Pressed twice, it takes away one only.
            if (Current is not { } sheet || (List, sheet.Id, NameToWrite) != (list, id, name))
            {
                return;
            }
            switch (list)
            {
                case CastList.Characters:
                    await RunAsync(new JsonObject { ["do"] = "remove", ["ids"] = new JsonArray(sheet.Id) });
                    break;
                case CastList.Expressions when Expression.Length > 0:
                    await RunAsync(Rename(sheet, Expression, null));
                    break;
                case CastList.Layers when Layer is { } at
                    && await RunAsync(new JsonObject { ["do"] = "rename_layer", ["character"] = sheet.Id, ["at"] = at }) is not null && Current?.Id == sheet.Id:
                    Layer = null;
                    break;
            }
            await WaitAsync();
            Retell();
        });
    }

    private async void Duplicate()
    {
        if (Current is not { } sheet)
        {
            return;
        }
        if (List == CastList.Characters && await RunAsync(new JsonObject { ["do"] = "duplicate", ["ids"] = new JsonArray(sheet.Id) }) is { Made: [var id, ..] })
        {
            await SeeAsync(id);
        }
        else if (List == CastList.Expressions && Expression.Length > 0)
        {
            var name = CharacterSheet.Free(Expression, sheet.Expressions);
            if (await RunAsync(SetTo(sheet.Id, $"/expressions/{Json.Step(name)}", sheet.WrittenOf(Expression)?.DeepClone() ?? new JsonObject())) is not null)
            {
                await WaitAsync();
                if (Current?.Id == sheet.Id)
                {
                    ChooseExpression(name);
                }
            }
        }
    }

    /// <summary>Takes the selected layer nearer to the front or to the back.</summary>
    private void MoveLayer(int by)
    {
        var id = Current?.Id;
        InTurn(async () =>
        {
            if (Current is { } sheet && sheet.Id == id && Layer is { } at && at + by >= 0 && at + by < sheet.LayerNames.Count
                && await RunAsync(new JsonObject { ["do"] = "reorder", ["target"] = sheet.Id, ["path"] = "/layers", ["from"] = at, ["to"] = at + by }) is not null)
            {
                await WaitAsync();
                if (Current?.Id == id)
                {
                    ChooseLayer(at + by);
                }
            }
        });
    }

    /// <summary>Another image for the selected layer, in this expression or for all of them.</summary>
    public void TakeImage(string image)
    {
        if (Current is { } sheet && Layer is { } at)
        {
            var way = CharacterCards.WayOf(sheet, at, Expression);
            var isWhole = Expression.Length > 0 && sheet.Written(at, Expression) is not JsonObject;
            _ = RunAsync(SetTo(sheet.Id, isWhole ? way : way + "/image", image));
        }
    }

    public async void PickImage()
    {
        if (Current is not { } sheet || Layer is not { } layer)
        {
            return;
        }
        var expression = Expression;
        try
        {
            await UsesList.PickImageAsync(Services, () => IsClosed, told => Notice = told, image =>
            {
                if ((Current?.Id, Layer, Expression) == (sheet.Id, layer, expression))
                {
                    TakeImage(image.Asset);
                }
            });
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Nothing is to be chosen then.
        }
    }

    private void Hide()
    {
        if (Current is { } sheet && Layer is { } at && Expression.Length > 0)
        {
            _ = RunAsync(SetTo(sheet.Id, CharacterCards.WayOf(sheet, at, Expression), null));
        }
    }

    private void Same()
    {
        if (Current is { } sheet && Layer is { } at && sheet.Layers(Expression)[at].State != LayerState.Same)
        {
            _ = RunAsync(new JsonObject { ["do"] = "unset", ["target"] = sheet.Id, ["path"] = CharacterCards.WayOf(sheet, at, Expression) });
        }
    }

    private async void ShowUses()
    {
        if (Current is not { } sheet)
        {
            return;
        }
        var expression = List == CastList.Expressions && Expression.Length > 0 ? Expression : null;
        try
        {
            await UsesList.ShowAsync(Services, sheet.Id, expression ?? sheet.Name, () => IsClosed, expression);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
    }

    public IReadOnlyList<Offer> New() =>
    [
        new Offer("Person", Words.Get("Character.New"), "", () => _ = AddCharacterAsync()),
        .. Current is null ? Array.Empty<Offer>() :
        [
            new Offer("UserEdit", Words.Get("Character.NewExpression"), "", () => _ = AddExpressionAsync()),
            new Offer("Layers", Words.Get("Character.NewLayer"), "", () => _ = AddLayerAsync()),
        ],
    ];

    /// <summary>What can be done with what is selected in the list where somebody is.</summary>
    public IReadOnlyList<Offer> Offers()
    {
        Offer Own(string icon, string action, bool isDanger = false) => new(icon, Words.Get($"Action.{action}"), action, () => Do(action), IsDanger: isDanger);
        if (Current is not { } sheet)
        {
            return New();
        }
        var offers = new List<Offer>();
        void Usual()
        {
            foreach (var (icon, action) in new[] { ("Edit", "rename"), ("Plus", "duplicate"), ("Up", "move-up"), ("Down", "move-down") })
            {
                if (Can(action))
                {
                    offers.Add(Own(icon, action));
                }
            }
        }
        if (List == CastList.Layers)
        {
            if (Layer is { } at)
            {
                offers.Add(new Offer("Image", Words.Get("Character.PickImage"), "", PickImage));
                if (Expression.Length > 0)
                {
                    var state = sheet.Layers(Expression)[at].State;
                    if (state != LayerState.Hidden)
                    {
                        offers.Add(new Offer("EyeOff", Words.Get("Character.Hide", Expression), "", Hide));
                    }
                    if (state != LayerState.Same)
                    {
                        offers.Add(new Offer("Undo", Words.Get("Character.AsAlways"), "", Same));
                    }
                }
                Usual();
            }
            offers.Add(new Offer("Layers", Words.Get("Character.NewLayer"), "", () => _ = AddLayerAsync()));
        }
        else
        {
            if (Services.Selection.Scene is not null && entries.FirstOrDefault(one => one.Id == sheet.Id) is { } entry)
            {
                offers.Add(new Offer("Stage", Words.Get("Character.ToScene"), "", () => maker.AddCharacter(entry with { Expressions = Expression.Length > 0 ? [Expression] : [] })));
            }
            Usual();
            offers.Add(new Offer("Search", Words.Get("Assets.Uses"), "", ShowUses));
            offers.AddRange(List == CastList.Characters ? New().Take(1) : New().Skip(1).Take(1));
        }
        if (Can("remove"))
        {
            offers.Add(Own("Trash", "remove", isDanger: true));
        }
        return offers;
    }

    public bool Can(string what) => !IsWriting && what switch
    {
        "menu" => true,
        "rename" or "remove" => NameToWrite is not null,
        "duplicate" => List != CastList.Layers && NameToWrite is not null,
        // The front one is above.
        "move-up" => List == CastList.Layers && Layer < Current?.LayerNames.Count - 1,
        "move-down" => List == CastList.Layers && Layer > 0,
        _ => false,
    };

    public void Do(string what)
    {
        if (!Can(what))
        {
            return;
        }
        switch (what)
        {
            case "remove":
                Remove();
                break;
            case "duplicate":
                Duplicate();
                break;
            case "move-up":
                MoveLayer(1);
                break;
            case "move-down":
                MoveLayer(-1);
                break;
            default:
                Asked?.Invoke(what);
                break;
        }
    }
}
