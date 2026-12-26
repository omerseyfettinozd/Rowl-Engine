// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.Sharing;

/// <summary>What lets somebody in at one server.</summary>
/// <param name="Name">The name there; empty if the secret says it.</param>
/// <param name="Secret">An access token. It is never written anywhere but into <see cref="ShareKeys"/>.</param>
public sealed record ShareKey(string Name, string Secret)
{
    /// <summary>A secret must not slip into a log this way.</summary>
    public override string ToString() => Name;
}

/// <summary>
/// Who the others see, and for each server what lets this person in. It lies beside the other secrets of
/// the author, readable for nobody else.
/// </summary>
/// <param name="file">Null where nothing can be kept.</param>
public sealed class ShareKeys(string? file)
{
    /// <summary>The file beside the key of the author.</summary>
    public static string? Beside(string key)
    {
        ArgumentNullException.ThrowIfNull(key);
        return Path.GetDirectoryName(key) is { Length: > 0 } folder ? Path.Combine(folder, "share.json") : null;
    }

    /// <summary>What the others see; empty while nobody said.</summary>
    public string Who => Text(Read()["who"]);

    /// <summary>What is kept for the server of an address, and for no other one.</summary>
    public ShareKey? For(string address) =>
        ShareAddress.HostOf(address) is { } host && Read()["hosts"] is JsonObject hosts && hosts[host] is JsonObject one
            ? new(Text(one["name"]), Text(one["secret"])) : null;

    /// <summary>Keeps who it is, and what lets them in there. An empty secret keeps the one that is there.</summary>
    public void Keep(string who, string address, string name, string secret)
    {
        ArgumentNullException.ThrowIfNull(who);
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(secret);
        if (Open() is not { } all)
        {
            return;
        }
        if (who.Trim().Length > 0)
        {
            all["who"] = who.Trim();
        }
        (name, secret) = (name.Trim(), secret.Trim());
        if (ShareAddress.HostOf(address) is { } host)
        {
            var hosts = all["hosts"] as JsonObject;
            if (hosts is null)
            {
                all["hosts"] = hosts = [];
            }
            var kept = hosts[host] as JsonObject;
            // A new secret without a name is for a server that needs none.
            name = name.Length > 0 || secret.Length > 0 ? name : Text(kept?["name"]);
            secret = secret.Length > 0 ? secret : Text(kept?["secret"]);
            if (name.Length > 0 || secret.Length > 0)
            {
                hosts[host] = new JsonObject { ["name"] = name, ["secret"] = secret };
            }
        }
        Write(all);
    }

    /// <summary>What the person at this computer is called. Android only knows its apps.</summary>
    public static string Here => OperatingSystem.IsAndroid() ? "" : Environment.UserName;

    /// <summary>Whoever uses this device next does not get in there.</summary>
    public void Forget(string address)
    {
        if (Open() is { } all && ShareAddress.HostOf(address) is { } host && (all["hosts"] as JsonObject)?.Remove(host) == true)
        {
            Write(all);
        }
    }

    private static string Text(JsonNode? node) => node is JsonValue value && value.TryGetValue<string>(out var text) ? text : "";

    private JsonObject Read() => Open() ?? [];

    /// <summary>What is kept; null when it cannot be read right now, so that nobody writes over it.</summary>
    private JsonObject? Open()
    {
        try
        {
            return file is not null && File.Exists(file) && JsonNode.Parse(File.ReadAllText(file)) is JsonObject all ? all : [];
        }
        catch (JsonException)
        {
            return [];
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Activity.Note(error);
            return null;
        }
    }

    /// <summary>All of it or nothing, and at no moment readable for others.</summary>
    private void Write(JsonObject all)
    {
        if (file is null)
        {
            return;
        }
        var half = $"{file}.part";
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(file)!);
            var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write };
            if (!OperatingSystem.IsWindows())
            {
                options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
            }
            // One that was left behind may be readable for others.
            File.Delete(half);
            using (var into = new StreamWriter(half, options))
            {
                into.Write(all.ToJsonString());
            }
            File.Move(half, file, overwrite: true);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Activity.Note(error);
        }
    }
}
