// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Globalization;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sound;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A sound of the project.</summary>
public sealed record SoundTile(string Asset, string Name, string Folder, int Uses);

/// <summary>A number of the game that the author sets, with a slider.</summary>
/// <param name="setting">What the settings of the game call it, such as <c>volume_music</c>.</param>
/// <param name="usual">What it is while nobody has set it.</param>
public sealed partial class GameNumber(SoundsViewModel owner, string setting, string name, double usual, double most) : ObservableObject
{
    private readonly double usual = usual;

    public string Setting { get; } = setting;

    public string Name { get; } = name;

    public double Most { get; } = most;

    [ObservableProperty]
    public partial double Value { get; private set; } = usual;

    /// <summary>The author has set it.</summary>
    [ObservableProperty]
    public partial bool IsOwn { get; private set; }

    private bool isHeld;
    private int writing;

    /// <summary>Somebody moves it, or it is being written; what the project says does not count until then.</summary>
    public bool IsMoving => isHeld || writing > 0;

    /// <summary>It is heard at once, and written when they let go.</summary>
    public void Move(double value)
    {
        isHeld = true;
        Value = Math.Clamp(value, 0, Most);
        owner.Moved();
    }

    public void Leave()
    {
        if (isHeld)
        {
            isHeld = false;
            writing++;
            owner.Write(this, Math.Round(Value, 3));
        }
    }

    /// <summary>As it is while nobody has set it.</summary>
    public void Clear()
    {
        if (IsOwn || IsMoving)
        {
            (isHeld, Value) = (false, usual);
            writing++;
            owner.Moved();
            owner.Write(this, null);
        }
    }

    internal void Written(JsonNode? value)
    {
        if (!IsMoving)
        {
            var number = value?.GetValueKind() == System.Text.Json.JsonValueKind.Number ? value.GetValue<double>() : (double?)null;
            (IsOwn, Value) = (number is not null, Math.Clamp(number ?? usual, 0, Most));
        }
    }

    internal void Done() => writing--;
}

/// <summary>A channel of the mixer.</summary>
/// <param name="channel">One of <see cref="SoundRoom.Channels"/>, or <see cref="SoundRoom.Everything"/>.</param>
public sealed partial class Strip(SoundsViewModel owner, string channel, GameNumber volume) : ObservableObject
{
    public string Channel { get; } = channel;

    public GameNumber Volume { get; } = volume;

    public string Name => Volume.Name;

    /// <summary>Nobody hears it, only here.</summary>
    [ObservableProperty]
    public partial bool IsMuted { get; set; }

    /// <summary>Only this one is heard, and others that are alone too; only here.</summary>
    [ObservableProperty]
    public partial bool IsAlone { get; set; }

    partial void OnIsMutedChanged(bool value) => owner.Moved();

    partial void OnIsAloneChanged(bool value) => owner.Moved();
}

/// <summary>The sounds of the project, how loud everything is in the game, and how loud it is right now.</summary>
public sealed partial class SoundsViewModel : PanelViewModel, IDoes
{
    /// <summary>In so many parts a file is looked at.</summary>
    public const int Parts = 400;

    private static readonly (string Setting, double Usual, double Most)[] Ducks = [("duck", 0.5, 1), ("duck_down", 0.15, 3), ("duck_up", 0.5, 3)];

    private IReadOnlyList<SoundTile> all = [];
    private string? projectId;
    private int turn;
    private int looked;
    private int imports;

    public SoundsViewModel(IEditorServices services)
        : base(services)
    {
        Strips = [.. SoundRoom.Channels.Append(SoundRoom.Everything).Select(channel => new Strip(
            this, channel, new GameNumber(this, channel == SoundRoom.Everything ? "volume" : $"volume_{channel}", Words.Get($"Sound.Channel.{channel}"), 1, 1)))];
        Duck = [.. Ducks.Select(one => new GameNumber(this, one.Setting, Words.Get($"Sound.{one.Setting}"), one.Usual, one.Most))];
        On<ProjectChanged>(_ => Read());
        On<SelectionChanged>(_ => OnPropertyChanged(nameof(CanHearScene)));
        Room.PropertyChanged += OnRoom;
        if (Room.Asset is { } playing)
        {
            Choose(playing);
        }
        Read();
    }

    public SoundRoom Room => Services.Sounds;

    public ObservableCollection<SoundTile> Files { get; } = [];

    /// <summary>All channels, and everything together as the last one.</summary>
    public IReadOnlyList<Strip> Strips { get; }

    /// <summary>How the music gives way to a voice: how loud it stays, and the seconds down and up.</summary>
    public IReadOnlyList<GameNumber> Duck { get; }

    [ObservableProperty]
    public partial string Query { get; set; } = "";

    [ObservableProperty]
    public partial SoundTile? Current { get; private set; }

    /// <summary>What <see cref="Current"/> looks like; null until it is known.</summary>
    [ObservableProperty]
    public partial Wave? Wave { get; private set; }

    /// <summary>The file cannot be played.</summary>
    [ObservableProperty]
    public partial bool IsBroken { get; private set; }

    [ObservableProperty]
    public partial string? Notice { get; private set; }

    /// <summary>Files are on their way into the project.</summary>
    [ObservableProperty]
    public partial bool IsBusy { get; private set; }

    [ObservableProperty]
    public partial bool IsSettled { get; private set; }

    /// <summary>There is no sound in the project at all.</summary>
    public bool IsEmpty => all.Count == 0;

