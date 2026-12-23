// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Rowl.Editor.Core.Panels;

/// <summary>
/// Where the panels are: a box with tabs, or two halves that are the same again. Nothing overlaps, there
/// is never an empty box, and every panel can go everywhere. A layout is never changed; a new one is made.
/// </summary>
[JsonDerivedType(typeof(TabsLayout), "tabs")]
[JsonDerivedType(typeof(SplitLayout), "split")]
public abstract record PanelLayout
{
    /// <summary>All panels, from the left top to the right bottom.</summary>
    [JsonIgnore]
    public abstract IEnumerable<string> Panels { get; }

    public string Save() => JsonSerializer.Serialize(this, LayoutJson.Default.PanelLayout);

    /// <summary>
    /// What was saved, without panels that are not there any more or are there twice; null if nothing
    /// is left or it cannot be read.
    /// </summary>
    public static PanelLayout? Load(string text, Func<string, bool> known)
    {
        try
        {
            var seen = new HashSet<string>();
            var saved = JsonSerializer.Deserialize(text, LayoutJson.Default.PanelLayout);
            return saved?.Only(panel => known(panel) && seen.Add(panel));
        }
        catch (Exception error) when (error is JsonException or NotSupportedException)
        {
            return null;
        }
    }

    /// <summary>Without a panel; null if it was the last one.</summary>
    public PanelLayout? Without(string panel) => Only(other => other != panel);

    /// <summary>
    /// Takes a panel, wherever it is, to another one: into the same box, or into a new one beside it.
    /// </summary>
    public PanelLayout Move(string panel, string target, PanelSide side)
    {
        // In the box of the target alone: nothing would be left there to go to.
        if (Without(panel) is not { } rest || !rest.Panels.Contains(target))
        {
            return this;
        }
        return rest.Put(panel, target, side);
    }

    /// <summary>Shows a panel in front of the others in its box.</summary>
    public abstract PanelLayout Show(string panel);

    /// <summary>Gives the first half of the split with these two neighbours another share.</summary>
    public abstract PanelLayout Resize(PanelLayout split, double share);

    internal abstract PanelLayout? Only(Func<string, bool> keep);

    internal abstract PanelLayout Put(string panel, string target, PanelSide side);
}

/// <summary>Where a panel goes, seen from another one.</summary>
public enum PanelSide
{
    /// <summary>Into the same box, behind the others.</summary>
    Inside,
    Left,
    Right,
    Above,
    Below,
}

/// <param name="Tabs">At least one.</param>
/// <param name="Front">The one that is seen.</param>
[method: JsonConstructor]
public sealed record TabsLayout(IReadOnlyList<string> Tabs, string Front) : PanelLayout
{
    public TabsLayout(params string[] tabs)
        : this(tabs, tabs[0])
    {
    }

    public override IEnumerable<string> Panels => Tabs;

    public override PanelLayout Show(string panel) => Tabs.Contains(panel) ? this with { Front = panel } : this;

    public override PanelLayout Resize(PanelLayout split, double share) => this;

    internal override PanelLayout? Only(Func<string, bool> keep)
    {
        var left = (Tabs ?? []).Where(keep).ToArray();
        return left.Length == 0 ? null : new TabsLayout(left, left.Contains(Front) ? Front : left[0]);
    }

    internal override PanelLayout Put(string panel, string target, PanelSide side)
    {
        if (!Tabs.Contains(target))
        {
            return this;
        }
        var single = new TabsLayout(panel);
        return side switch
        {
            PanelSide.Left => new SplitLayout(false, 0.5, single, this),
            PanelSide.Right => new SplitLayout(false, 0.5, this, single),
            PanelSide.Above => new SplitLayout(true, 0.5, single, this),
            PanelSide.Below => new SplitLayout(true, 0.5, this, single),
            _ => new TabsLayout([.. Tabs, panel], panel),
        };
    }
}

/// <param name="Stacked">One above the other, not side by side.</param>
/// <param name="Share">How much of the room the first one has.</param>
public sealed record SplitLayout(bool Stacked, double Share, PanelLayout First, PanelLayout Second) : PanelLayout
{
    private const double Least = 0.1;

    public override IEnumerable<string> Panels => First.Panels.Concat(Second.Panels);

    public override PanelLayout Show(string panel) =>
        this with { First = First.Show(panel), Second = Second.Show(panel) };

    public override PanelLayout Resize(PanelLayout split, double share) => ReferenceEquals(split, this)
        ? this with { Share = Fit(share) }
        : this with { First = First.Resize(split, share), Second = Second.Resize(split, share) };

    internal override PanelLayout? Only(Func<string, bool> keep)
    {
        var (first, second) = (First?.Only(keep), Second?.Only(keep));
        return first is null ? second
            : second is null ? first
            : new SplitLayout(Stacked, Fit(Share), first, second);
    }

    internal override PanelLayout Put(string panel, string target, PanelSide side) =>
        this with { First = First.Put(panel, target, side), Second = Second.Put(panel, target, side) };

    private static double Fit(double share) => double.IsNaN(share) ? 0.5 : Math.Clamp(share, Least, 1 - Least);
}

[JsonSourceGenerationOptions(PropertyNamingPolicy = JsonKnownNamingPolicy.SnakeCaseLower, WriteIndented = true)]
[JsonSerializable(typeof(PanelLayout))]
internal sealed partial class LayoutJson : JsonSerializerContext;
