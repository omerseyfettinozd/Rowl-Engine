// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Screens;
using Rowl.Editor.Core.Stage;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>The picture of the screen, and what somebody does in it.</summary>
public sealed partial class ScreensViewModel
{
    private const int LongestSide = 4096;

    /// <summary>Nothing can be made smaller than this in the picture.</summary>
    private const double Smallest = 8;

    private byte[] pixels = [];
    private (int Width, int Height) size;
    private bool drawing;
    private bool old;
    private JsonArray trials = [];
    private int writing;

    /// <summary>How far the keys take which part once what they did before is written.</summary>
    private readonly Dictionary<string, Spot> nudges = [];
    private bool nudging;
    private Hold? held;
    private string? scene;
    private string? line;

    /// <summary>Of a part that is seen more than once: which one somebody chose.</summary>
    private IReadOnlyList<int>? rows;

    /// <summary>Somebody holds a part.</summary>
    private sealed record Hold(ScreenPart Part, Grip Grip, Spot From, PlacedPart Own, PlacedPart Around)
    {
        public JsonObject Now { get; set; } = [];
    }

    /// <summary>The selected part looks as if a player was at it.</summary>
    [ObservableProperty]
    public partial bool Touches { get; set; }

    partial void OnTouchesChanged(bool value) => Redraw();

    /// <summary>How large the game is.</summary>
    public (double Width, double Height) Game { get; private set; } = (1920, 1080);

    public double Shape => Game.Width / Game.Height;

    public event Action<int, int, ReadOnlyMemory<byte>>? PictureReady;

    /// <summary>How many pictures were drawn.</summary>
    public int Drawn { get; private set; }

    /// <summary>Where the parts are, the front one last.</summary>
    public IReadOnlyList<PlacedPart> Areas { get; private set; } = [];

    /// <summary>What the screen can use, as it is in the picture.</summary>
    public JsonObject Values { get; private set; } = [];

    public bool IsHeld => held is not null;

    /// <summary>Whether everything is done and seen.</summary>
    public bool IsSettled => !drawing && !old && !stale && !IsHeld && writing == 0;

    public void Resize(int width, int height)
    {
        var wanted = (Math.Clamp(width, 0, LongestSide), Math.Clamp(height, 0, LongestSide));
        if (wanted != size)
        {
            size = wanted;
            Redraw();
        }
    }

    /// <summary>Another scene is behind it, or another line is said.</summary>
    private void Behind()
    {
        if (Services.Selection.Scene != scene || Services.Selection.Line != line)
        {
            Redraw();
        }
    }

    private async void Redraw()
    {
        old = true;
        if (drawing)
        {
            return;
        }
        drawing = true;
        while (old && !IsClosed)
        {
            old = false;
            await DrawAsync();
        }
        drawing = false;
    }