    public bool CanHearScene => Services.Selection.Scene is not null;

    public override void Dispose()
    {
        Room.PropertyChanged -= OnRoom;
        base.Dispose();
    }

    partial void OnQueryChanged(string value) => Fill();

    private void OnRoom(object? sender, System.ComponentModel.PropertyChangedEventArgs what)
    {
        // Another panel plays a file; it is shown here.
        if (what.PropertyName == nameof(Room.Asset) && Room.Asset is { } asset && asset != Current?.Asset)
        {
            Choose(asset);
        }
    }

    public void Choose(string asset)
    {
        var tile = all.FirstOrDefault(one => one.Asset == asset) ?? TileOf(new AssetEntry(asset, "audio", 0, 0));
        if (Current?.Asset != asset)
        {
            (Current, Wave, IsBroken) = (tile, null, false);
            Look(asset);
        }
    }

    private async void Look(string asset)
    {
        var own = ++looked;
        var wave = await Room.WaveAsync(asset, Parts);
        if (own == looked && !IsClosed)
        {
            (Wave, IsBroken) = (wave, wave is null);
        }
    }

    /// <summary>Takes files into the project; the first one of them is chosen then.</summary>
    public async Task ImportAsync(IReadOnlyList<string> paths)
    {
        imports++;
        IsBusy = true;
        Notice = null;
        try
        {
            var done = await AssetImport.RunAsync(Services.Commands, paths, "");
            Notice = AssetsViewModel.InWords(done);
            if (!IsClosed && done.Assets.FirstOrDefault(IsSound) is { } first)
            {
                Query = "";
                Choose(first);
                Read();
            }
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
        finally
        {
            IsBusy = --imports > 0;
        }
        bool IsSound(string asset) => new[] { ".ogg", ".opus", ".mp3", ".wav", ".flac" }.Contains(Path.GetExtension(asset), StringComparer.OrdinalIgnoreCase);
    }

    /// <summary>Plays or ends the file that is chosen.</summary>
    public void Toggle()
    {
        if (Current is { } file)
        {
            Room.Toggle(file.Asset);
        }
    }

    /// <summary>Goes to a place of the file.</summary>
    /// <param name="share">From 0 at its beginning to 1 at its end.</param>
    public void GoTo(double share)
    {
        if (Current is { } file && Wave is { } wave)
        {
            Room.Play(file.Asset, Math.Clamp(share, 0, 0.999) * wave.Seconds);
        }
    }

    public void ToggleScene()
    {
        if (Room.Scene is not null)
        {
            Room.Stop();
        }
        else if (Services.Selection.Scene is { } scene)
        {
            Moved();
            Room.PlayScene(scene);
        }
    }

    public bool Can(string what) => what is "follow" && Current is not null;

    public void Do(string what)
    {
        if (Can(what))
        {
            Toggle();
        }
    }

    /// <summary>Something is louder or quieter now, and that is heard at once.</summary>
    internal void Moved()
    {
        var alone = Strips.Any(strip => strip.IsAlone);
        foreach (var strip in Strips)
        {
            var isHeard = !strip.IsMuted && (!alone || strip.IsAlone || strip.Channel == SoundRoom.Everything);
            Room.SetVolume(strip.Channel, isHeard ? strip.Volume.Value : 0);
        }
        Room.SetDuck(Duck[0].Value, Duck[1].Value, Duck[2].Value);
    }

    internal async void Write(GameNumber number, double? value)
    {
        try
        {
            if (projectId is { } id)
            {
                Notice = null;
                await Services.Commands.DispatchAsync(new SetFieldCommand(
                    id, $"/settings/{number.Setting}", value?.ToString(CultureInfo.InvariantCulture)));
            }
        }
        catch (BridgeException error)
        {
            Notice = Mistakes.InWords(error);
        }
        catch (ObjectDisposedException)
        {
        }
        number.Done();
        if (!IsClosed)
        {
            Read();
        }
    }

    private static SoundTile TileOf(AssetEntry entry) => new(entry.Asset, entry.Name, entry.Folder, entry.Uses);

    private async void Read()
    {
        var own = ++turn;
        IsSettled = false;
        try
        {
            var assets = await Services.Project.AssetsAsync();
            var id = (await Services.Project.OutlineAsync()).Project?.Id;
            var settings = id is null ? null : (await Services.Project.WrittenAsync(id))?["settings"];
            if (own != turn || IsClosed)
            {
                return;
            }
            (projectId, all) = (id, [.. assets.Where(one => one.Kind == "audio").Select(TileOf)]);
            foreach (var number in Strips.Select(strip => strip.Volume).Concat(Duck))
            {
                number.Written(settings?[number.Setting]);
            }
            Moved();
            if (Current is { } file)
            {
                Current = all.FirstOrDefault(one => one.Asset == file.Asset);
                if (Current is null)
                {
                    (Wave, IsBroken) = (null, false);
                    looked++;
                }
            }
            Fill();
            OnPropertyChanged(nameof(IsEmpty));
            if (Current is null && all is [var first, ..])
            {
                Choose(first.Asset);
            }
            IsSettled = true;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // The panel for issues tells what is wrong, and a new start of the engine shows everything anew.
        }
    }

    private void Fill()
    {
        var wanted = all.Where(one => one.Asset.Contains(Query.Trim(), StringComparison.CurrentCultureIgnoreCase)).ToList();
        if (!wanted.SequenceEqual(Files))
        {
            Files.Clear();
            wanted.ForEach(Files.Add);
        }
    }
}
