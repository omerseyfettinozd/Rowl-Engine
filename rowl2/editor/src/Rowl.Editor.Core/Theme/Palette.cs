// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Theme;

/// <summary>Colors that belong together. The words for them are at <c>Color.</c> and the name.</summary>
public sealed record ColorGroup(string Name, IReadOnlyList<string> Colors);

/// <summary>
/// The colors that the interface is made of. There are no others: what draws something asks for one of
/// these by name, so that people can change every color they see.
/// </summary>
public static class Palette
{
    /// <summary>What is written has to be this much lighter or darker than what is behind it.</summary>
    public const double Readable = 4.5;

    private static readonly (string Group, string Name, string Dark, string Light)[] All =
    [
        ("Grounds", "Window", "#111214", "#ECECEA"),
        ("Grounds", "Panel", "#18191C", "#F6F6F4"),
        ("Grounds", "Canvas", "#141518", "#F1F1EF"),
        ("Grounds", "Raised", "#202125", "#FFFFFF"),
        ("Grounds", "Overlay", "#232428", "#FFFFFF"),
        ("Grounds", "Button", "#2A2B30", "#FFFFFF"),
        ("Grounds", "Node", "#1C1D21", "#FFFFFF"),
        ("Grounds", "Stage", "#0B1222", "#0B1222"),
        ("Grounds", "Dots", "#FFFFFF13", "#14161A1A"),
        ("Texts", "Text", "#E6E7EA", "#1C1D1F"),
        ("Texts", "TextSecond", "#A0A3AB", "#5C5F66"),
        ("Texts", "TextQuiet", "#868A93", "#6B6E75"),
        ("Texts", "TextFaint", "#5E626B", "#9A9DA3"),
        ("Lines", "LineThin", "#FFFFFF0F", "#14161A14"),
        ("Lines", "Line", "#FFFFFF1A", "#14161A24"),
        ("Lines", "LineStrong", "#FFFFFF24", "#14161A33"),
        ("Accents", "Accent", "#7AA7F7", "#2563C9"),
        ("Accents", "AccentInk", "#0B1526", "#FFFFFF"),
        ("Accents", "AccentText", "#A3C2FA", "#1B4FA8"),
        ("Accents", "AccentSoft", "#7AA7F724", "#2563C91A"),
        ("Accents", "AccentDrop", "#7AA7F729", "#2563C929"),
        ("States", "Error", "#F29A90", "#B8352A"),
        ("States", "Danger", "#E5736A", "#C9483F"),
        ("States", "DangerInk", "#2B0F0B", "#FFFFFF"),
        ("States", "Warning", "#E2BC78", "#8A5A00"),
        ("States", "WarningSoft", "#E2BC781A", "#8A5A0014"),
        ("States", "Success", "#6FBF8E", "#2E8B62"),
        ("Notes", "Note", "#E6E7EA", "#1C1D1F"),
        ("Notes", "NoteInk", "#16171A", "#F6F6F4"),
        ("Notes", "NoteAccent", "#1B4FA8", "#A3C2FA"),
        ("Papers", "Paper", "#F4F0E6", "#F4F0E6"),
        ("Papers", "PaperInk", "#22201C", "#22201C"),
        ("Characters", "Island", "#93A88D", "#5F7A5C"),
        ("Characters", "Sky", "#829DB5", "#4E6E8C"),
        ("Characters", "Sand", "#C0A678", "#8F713F"),
        ("Characters", "Rose", "#B98A8E", "#8F5D63"),
        ("Characters", "Lavender", "#A294AD", "#71648A"),
        ("Characters", "Olive", "#A3A380", "#6F734F"),
        ("Characters", "Earth", "#BD8A6C", "#8F5F42"),
        ("Characters", "Sea", "#7FA1A0", "#4E7472"),
    ];

    /// <summary>Stronger ones for people who see little.</summary>
    private static readonly (string Name, string Dark, string Light)[] Strong =
    [
        ("Text", "#FFFFFF", "#000000"),
        ("TextSecond", "#D3D7E0", "#23252A"),
        ("TextQuiet", "#B9BFCB", "#33363D"),
        ("TextFaint", "#9BA1AF", "#4A4E57"),
        ("Line", "#FFFFFF80", "#14161AA6"),
        ("LineStrong", "#FFFFFFA6", "#14161ACC"),
        ("LineThin", "#FFFFFF3D", "#14161A4D"),
        ("Accent", "#9DBDF9", "#1749A8"),
        ("AccentText", "#C3D7FC", "#1749A8"),
        ("Dots", "#FFFFFF29", "#14161A2E"),
    ];

