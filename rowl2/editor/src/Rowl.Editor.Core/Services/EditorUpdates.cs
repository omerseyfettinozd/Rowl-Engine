// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using System.Diagnostics;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Services;

/// <summary>What came of an update.</summary>
/// <param name="Version">The version that begins with the next start; nothing if it was there already.</param>
/// <param name="Error">Why there is none, such as <c>damaged</c> (see <c>rowl-start</c>).</param>
/// <param name="Detail">The same in the words of the program.</param>
public sealed record UpdateAnswer(string? Version, string? Error = null, string? Detail = null);

/// <summary>
/// The editor's own versions. A program beside it, <c>rowl-start</c>, keeps two of them, starts the
/// newer one and goes back to the other if that never shows its window.
/// </summary>
public sealed class EditorUpdates
{
    private readonly string? launcher;
    private readonly string? good;

    /// <param name="launcher">That program; nothing if this editor was started without it.</param>
    /// <param name="good">The file that tells it that this version works.</param>
    /// <param name="failed">A newer version that did not.</param>
    /// <param name="folder">Where this editor is.</param>
    public EditorUpdates(string? launcher = null, string? good = null, string? failed = null, string? folder = null)
    {
        (this.launcher, this.good, Failed) = (launcher, good, failed);
        Version = Read(folder);
    }

    /// <summary>As the program that started this editor says.</summary>
    public static EditorUpdates Here()
    {
        static string? Told(string name) => Environment.GetEnvironmentVariable(name) is { Length: > 0 } value ? value : null;
        return new(Told("ROWL_START"), Told("ROWL_START_GOOD"), Told("ROWL_START_FAILED"), AppContext.BaseDirectory);
    }

    /// <summary>Nothing if this editor was never packed.</summary>
    public string? Version { get; }

    /// <summary>A newer version that did not work, so that this one is used again.</summary>
    public string? Failed { get; }

    /// <summary>Whether this editor can get a new version by itself. App stores do that on phones.</summary>
    public bool CanUpdate => launcher is not null;

    /// <summary>The window is there, so this version stays.</summary>
    public void Works()
    {
        if (good is null)
        {
            return;
        }
        try
        {
            File.WriteAllText(good, "");
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            Activity.Note(error);
        }
    }

    /// <summary>Gets a new version ready for the next start.</summary>
    public async Task<UpdateAnswer> InstallAsync(string file)
    {
        if (launcher is null)
        {
            return new(null, "write");
        }
        try
        {
            var start = new ProcessStartInfo(launcher) { RedirectStandardOutput = true, StandardOutputEncoding = Encoding.UTF8, UseShellExecute = false, CreateNoWindow = true };
            start.ArgumentList.Add("--update");
            start.ArgumentList.Add(file);
            using var program = Process.Start(start) ?? throw new IOException(launcher);
            var said = await program.StandardOutput.ReadToEndAsync();
            await program.WaitForExitAsync();
            var answer = JsonNode.Parse(said) as JsonObject ?? throw new JsonException(said);
            return new((string?)answer["version"], (string?)answer["error"], (string?)answer["text"]);
        }
        catch (Exception error) when (error is IOException or Win32Exception or JsonException or InvalidOperationException)
        {
            Activity.Note(error);
            return new(null, "write", error.Message);
        }
    }

    private static string? Read(string? folder)
    {
        try
        {
            return folder is null ? null : (string?)JsonNode.Parse(File.ReadAllText(Path.Combine(folder, "release.json")))?["version"];
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or JsonException or InvalidOperationException)
        {
            return null;
        }
    }
}
