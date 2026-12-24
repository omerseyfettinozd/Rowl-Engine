// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Bridge;

namespace Rowl.Editor.Core.Services;

/// <summary>
/// What the engine and the editor do, for those who look for a mistake. It stays on this device, and
/// nobody writes into it what an author has written.
/// </summary>
public static class Activity
{
    /// <summary>The folder in that of the editor.</summary>
    public const string FolderName = "activity";

    private static string Build => typeof(Activity).Assembly.GetName().Version?.ToString() ?? "";

    /// <summary>Keeps it in files of a folder, or without one only until the program ends.</summary>
    /// <returns>Why there can be no files; nothing if all is well.</returns>
    public static string? Begin(string? folder)
    {
        try
        {
            Engine.Watch(folder ?? "", Build);
            return null;
        }
        catch (BridgeException error)
        {
            return error.Message;
        }
    }

    /// <summary>The program ends as it should.</summary>
    public static void End() => Begin(null);

    /// <param name="level">One of <c>error</c>, <c>warn</c>, <c>info</c> and <c>debug</c>.</param>
    public static void Note(string level, string kind, params ReadOnlySpan<(string Name, JsonNode? Value)> data)
    {
        var values = new JsonObject();
        foreach (var (name, value) in data)
        {
            values[name] = value;
        }
        try
        {
            Engine.Note(new JsonObject { ["level"] = level, ["kind"] = kind, ["data"] = values }.ToJsonString());
        }
        catch (BridgeException)
        {
            // Nothing is worth a mistake of its own here.
        }
    }

    /// <summary>Something that nobody expected.</summary>
    public static void Note(Exception error) =>
        Note("error", "editor.crash", ("message", error.Message), ("type", error.GetType().Name), ("trace", error.StackTrace));

    /// <summary>What was done after the record with this number.</summary>
    public static ActivityNews After(ulong number)
    {
        try
        {
            using var all = JsonDocument.Parse(Engine.Watched(number));
            var root = all.RootElement;
            return new(root.GetProperty("last").GetUInt64(), [.. root.GetProperty("records").EnumerateArray().Select(ActivityRecord.Read)], root.GetProperty("folder").GetString());
        }
        catch (BridgeException)
        {
            return new(number, [], null);
        }
    }
}

/// <param name="Folder">Where it is kept; without one it is gone when the program ends.</param>
public sealed record ActivityNews(ulong Last, IReadOnlyList<ActivityRecord> Records, string? Folder);

/// <param name="Data">Names and values, as they are read by people.</param>
public sealed record ActivityRecord(DateTime Time, string Level, string Kind, IReadOnlyList<(string Name, string Value)> Data)
{
    /// <summary>What it says itself, if it says anything.</summary>
    public string? Message => Data.FirstOrDefault(one => one.Name == "message").Value;

    internal static ActivityRecord Read(JsonElement json) => new(
        DateTime.UnixEpoch.AddMicroseconds(json.GetProperty("ts").GetDouble()).ToLocalTime(),
        json.GetProperty("level").GetString()!, json.GetProperty("kind").GetString()!,
        [.. json.GetProperty("data").EnumerateObject().Select(one => (one.Name, InWords(one.Value)))]);

    private static string InWords(JsonElement value) => value.ValueKind switch
    {
        JsonValueKind.String => value.GetString()!,
        // Nobody reads more of a time than this.
        JsonValueKind.Number when value.GetDouble() is var number && Math.Abs(number - Math.Round(number)) > 1e-9 => number.ToString("0.##", CultureInfo.CurrentCulture),
        _ => value.GetRawText(),
    };
}