    /// <summary>What is read on what.</summary>
    internal static readonly (string Ink, string Ground)[] Pairs =
    [
        ("Text", "Panel"), ("TextSecond", "Panel"), ("TextQuiet", "Panel"), ("AccentInk", "Accent"),
        ("AccentText", "Panel"), ("Error", "Panel"), ("Warning", "Panel"), ("DangerInk", "Danger"),
        ("NoteInk", "Note"), ("NoteAccent", "Note"), ("PaperInk", "Paper"),
    ];

    public static IReadOnlyList<ColorGroup> Groups { get; } =
        [.. All.GroupBy(color => color.Group, (name, colors) => new ColorGroup(name, [.. colors.Select(color => color.Name)]))];

    public static IReadOnlyList<string> Names { get; } = [.. All.Select(color => color.Name)];

    /// <summary>
    /// All colors of the dark or the light theme. What somebody chose themselves counts, and what
    /// belongs to that follows if they did not choose it too.
    /// </summary>
    public static Dictionary<string, Rgba> Make(bool light, IReadOnlyDictionary<string, string>? chosen = null, bool strong = false)
    {
        var colors = All.ToDictionary(color => color.Name, color => Read(light ? color.Light : color.Dark));
        var own = Chosen(chosen);
        void Follow(string of, string name, Func<Rgba, Rgba> make)
        {
            if (own.TryGetValue(of, out var color))
            {
                colors[name] = make(color);
            }
        }
        Rgba Soft(Rgba color, string name) => color.With(colors[name].Solid);
        Follow("Accent", "AccentInk", color => Ink(color, "#0B1526"));
        Follow("Accent", "AccentText", color => color.Toward(light ? Black : White, 0.28));
        Follow("Accent", "AccentSoft", color => Soft(color, "AccentSoft"));
        Follow("Accent", "AccentDrop", color => Soft(color, "AccentDrop"));
        Follow("Danger", "DangerInk", color => Ink(color, "#2B0F0B"));
        Follow("Warning", "WarningSoft", color => Soft(color, "WarningSoft"));
        Follow("Note", "NoteInk", color => Ink(color, "#16171A"));
        Follow("Paper", "PaperInk", color => Ink(color, "#22201C"));
        foreach (var (name, color) in own)
        {
            colors[name] = color;
        }
        foreach (var (name, dark, bright) in strong ? Strong : [])
        {
            colors[name] = Read(light ? bright : dark);
        }
        if (strong)
        {
            colors["AccentInk"] = Ink(colors["Accent"], "#0B1526");
        }
        return colors;
    }

    /// <summary>Another color that this one can hardly be read with, and how well that is.</summary>
    public static (string Other, bool IsInk, double Contrast)? Unreadable(string name, IReadOnlyDictionary<string, Rgba> colors)
    {
        foreach (var (ink, ground) in Pairs.Where(pair => pair.Ink == name || pair.Ground == name))
        {
            var below = colors[ground].On(colors["Window"]);
            var contrast = Rgba.Contrast(colors[ink].On(below), below);
            if (contrast < Readable)
            {
                return (ink == name ? ground : ink, ink == name, contrast);
            }
        }
        return null;
    }

    private static readonly Rgba White = new(255, 255, 255);
    private static readonly Rgba Black = new(0, 0, 0);

    private static Rgba Read(string text) => Rgba.Parse(text)!.Value;

    private static Dictionary<string, Rgba> Chosen(IReadOnlyDictionary<string, string>? chosen)
    {
        var own = new Dictionary<string, Rgba>();
        foreach (var name in Names)
        {
            if (Rgba.Parse(chosen?.GetValueOrDefault(name)) is { } color)
            {
                own[name] = color;
            }
        }
        return own;
    }

    private static Rgba Ink(Rgba ground, string dark) =>
        Rgba.Contrast(Read(dark), ground) >= Rgba.Contrast(White, ground) ? Read(dark) : White;
}
