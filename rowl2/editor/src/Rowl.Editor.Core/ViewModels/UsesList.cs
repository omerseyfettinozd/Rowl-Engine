// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Bridge;
using Rowl.Editor.Core.Flow;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Lists the places where something is used, to go there.</summary>
internal static class UsesList
{
    /// <param name="what">An id or an asset.</param>
    /// <param name="expression">Only where this expression of the character is asked for.</param>
    public static async Task ShowAsync(IEditorServices services, string what, string name, Func<bool> isClosed, string? expression = null)
    {
        var places = await services.Project.UsesAsync(what, expression);
        var outline = await services.Project.OutlineAsync();
        var scenes = new Dictionary<string, SceneContent>();
        foreach (var scene in places.Select(place => place.Scene).OfType<string>().Distinct())
        {
            scenes[scene] = await services.Project.SceneAsync(scene);
        }
        if (isClosed())
        {
            return;
        }
        var items = places.Select(place =>
        {
            var scene = place.Scene is { } id ? scenes[id] : null;
            var item = scene?.Objects.FirstOrDefault(one => one.Id == place.About || one.Components.Any(part => part.Id == place.About));
            var who = outline.Characters.FirstOrDefault(one => one.Path == place.File)?.Name;
            var template = place.File == FlowMap.File ? Words.Get("Flow.Template") : null;
            return new PaletteItem(template is not null ? "Book" : scene is null ? "Person" : "Image", scene?.Title ?? who ?? template ?? place.File, item?.Name ?? "", "", () => _ = GoAsync(services, place));
        }).ToList();
        services.Events.Publish(new PickAsked(new ChoiceList(
            items.Count > 0 ? Words.Get("Assets.UsedAt", name) : Words.Get("Assets.UsedNowhere", name),
            query => items.Where(one => one.Name.Contains(query, StringComparison.CurrentCultureIgnoreCase) || one.Detail.Contains(query, StringComparison.CurrentCultureIgnoreCase)),
            () => { })));
    }

    private static async Task GoAsync(IEditorServices services, Place place)
    {
        try
        {
            await Places.GoAsync(services, new Places.Spot(place.File, place.About, place.At, place.Scene, place.Line));
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // It was taken away meanwhile.
        }
    }

    /// <summary>Lets somebody choose an image of the project.</summary>
    public static async Task PickImageAsync(IEditorServices services, Func<bool> isClosed, Action<string> tell, Action<AssetEntry> take)
    {
        var images = (await services.Project.AssetsAsync()).Where(one => one.Kind is "image" or "video").ToList();
        if (isClosed())
        {
            return;
        }
        if (images.Count == 0)
        {
            tell(Words.Get("Scene.NoImages"));
            return;
        }
        services.Events.Publish(new PickAsked(new ChoiceList(
            Words.Get("Scene.PickImage"),
            query => images.Where(one => one.Asset.Contains(query, StringComparison.CurrentCultureIgnoreCase))
                .Select(one => new PaletteItem(AssetTile.IconOf(one.Kind), one.Name, one.Folder, "", () => take(one)) { Picture = AssetEntry.IsFilm(one.Asset) ? null : AssetEntry.FileOf(services.Project.Folder, one.Asset) }),
            () => { })));
    }
}