    private async Task DrawAsync()
    {
        try
        {
            if (stale)
            {
                await ReadAsync();
            }
            (scene, line) = (Services.Selection.Scene, Services.Selection.Line);
            var ((width, height), entry) = (size, Entry);
            if (width == 0 || height == 0 || entry is null || sheet is null || IsClosed)
            {
                return;
            }
            var bytes = width * height * 4;
            if (pixels.Length < bytes)
            {
                pixels = new byte[bytes];
            }
            var about = await Services.Project.DrawScreenAsync(Look(entry), width, height, pixels.AsMemory(0, bytes));
            if (IsClosed || entry != Entry)
            {
                old = true;
                return;
            }
            Told = about.Problems.Count == 0 ? null : string.Join('\n', about.Problems);
            (Areas, Values) = (about.Parts, about.Values);
            Drawn++;
            Fill();
            PictureReady?.Invoke(width, height, pixels.AsMemory(0, bytes));
            Changed?.Invoke();
        }
        catch (BridgeException error)
        {
            Told = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
    }

    /// <summary>What cannot be shown of the screen.</summary>
    [ObservableProperty]
    public partial string? Told { get; private set; }

    private async Task ReadAsync()
    {
        stale = false;
        var outline = await Services.Project.OutlineAsync();
        var all = await Services.Project.ScreensAsync();
        var entry = all.FirstOrDefault(one => KeyOf(one) == chosen) ?? (all.Count > 0 ? all[0] : null);
        JsonNode? written = null;
        if (entry is not null)
        {
            try
            {
                written = entry.Id is { } id ? await Services.Project.WrittenAsync(id) : await Services.Project.ReadyScreenAsync(entry.Name);
            }
            catch (BridgeException error) when (entry.Id is not null && error.Code == BridgeError.NotFound)
            {
                // It was taken away while this asked, and that is told as well.
                stale = old = true;
                return;
            }
        }
        if (stale || IsClosed)
        {
            old = true;
            return;
        }
        var (before, key) = (Entry, entry is null ? "" : KeyOf(entry));
        if (chosen.Length > 0 && before is not null && KeyOf(before) != chosen)
        {
            // Somebody chose another one meanwhile.
            stale = old = true;
            return;
        }
        (game, entries, Entry, chosen) = (outline.Project?.Id, all, entry, key);
        sheet = written is JsonObject json ? new ScreenSheet(json) : null;
        if (outline.Project?.Resolution is [> 0, > 0] shape && Game != (shape[0], shape[1]))
        {
            Game = (shape[0], shape[1]);
            OnPropertyChanged(nameof(Shape));
        }
        if (held is { } hold && sheet?.Find(hold.Part.Id) is null)
        {
            Cancel();
        }
        var selected = Selected?.Id;
        Fill();
        if (Services.Selection.Subject is { } subject && before?.Id == subject.Id && (entry?.Id != subject.Id || Selected?.Id != selected))
        {
            // What the inspector shows is gone.
            Tell();
        }
        Changed?.Invoke();
        Arrive();
    }

    private JsonObject Look(ScreenEntry entry)
    {
        var look = new JsonObject
        {
            ["screen"] = entry.Id ?? entry.Name,
            ["usual"] = Usual(),
            ["values"] = forced.GetValueOrDefault(KeyOf(entry))?.DeepClone() ?? new JsonObject(),
            ["set"] = trials.DeepClone(),
            ["language"] = Services.Selection.Language,
        };
        // Before the story begins there is nothing behind the title.
        if (scene is not null && entry.Name != "title")
        {
            look["scene"] = scene;
            if (Guid.TryParse(line, out _))
            {
                look["line"] = line;
            }
        }
        if (Touches && Selected is { } row)
        {
            look["chosen"] = new JsonArray(row.Id, new JsonArray([.. (Own(row.Id)?.Rows ?? []).Select(at => (JsonNode)at)]));
        }
        return look;
    }

    /// <summary>What stands where the game has nothing yet.</summary>
    private static JsonObject Usual()
    {
        JsonObject Slot(int number) => new()
        {
            ["empty"] = false,
            ["chapter"] = Words.Get("Usual.Chapter"),
            ["scene"] = Words.Get("Usual.Scene", number),
            ["line"] = Words.Get("Usual.Line"),
            ["time"] = $"2026-01-0{number} 20:15",
            ["played"] = $"{number}:24",
        };
        JsonObject Said(int number) => new() { ["text"] = Words.Get("Usual.Line"), ["speaker"] = Words.Get("Usual.Speaker"), ["has_speaker"] = number % 2 == 1, ["has_voice"] = number % 2 == 1, ["voice"] = "", ["scene"] = Words.Get("Usual.Scene", 1) };
        JsonObject Achieved(int number) => new()
        {
            ["name"] = Words.Get("Usual.Achievement", number),
            ["text"] = Words.Get("Usual.AchievementText"),
            ["done"] = number < 3,
            ["time"] = number < 3 ? $"2026-01-0{number} 20:15" : "",
            ["counts"] = number == 3,
            ["count"] = 4,
            ["target"] = 10,
            ["has_icon"] = false,
        };
        JsonObject Carried(int number) => new()
        {
            ["item"] = $"item_{number}",
            ["name"] = Words.Get("Usual.Item", number),
            ["has_text"] = true,
            ["text"] = Words.Get("Usual.ItemText"),
            ["has_icon"] = false,
            ["count"] = number,
            ["many"] = number > 1,
        };
        JsonObject Message(int number) => new()
        {
            ["text"] = Words.Get("Usual.Line"),
            ["has_text"] = true,
            ["speaker"] = Words.Get("Usual.Speaker"),
            ["has_speaker"] = number == 1,
            ["theirs"] = number is 1 or 2,
            ["mine"] = number == 3,
            ["note"] = number == 0,
            ["first"] = number != 2,
            ["has_picture"] = false,
        };
        JsonObject Picture(int number) => new()
        {
            ["open"] = number < 5,
            ["name"] = number < 5 ? Words.Get("Usual.Picture", number) : Words.Get("Usual.Locked"),
            ["has_text"] = number > 5,
            ["text"] = number > 5 ? Words.Get("Usual.Hint") : "",
            ["count"] = number == 1 ? 3 : 1,
            ["many"] = number == 1,
            ["page"] = number,
        };
        JsonObject Track(int number) => new()
        {
            ["open"] = number < 4,
            ["heard"] = number == 2,
            ["name"] = number < 4 ? Words.Get("Usual.Track", number) : Words.Get("Usual.Locked"),
            ["has_artist"] = number < 4,
            ["artist"] = number < 4 ? Words.Get("Usual.Artist") : "",
            ["has_text"] = number == 5,
            ["text"] = number == 5 ? Words.Get("Usual.Hint") : "",
            ["has_icon"] = false,
        };
        JsonObject Reached(int number) => new()
        {
            ["number"] = number,
            ["open"] = number < 3,
            ["name"] = number < 3 ? Words.Get("Usual.Ending", number) : Words.Get("Usual.Locked"),
            ["has_text"] = true,
            ["text"] = number < 3 ? Words.Get("Usual.ItemText") : Words.Get("Usual.Hint"),
            ["has_image"] = false,
            ["time"] = number < 3 ? $"2026-01-0{number} 20:15" : "",
            ["can_play"] = number < 3,
        };
        JsonObject Part(int number)
        {
            var part = Reached(number);
            part["name"] = number < 3 ? Words.Get("Usual.ChapterNamed", number) : Words.Get("Usual.Locked");
            part["time"] = "";
            return part;
        }
        JsonObject Mod(int number) => new()
        {
            ["mod"] = $"mod.{number}",
            ["name"] = Words.Get("Usual.Mod", number),
            ["about"] = Words.Get("Usual.ModText"),
            ["version"] = "1.0.0",
            ["from"] = Words.Get("Usual.ModFrom"),
            ["on"] = number != 2,
            ["works"] = number == 1,
            ["own"] = number == 1,
            ["mod_problem"] = number == 3 ? Words.Get("Usual.ModProblem") : "",
            ["first"] = number == 1,
            ["last"] = number == 3,
        };
        return new JsonObject
        {
            ["can_continue"] = true,
            ["has_saves"] = true,
            ["slots"] = new JsonArray(Slot(1), Slot(2)),
            ["has_history"] = true,
            ["history"] = new JsonArray([.. Enumerable.Range(1, 6).Select(Said)]),
            ["has_achievements"] = true,
            ["achievements"] = new JsonArray([.. Enumerable.Range(1, 4).Select(Achieved)]),
            ["achievements_done"] = 2,
            ["achievements_all"] = 4,
            ["has_items"] = true,
            ["items"] = new JsonArray([.. Enumerable.Range(1, 3).Select(Carried)]),
            ["bag_count"] = 6,
            ["can_use"] = true,
            ["has_extras"] = true,
            ["replays"] = false,
            ["has_chapters"] = true,
            ["chapters"] = new JsonArray([.. Enumerable.Range(1, 4).Select(Part)]),
            ["chapters_open"] = 2,
            ["chapters_all"] = 4,
            ["has_endings"] = true,
            ["endings"] = new JsonArray([.. Enumerable.Range(1, 3).Select(Reached)]),
            ["endings_open"] = 2,
            ["endings_all"] = 3,
            ["has_gallery"] = true,
            ["pictures"] = new JsonArray([.. Enumerable.Range(1, 6).Select(Picture)]),
            ["pictures_open"] = 4,
            ["pictures_all"] = 6,
            ["has_image"] = true,
            ["image_name"] = Words.Get("Usual.Picture", 1),
            ["has_image_text"] = true,
            ["image_text"] = Words.Get("Usual.ItemText"),
            ["has_music_room"] = true,
            ["tracks"] = new JsonArray([.. Enumerable.Range(1, 5).Select(Track)]),
            ["tracks_open"] = 3,
            ["tracks_all"] = 5,
            ["listening"] = true,
            ["track_name"] = Words.Get("Usual.Track", 2),
            ["has_track_artist"] = true,
            ["track_artist"] = Words.Get("Usual.Artist"),
            ["track_time"] = "1:23",
            ["chat"] = Words.Get("Usual.Speaker"),
            ["messages"] = new JsonArray([.. Enumerable.Range(0, 4).Select(Message)]),
            ["has_mods"] = true,
            ["fell"] = false,
            ["lasting"] = true,
            ["from"] = Words.Get("Usual.ModFrom"),
            ["key"] = "0123456789abcdef",
            ["mods_how"] = Words.Get("Usual.ModHow"),
            ["mods"] = new JsonArray([.. Enumerable.Range(1, 3).Select(Mod)]),
            ["name"] = Words.Get("Usual.Achievement", 1),
            ["has_line"] = true,
            ["text"] = Words.Get("Usual.Line"),
            ["has_speaker"] = true,
            ["speaker"] = Words.Get("Usual.Speaker"),
            ["has_options"] = true,
            ["has_time"] = true,
            ["time_left"] = 0.6,
            ["seconds_left"] = 6,
            ["has_timed_choices"] = true,
            ["has_spots"] = true,
            ["has_spot"] = true,
            ["spot"] = Words.Get("Usual.Option", 1),
            ["options"] = new JsonArray([.. Enumerable.Range(1, 3).Select(number => new JsonObject { ["text"] = Words.Get("Usual.Option", number), ["open"] = number < 3, ["option"] = number - 1 })]),
        };
    }

    // --- How the game is ---

    /// <summary>What the screen looks different for, to try it.</summary>
    public IReadOnlyList<Offer> States()
    {
        if (sheet is null || Entry is not { } entry)
        {
            return [];
        }
        var own = forced.GetValueOrDefault(KeyOf(entry));
        void Force(string name, JsonNode value)
        {
            var values = forced.TryGetValue(KeyOf(entry), out var before) ? before : forced[KeyOf(entry)] = [];
            values[name] = value;
            Redraw();
        }
        var offers = new List<Offer>();
        foreach (var (name, texts) in sheet.States(Values))
        {
            if (texts.Count == 0)
            {
                var isOn = Values[name]!.GetValue<bool>();
                offers.Add(new Offer(isOn ? "Check" : "", StateName(name), "", () => Force(name, !isOn)));
                continue;
            }
            offers.Add(new Offer("", StateName(name), "", null,
                [.. texts.Select(text => new Offer(text == Json.Text(Values[name]) ? "Check" : "", text, "", () => Force(name, text)))]));
        }
        if (own is { Count: > 0 })
        {
            offers.Add(new Offer("Undo", Words.Get("Screens.UsualState"), "", () =>
            {
                forced.Remove(KeyOf(entry));
                Redraw();
            }));
        }
        return offers;
    }

    private static string StateName(string name) => Words.Get($"State.{name}");

    // --- Hands ---

    /// <summary>How many pixels of the game a step of the screen is.</summary>
    private double Unit => Game.Height / (sheet?.Height ?? 1080);

    /// <summary>Where a part is; of many the one that somebody chose, or the first.</summary>
    private PlacedPart? Own(string id) =>
        (rows is null ? null : Areas.FirstOrDefault(area => area.Part == id && area.Rows.SequenceEqual(rows))) ?? Areas.FirstOrDefault(area => area.Part == id);

    /// <summary>Where the selected part is.</summary>
    public PlacedPart? SelectedArea => Selected is { } row ? Own(row.Id) : null;

    /// <summary>What is at a place of the picture, the front one first.</summary>
    public PlacedPart? At(Spot at) =>
        Areas.LastOrDefault(one => one.Seen is [var x, var y, > 0 and var width, > 0 and var height] && at.X >= x && at.Y >= y && at.X < x + width && at.Y < y + height);

    public void Select(PlacedPart? area)
    {
        if (area is null)
        {
            Selected = null;
            return;
        }
        if (Selected?.Id != area.Part)
        {
            Reveal(area.Part);
            Fill(area.Part);
        }
        OnSelected(Selected);
        rows = area.Rows;
        if (Touches)
        {
            // It may be another entry of the same list.
            Redraw();
        }
    }

    /// <summary>What the selected part is in.</summary>
    public void SelectParent()
    {
        if (Part is { Parent.Length: > 0 } part)
        {
            Fill(part.Parent);
            OnSelected(Selected);
        }
    }

    /// <summary>Where the selected part can be taken hold of.</summary>
    public IReadOnlyList<Grip> Grips => !IsOwn || Part is not { Parent.Length: > 0 } ? []
        : [new Grip(GripKind.Size, 1), new Grip(GripKind.Size, 0, 1), new Grip(GripKind.Size, 1, 1)];

    /// <summary>Whether the selected part follows a mouse.</summary>
    public bool CanMove => IsOwn && Part is { IsFree: true, Parent.Length: > 0 };

    public bool Begin(Grip grip, Spot from)
    {
        if (Part is not { } part || Own(part.Id) is not { } own || Own(part.Parent) is not { } around || (grip.Kind == GripKind.Move ? !CanMove : Grips.Count == 0))
        {
            return false;
        }
        held = new Hold(part, grip, from, own, around);
        return true;
    }

    public void Drag(Spot to)
    {
        if (held is not { } hold)
        {
            return;
        }
        hold.Now = Changes(hold, (to - hold.From) * (1 / Unit));
        trials = new JsonArray([.. hold.Now.Select(one => new JsonObject { ["id"] = hold.Part.Id, ["path"] = $"/layout/{one.Key}", ["value"] = one.Value?.DeepClone() })]);
        Redraw();
    }

    /// <summary>What the layout of a part is when it is moved or sized by so much.</summary>
    private JsonObject Changes(Hold hold, Spot by)
    {
        var (part, now) = (hold.Part, new JsonObject());
        void Along(string before, string after, string length, string least, double way, int grip, double from, double size, double start, double around)
        {
            var (near, far) = (part.Layout(before), part.Layout(after));
            if (hold.Grip.Kind == GripKind.Move)
            {
                if (near is null && far is null)
                {
                    now[before] = ScreenSheet.Longer(from - start, way, around);
                }
                if (near is not null)
                {
                    now[before] = ScreenSheet.Longer(near, way, around);
                }
                if (far is not null)
                {
                    now[after] = ScreenSheet.Longer(far, -way, around);
                }
                return;
            }
            if (grip == 0)
            {
                return;
            }
            // Its other edge stays where it is.
            way = Math.Max(way, Math.Min(0, Smallest - size));
            if (far is not null)
            {
                now[after] = ScreenSheet.Longer(far, -way, around);
            }
            if (near is null || far is null)
            {
                var own = Json.Text(part.Layout(length)) is { } text && text.EndsWith('%') ? part.Layout(length) : null;
                now[length] = ScreenSheet.Longer(own ?? size, way, around);
                if (part.Layout(least) is { } smallest && Json.Number(smallest, 0) > size + way)
                {
                    now[least] = now[length]!.DeepClone();
                }
            }
        }
        var (area, outer) = (hold.Own.Area, hold.Around.Area);
        Along("left", "right", "width", "min_width", by.X, hold.Grip.X, area[0] / Unit, area[2] / Unit, outer[0] / Unit, outer[2] / Unit);
        Along("top", "bottom", "height", "min_height", by.Y, hold.Grip.Y, area[1] / Unit, area[3] / Unit, outer[1] / Unit, outer[3] / Unit);
        return now;
    }

    /// <summary>What was moved stays there.</summary>
    public async void End()
    {
        if (held is not { } hold)
        {
            return;
        }
        held = null;
        await WriteAsync(hold.Part.Id, hold.Now);
        // The next one may be on its way by now.
        if (held is null && writing == 0)
        {
            trials = [];
            Redraw();
        }
    }

    public void Cancel()
    {
        if (held is not null || trials.Count > 0)
        {
            (held, trials) = (null, []);
            Redraw();
        }
    }

    private async Task WriteAsync(string part, JsonObject layout)
    {
        if (layout.Count == 0)
        {
            return;
        }
        writing++;
        try
        {
            await RunAsync(new JsonObject
            {
                ["do"] = "many",
                ["label"] = "move",
                ["commands"] = new JsonArray([.. layout.Select(one => Set(part, $"/layout/{one.Key}", one.Value?.DeepClone()))]),
            });
        }
        finally
        {
            writing--;
        }
        // The project tells it as well, but maybe later.
        stale = true;
        Redraw();
    }

    /// <summary>Moves the selected part with the keys, by so many steps of the screen.</summary>
    public async void Nudge(double x, double y)
    {
        if (held is not null || !CanMove)
        {
            return;
        }
        nudges[Part!.Id] = nudges.GetValueOrDefault(Part.Id) + new Spot(x, y);
        if (nudging)
        {
            return;
        }
        nudging = true;
        while (nudges.Count > 0 && !IsClosed)
        {
            await ReadyAsync(() => writing == 0 && !stale && !old);
            var (id, by) = nudges.First();
            nudges.Remove(id);
            if (sheet?.Find(id) is { IsFree: true } part && Own(id) is { } own && Own(part.Parent) is { } around)
            {
                await WriteAsync(id, Changes(new Hold(part, Grip.Move, default, own, around), by));
            }
        }
        nudging = false;
    }

    /// <summary>What a free part is put into: a box that scrolls would cut it off, so it is what is around that one.
    /// Out of a list it cannot go, as it would not know its entry there.</summary>
    private string Outside(ScreenPart part)
    {
        var into = part.Parent;
        for (var at = sheet?.Find(part.Parent); at is { Parent.Length: > 0 } && at.Written["each"] is null; at = sheet!.Find(at.Parent))
        {
            if (at.Layout("scroll") is { } scroll && scroll.GetValueKind() != JsonValueKind.False)
            {
                into = at.Parent;
            }
        }
        return into;
    }

    /// <summary>The part stands where it is now and can be moved anywhere, or it stands behind the one before it.</summary>
    private void Free(bool free)
    {
        if (Part is not { Parent.Length: > 0 } part)
        {
            return;
        }
        if (free)
        {
            var into = Outside(part);
            if (Own(part.Id) is not { } own || Own(into) is not { } around)
            {
                return;
            }
            var layout = new JsonObject
            {
                ["left"] = (long)Math.Round((own.Area[0] - around.Area[0]) / Unit),
                ["top"] = (long)Math.Round((own.Area[1] - around.Area[1]) / Unit),
            };
            // Nothing beside it makes it as large as it is any more.
            foreach (var (size, least, length) in new[] { ("width", "min_width", own.Area[2]), ("height", "min_height", own.Area[3]) })
            {
                if (part.Layout(size) is null && part.Layout(least) is null)
                {
                    layout[least] = (long)Math.Round(length / Unit);
                }
            }
            if (into == part.Parent)
            {
                _ = WriteAsync(part.Id, layout);
                return;
            }
            var moved = (JsonObject)part.Written.DeepClone();
            if (moved["layout"] is not JsonObject written)
            {
                moved["layout"] = written = [];
            }
            foreach (var (name, value) in layout)
            {
                written[name] = value?.DeepClone();
            }
            Run(new JsonObject
            {
                ["do"] = "many",
                ["label"] = "move",
                ["commands"] = new JsonArray(
                    new JsonObject { ["do"] = "unset", ["target"] = part.Parent, ["path"] = $"/children/{part.At}" },
                    Insert(into, sheet!.Find(into)!.Inside, moved)),
            });
            return;
        }
        Run(new JsonObject
        {
            ["do"] = "many",
            ["label"] = "move",
            ["commands"] = new JsonArray([.. ScreenSheet.Edges.Where(edge => part.Layout(edge) is not null)
                .Select(edge => new JsonObject { ["do"] = "unset", ["target"] = part.Id, ["path"] = $"/layout/{edge}" })]),
        });
    }
}
