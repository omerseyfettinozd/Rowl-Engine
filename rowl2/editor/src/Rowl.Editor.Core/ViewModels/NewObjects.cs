// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using Rowl.Bridge;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Script;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Stage;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Puts new objects into the selected scene, for every panel in the same way.</summary>
/// <param name="tell">Says why nothing can be added.</param>
/// <param name="run">Does the command and selects what is new.</param>
internal sealed class NewObjects(IEditorServices services, Action<string> tell, Action<JsonObject> run, Func<bool> isClosed)
{
    private const string Talk = "rowl.dialogue";
    private const string Place = "rowl.transform";
    private const string Sprite = "rowl.sprite";
    private const string Character = "rowl.character";

    /// <summary>The scene as it was when somebody wanted something in it.</summary>
    private sealed record Ground(string Scene, double Width, double Height, SceneContent Content);

    public IReadOnlyList<Offer> Offers(ProjectOutline? outline, bool hasTalk) =>
    [
        new Offer("Image", Words.Get("Scene.NewImage"), "", PickImage),
        .. (outline?.Characters ?? []).Select(one => new Offer("Person", Words.Get("Scene.NewCharacter", one.Name), "", () => AddCharacter(one))),
        .. hasTalk ? Array.Empty<Offer>() : [new Offer("Talk", Words.Get("Scene.NewTalk"), "", AddTalk)],
        new Offer("Snow", Words.Get("Scene.NewParticles"), "", AddParticles),
        new Offer("Hotspot", Words.Get("Scene.NewSpot"), "", AddSpot),
        new Offer("Grid", Words.Get("Scene.NewEmpty"), "", () => Add(Words.Get("Scene.Object"), [], null)),
    ];

    private bool IsOver(string scene) => isClosed() || services.Selection.Scene != scene;

    private async Task<Ground?> LookAsync()
    {
        if (services.Selection.Scene is not { } scene)
        {
            return null;
        }
        try
        {
            var shape = (await services.Project.OutlineAsync()).Project?.Resolution;
            var content = await services.Project.SceneAsync(scene);
            var (width, height) = shape is [> 0 and var wide, > 0 and var high] ? (wide, high) : (1920, 1080);
            // Somebody may have gone to another scene meanwhile.
            return IsOver(scene) ? null : new Ground(scene, width, height, content);
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            return null;
        }
    }

    private static JsonObject Part(string type, params (string Name, JsonNode? Value)[] data)
    {
        var fields = new JsonObject();
        foreach (var (name, value) in data)
        {
            fields[name] = value;
        }
        return new JsonObject { ["type"] = type, ["data"] = fields };
    }

    private async void PickImage()
    {
        if (services.Selection.Scene is not { } here)
        {
            return;
        }
        try
        {
            await UsesList.PickImageAsync(services, () => IsOver(here), tell, image => AddImage(image));
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Nothing is to be chosen then.
        }
    }

    /// <summary>Puts an image into the middle of the picture; one that is too large is made smaller.</summary>
    /// <param name="middle">Where its middle is, in the pixels of the game; without it in the middle of the picture.</param>
    public void AddImage(AssetEntry image, Spot? middle = null) =>
        AddSeen(Path.GetFileNameWithoutExtension(image.Name), [Part(Sprite, ("image", image.Asset), ("fit", "contain"))], stands: false, middle);

    /// <summary>A video that fills the picture, and with whose end the story goes on.</summary>
    public void AddFilm(AssetEntry film) =>
        Add(Path.GetFileNameWithoutExtension(film.Name), [Part(Sprite, ("image", film.Asset), ("fit", "contain")), Part("rowl.video")], ground =>
            [0, 0, ground.Width, ground.Height]);

    /// <summary>A sound has no place, so it is only an object with the component that plays it.</summary>
    /// <param name="type">Such as <c>rowl.music</c>.</param>
    public void AddSound(AssetEntry sound, string type) =>
        Add(Path.GetFileNameWithoutExtension(sound.Name), [Part(type, ("track", sound.Asset))], null);

