// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>Texts ask for a font by its name: the path of its file in <c>fonts</c> without the ending.</summary>
internal static class FontNames
{
    private const string Folder = "fonts/";

    /// <param name="asset">Such as <c>asset:fonts/hand/Ink.ttf</c>.</param>
    public static string Of(string asset)
    {
        var path = asset.StartsWith("asset:", StringComparison.Ordinal) ? asset["asset:".Length..] : asset;
        path = path.StartsWith(Folder, StringComparison.Ordinal) ? path[Folder.Length..] : path;
        return path.LastIndexOf('.') is > 0 and var end ? path[..end] : path;
    }

    public static IEnumerable<string> All(IEnumerable<AssetEntry> assets) =>
        assets.Where(one => one.Kind == "font").Select(one => Of(one.Asset)).Distinct();
}
