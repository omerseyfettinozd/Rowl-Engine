// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Brings somebody to a place in the project, in the panel where it can be changed.</summary>
internal static class Places
{
    public static Task<bool> GoAsync(IEditorServices services, Issue issue) =>
        issue.Language is { } language ? Task.FromResult(Bring(services, new Subject($"language:{language}"), BuiltInPanels.Translations))
            : GoAsync(services, new Spot(issue.File, issue.About, issue.At, issue.Scene, issue.Line));

    /// <param name="Line">Of a script, counted from one.</param>
    public sealed record Spot(string File, string About, string At, string? Scene, int? Line);

    /// <returns>Whether there is a panel for it.</returns>
    public static async Task<bool> GoAsync(IEditorServices services, Spot spot)
    {
        if (spot.File.StartsWith("assets/", StringComparison.Ordinal) && spot.File.EndsWith(".luau", StringComparison.Ordinal))
        {
            services.Selection.SelectScript(new ScriptPlace($"asset:{spot.File["assets/".Length..]}", spot.Line));
            return Ask(services, BuiltInPanels.Code);
        }
        return spot.Scene is { } scene ? await GoAsync(services, scene, spot) : await GoToFileAsync(services, spot);
    }

    private static async Task<bool> GoAsync(IEditorServices services, string scene, Spot spot)
    {
        var content = await services.Project.SceneAsync(scene);
        services.Selection.SelectScene(scene);
        if (content.Objects.FirstOrDefault(one => one.Id == spot.About || one.Components.Any(part => part.Id == spot.About)) is not { } item)
        {
            if (spot.About != scene)
            {
                // A way to another scene is written with its condition below the lines.
                return Bring(services, new Subject(spot.About), BuiltInPanels.Script);
            }
            return Ask(services, BuiltInPanels.Flow);
        }
        if (item.Components.FirstOrDefault(part => part.Id == spot.About) is { } found)
        {
            if (found.Type == "rowl.script" && spot.Line is not null)
            {
                services.Selection.SelectScript(new ScriptPlace(found.Id, spot.Line));
                return Ask(services, BuiltInPanels.Code);
            }
            if (found.Type is "rowl.dialogue" or "rowl.choice" && KeyOf(await services.Project.ComponentAsync(found.Id), spot.At) is { } key)
            {
                return Bring(services, new Subject(key), BuiltInPanels.Script);
            }
        }
        services.Selection.SelectObject(item.Id);
        return Bring(services, new Subject(spot.About, spot.At), BuiltInPanels.Inspector);
    }

    /// <summary>What a line or an option is called where the story is written.</summary>
    private static string? KeyOf(ComponentContent part, string at)
    {
        if (at.Split('/') is not ["", "data", ("lines" or "options") and var list, var number, ..] || !int.TryParse(number, NumberStyles.None, CultureInfo.InvariantCulture, out var index)
            || !part.Data.TryGetProperty(list, out var all) || all.ValueKind != JsonValueKind.Array || index >= all.GetArrayLength())
        {
            return null;
        }
        var name = list == "lines" ? "content_id" : "id";
        return all[index].ValueKind == JsonValueKind.Object && all[index].TryGetProperty(name, out var id) && id.ValueKind == JsonValueKind.String
            ? id.GetString() : $"{part.Id}/{index}";
    }

    private static async Task<bool> GoToFileAsync(IEditorServices services, Spot spot)
    {
        if (spot.File == FlowMap.File)
        {
            return Ask(services, BuiltInPanels.Flow);
        }
        var about = new Subject(spot.About);
        var outline = await services.Project.OutlineAsync();
        if (outline.Characters.Any(one => one.Id == spot.About))
        {
            return Bring(services, about, BuiltInPanels.Characters);
        }
        if (outline.Styles.Any(one => one.Id == spot.About))
        {
            return Bring(services, about, BuiltInPanels.Styles);
        }
        if (outline.Variables.Any(one => one.Id == spot.About))
        {
            return Bring(services, about, BuiltInPanels.Variables);
        }
        if (outline.Achievements.Any(one => one.Id == spot.About))
        {
            return Bring(services, about, BuiltInPanels.Achievements);
        }
        if (ExtraCards.KindOf(spot.About ?? "", outline) is { } extra)
        {
            return Bring(services, about, extra switch
            {
                ExtraCards.Picture => BuiltInPanels.Gallery,
                ExtraCards.Track => BuiltInPanels.MusicRoom,
                ExtraCards.Ending => BuiltInPanels.Endings,
                _ => BuiltInPanels.Scenes,
            });
        }
        if (outline.Chats.Any(one => one.Id == spot.About))
        {
            return Bring(services, about, BuiltInPanels.Chats);
        }
        if (outline.Items.Any(one => one.Id == spot.About))
        {
            return Bring(services, about, BuiltInPanels.Items);
        }
        if (spot.File.StartsWith("locales/", StringComparison.Ordinal))
        {
            var language = Path.GetFileNameWithoutExtension(spot.File);
            return (await services.Project.LanguagesAsync()).Languages.Any(one => one.Language == language)
                && Bring(services, new Subject($"language:{language}"), BuiltInPanels.Translations);
        }
        var screens = await services.Project.ScreensAsync();
        if (screens.FirstOrDefault(one => one.Id is not null && (one.Id == spot.About || one.Path == spot.File)) is { Id: { } own })
        {
            var part = spot.About is not { } inside || inside == own || inside.StartsWith("file:", StringComparison.Ordinal) ? "" : inside;
            return Bring(services, new Subject(own, part), BuiltInPanels.Screens);
        }
        if (outline.Project is { } project && project.Id == spot.About)
        {
            if (spot.At.StartsWith("/screens/", StringComparison.Ordinal))
            {
                return Bring(services, new Subject($"screen:{spot.At["/screens/".Length..]}"), BuiltInPanels.Screens);
            }
            // Where the game begins.
            return Ask(services, BuiltInPanels.Flow);
        }
        return false;
    }

    private static bool Bring(IEditorServices services, Subject subject, string panel)
    {
        services.Selection.Bring(subject, panel);
        return Ask(services, panel);
    }

    private static bool Ask(IEditorServices services, string panel)
    {
        services.Events.Publish(new PanelAsked(panel));
        return true;
    }
}