    /// <summary>Lets a character stand in the middle of the picture.</summary>
    public void AddCharacter(CharacterEntry who) =>
        AddSeen(who.Name, [Part(Sprite, ("fit", "contain")), Part(Character, ("definition", who.Id), ("expression", who.Expressions.Count > 0 ? who.Expressions[0] : "neutral"))], stands: true);

    private void AddTalk() => Add(Words.Get("Template.Dialogue"), [Part(Talk)], ground =>
        [ground.Width * 0.05, ground.Height * 0.76, ground.Width * 0.9, ground.Height * 0.19]);

    /// <summary>Rain in the whole picture; what it is instead is chosen in its component.</summary>
    private void AddParticles() => Add(Words.Get("Schema.Particles"), [Part(Sprite), Part("rowl.particles")], _ => [0, 0, 0, 0]);

    /// <summary>A place that can be chosen, in the middle of the picture.</summary>
    private void AddSpot() => Add(Words.Get("Scene.NewSpot"), [Part("rowl.hotspot", ("text", ""))], ground =>
        [ground.Width * 0.4, ground.Height * 0.35, ground.Width * 0.2, ground.Height * 0.3]);

    /// <summary>How large it is only the engine knows, so that is asked first.</summary>
    private async void AddSeen(string name, IReadOnlyList<JsonObject> parts, bool stands, Spot? middle = null)
    {
        if (await LookAsync() is not { } ground)
        {
            return;
        }
        var id = SceneScript.NewId();
        Placement? area = null;
        try
        {
            var tried = (await services.Project.WrittenAsync(ground.Scene))?["objects"]?.DeepClone() as JsonArray ?? [];
            tried.Add(new JsonObject
            {
                ["id"] = id,
                ["name"] = name,
                ["components"] = new JsonArray([.. parts.Prepend(Part(Place)).Select(part =>
                {
                    var copy = (JsonObject)part.DeepClone();
                    copy["id"] = SceneScript.NewId();
                    return (JsonNode)copy;
                })]),
            });
            var about = await services.Project.DrawAsync(new PictureView(ground.Scene, null, [new PictureTrial(ground.Scene, "/objects", tried)]), 8, 8, new byte[256]);
            area = about.Objects.Select(one => new Thing(one)).FirstOrDefault(one => one.Id == id)?.Area;
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            // Then it gets some size.
        }
        if (IsOver(ground.Scene))
        {
            return;
        }
        var (wide, high) = area is { Width: > 0, Height: > 0 } ? (area.Width, area.Height) : (ground.Width / 3, ground.Height / 2);
        var part = Math.Min(1, Math.Min(ground.Width / wide, ground.Height * (stands ? 0.9 : 1) / high));
        (wide, high) = (wide * part, high * part);
        var (left, top) = middle is { } at ? (at.X - (wide / 2), at.Y - (high / 2)) : ((ground.Width - wide) / 2, stands ? ground.Height - high : (ground.Height - high) / 2);
        Add(ground, name, parts, [left, top, wide, high]);
    }

    private async void Add(string name, IReadOnlyList<JsonObject> parts, Func<Ground, double[]>? area)
    {
        if (await LookAsync() is { } ground)
        {
            Add(ground, name, parts, area?.Invoke(ground));
        }
    }

    private void Add(Ground ground, string name, IReadOnlyList<JsonObject> parts, double[]? area)
    {
        static bool Has(SceneObject item, string type) => item.Components.Any(part => part.Type == type);
        // In front of all other images.
        var layer = ground.Content.Objects.Select(item => !Has(item, Talk) || Has(item, Sprite) ? item.Layer ?? 0 : 0).DefaultIfEmpty(0).Max();
        var all = new JsonArray([.. parts.Select(part => part.DeepClone())]);
        if (area is not null)
        {
            var place = Part(
                Place,
                ("position", new JsonArray(Math.Round(area[0]), Math.Round(area[1]))),
                ("size", new JsonArray(Math.Round(area[2]), Math.Round(area[3]))));
            if (layer != 0)
            {
                place["data"]!["layer"] = (long)layer;
            }
            all.Insert(0, place);
        }
        run(new JsonObject { ["do"] = "add_object", ["scene"] = ground.Scene, ["name"] = name, ["components"] = all });
    }
}
