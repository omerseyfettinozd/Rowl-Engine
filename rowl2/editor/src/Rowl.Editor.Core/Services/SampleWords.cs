// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Services;

/// <summary>
/// The words of a sample game. It is written in Turkish and translated to English; for whoever does not read
/// Turkish it is turned around, so that English is what stands in the scenes and Turkish is the translation.
/// </summary>
internal sealed class SampleWords
{
    private const string Written = "tr";
    private const string Other = "en";

    private static readonly JsonSerializerOptions Look = new() { WriteIndented = true, Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary>What objects and expressions are called; empty where nothing is turned around.</summary>
    private readonly Dictionary<string, string> names = [];

    /// <summary>The translations by the id of what they translate.</summary>
    private readonly JsonObject entries;

    /// <summary>The id of the game itself.</summary>
    private readonly string game;

    private readonly bool turned;

    private SampleWords(string id, bool turned)
    {
        this.turned = turned;
        entries = Parse($"templates/{id}/locales/{Other}.json")["entries"]!.AsObject();
        game = Parse($"templates/{id}/project.rowl.json")["id"]!.GetValue<string>();
        if (turned)
        {
            names = Parse($"sample/{id}.json").ToDictionary(one => one.Key, one => one.Value!.GetValue<string>());
        }
    }

    public static SampleWords Read(string id, string language) => new(id, language != Written);

    /// <summary>A file as it goes into the project, and where.</summary>
    public (string Path, string Text) File(string path, string text, string name)
    {
        var file = JsonNode.Parse(text)!.AsObject();
        switch (file["format"]!.GetValue<string>().Split('/')[0])
        {
            case "rowl.project":
                file["name"] = name;
                if (turned)
                {
                    file["languages"] = new JsonArray(Other, Written);
                }
                break;
            case "rowl.locale":
                path = Translation(file, path, name);
                break;
            default:
                if (turned)
                {
                    Turn(file);
                }
                break;
        }
        return (path, file.ToJsonString(Look));
    }

    /// <summary>A script; it knows objects by their names.</summary>
    public string Script(string text) => names.Aggregate(text, (all, one) => all.Replace($"\"{one.Key}\"", $"\"{one.Value}\"", StringComparison.Ordinal));

    /// <summary>The translation. A game that its author calls something else is called that in both languages.</summary>
    private string Translation(JsonObject file, string path, string name)
    {
        var all = file["entries"]!.AsObject();
        if (turned)
        {
            file["locale"] = Written;
            file["name"] = "Türkçe";
            foreach (var (_, entry) in all)
            {
                (entry!["text"], entry["source"]) = (entry["source"]!.DeepClone(), entry["text"]!.DeepClone());
            }
            path = Path.Combine(Path.GetDirectoryName(path)!, $"{Written}.json");
        }
        if (all[game] is { } title && title["source"]!.GetValue<string>() != name)
        {
            (title["text"], title["source"]) = (name, name);
        }
        return path;
    }

    private void Turn(JsonNode? node)
    {
        switch (node)
        {
            case JsonArray list:
                foreach (var one in list)
                {
                    Turn(one);
                }
                break;
            case JsonObject one:
                foreach (var (key, value) in one.ToList())
                {
                    if (value is JsonValue && value.GetValueKind() == JsonValueKind.String)
                    {
                        one[key] = Turn(one, key, value.GetValue<string>());
                    }
                    else if (key == "expressions" && value is JsonObject expressions)
                    {
                        one[key] = new JsonObject(expressions.Select(own => KeyValuePair.Create(names.GetValueOrDefault(own.Key, own.Key), own.Value?.DeepClone())));
                    }
                    else
                    {
                        Turn(value);
                    }
                }
                break;
        }
    }

    private string Turn(JsonObject one, string key, string text)
    {
        // A text has its own id, or that of what it belongs to.
        foreach (var id in (string[])[$"{key}_content_id", "content_id", "id"])
        {
            if (one[id]?.GetValue<string>() is { } known && entries[known] is { } entry && entry["source"]!.GetValue<string>() == text)
            {
                return entry["text"]!.GetValue<string>();
            }
        }
        return key switch
        {
            "name" or "expression" => names.GetValueOrDefault(text, text),
            "code" => Script(text),
            _ => text,
        };
    }

    private static JsonObject Parse(string resource)
    {
        using var from = typeof(SampleWords).Assembly.GetManifestResourceNames().Where(one => one.Replace('\\', '/') == resource)
            .Select(typeof(SampleWords).Assembly.GetManifestResourceStream).Single()!;
        return JsonNode.Parse(from)!.AsObject();
    }
}
