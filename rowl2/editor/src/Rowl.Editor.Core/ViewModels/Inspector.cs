// SPDX-License-Identifier: FSL-1.1-MIT
using System.Collections.ObjectModel;
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Commands;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.Services;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>How a value is edited.</summary>
public enum FieldKind
{
    /// <summary>One line.</summary>
    Text,

    /// <summary>What players read: many lines, with everything a platform offers for writing.</summary>
    LongText,
    Number,
    WholeNumber,
    Switch,
    Choice,

    /// <summary>Shown, but not edited here yet.</summary>
    ReadOnly,
}

/// <summary>The components of the selected object, made from the descriptions of the engine alone.</summary>
public sealed partial class InspectorViewModel : PanelViewModel
{
    private string? shown;

    [ObservableProperty]
    public partial string? Notice { get; private set; } = Words.Get("Inspector.Empty");

    public InspectorViewModel(IEditorServices services)
        : base(services)
    {
        On<SelectionChanged>(_ => Reload());
        On<ProjectChanged>(_ => Reload());
        Reload();
    }

    public ObservableCollection<ComponentViewModel> Components { get; } = [];

    private void Reload()
    {
        var (scene, item) = (Services.Selection.Scene, Services.Selection.Object);
        if (scene is null || item is null)
        {
            Fill(null, []);
            return;
        }
        Show(project => ReadAsync(project, scene, item), components =>
        {
            if (item == Services.Selection.Object)
            {
                Fill(item, components ?? []);
            }
        });
    }

    private static async Task<List<ComponentContent>> ReadAsync(IProject project, string scene, string item)
    {
        var content = await project.SceneAsync(scene);
        var parts = content.Objects.FirstOrDefault(other => other.Id == item)?.Components ?? [];
        return [.. await Task.WhenAll(parts.Select(part => project.ComponentAsync(part.Id)))];
    }

    private void Fill(string? item, IReadOnlyList<ComponentContent> components)
    {
        Notice = item is null ? Words.Get("Inspector.Empty") : null;
        // The same fields keep their places, so that nobody loses the one they are writing in.
        var same = item == shown && components.Count == Components.Count
            && components.Zip(Components).All(pair => pair.Second.Take(pair.First));
        if (!same)
        {
            if (item == shown)
            {
                // There are other rows now, so what still waits could end up in the wrong one.
                foreach (var field in Components.SelectMany(component => component.Fields))
                {
                    field.Cancel();
                }
            }
            shown = item;
            Components.Clear();
            foreach (var component in components)
            {
                Components.Add(new ComponentViewModel(component, Services.Commands));
            }
        }
    }
}

/// <summary>One component: its name and all values in it, those deep inside too.</summary>
public sealed class ComponentViewModel
{
    private readonly string id;

    public ComponentViewModel(ComponentContent content, ICommandBus commands)
    {
        id = content.Id;
        Title = content.Label is { } label ? Words.Get(label) : Words.Get("Inspector.UnknownType", content.Type);
        Fields = [.. Values(content).Select(value => new FieldViewModel(id, value, commands))];
    }

    public string Title { get; }

    public IReadOnlyList<FieldViewModel> Fields { get; }

    /// <summary>Takes new values; false when there are other fields now.</summary>
    internal bool Take(ComponentContent content)
    {
        var values = content.Id == id ? Values(content).ToList() : [];
        if (values.Count != Fields.Count || !values.Zip(Fields).All(pair => pair.Second.Fits(pair.First)))
        {
            return false;
        }
        foreach (var (value, field) in values.Zip(Fields))
        {
            field.Take(value);
        }
        return true;
    }

    private static IEnumerable<FieldValue> Values(ComponentContent content) =>
        (content.Fields ?? []).SelectMany(field => Values(field, content.Data, "/data", "", 0));

    private static IEnumerable<FieldValue> Values(
        FieldSchema field, JsonElement parent, string way, string before, int depth)
    {
        var value = parent.ValueKind == JsonValueKind.Object && parent.TryGetProperty(field.Name, out var own)
            ? own : field.Default;
        var path = $"{way}/{field.Name.Replace("~", "~0", StringComparison.Ordinal).Replace("/", "~1", StringComparison.Ordinal)}";
        var label = before + (field.Label is { } key ? Words.Get(key) : field.Name);
        if (field.Type == "struct" && field.Fields is { } inner)
        {
            yield return new FieldValue(path, label, field, null, depth, IsHeading: true);
            var inside = value ?? default;
            foreach (var one in inner.SelectMany(one => Values(one, inside, path, "", depth + 1)))
            {
                yield return one;
            }
        }
        else if (field.Type == "list<struct>" && field.Fields is { } columns)
        {
            yield return new FieldValue(path, label, field, null, depth, IsHeading: true);
            var items = value is { ValueKind: JsonValueKind.Array } list ? list.EnumerateArray().ToArray() : [];
            for (var at = 0; at < items.Length; at++)
            {
                // The identity of a value is not for authors.
                foreach (var one in columns.Where(column => column.Type != "id")
                    .SelectMany(column => Values(column, items[at], $"{path}/{at}", $"{at + 1}. ", depth + 1)))
                {
                    yield return one;
                }
            }
        }
        else if (field.Type != "id")
        {
            yield return new FieldValue(path, label, field, value, depth, IsHeading: false);
        }
    }
}

/// <summary>A value with the way to it.</summary>
internal sealed record FieldValue(
    string Path, string Label, FieldSchema Schema, JsonElement? Value, int Depth, bool IsHeading);

/// <summary>
/// One value that can be edited. Every change goes to the disk at once. While one is on its way only the
/// last of those behind it waits, so writing never lags.
/// </summary>
public sealed partial class FieldViewModel : ObservableObject
{
    private readonly string owner;
    private readonly string path;
    private readonly ICommandBus commands;
    private bool taking;
    private bool sending;
    private bool joins;
    private (string Json, string Text)? waiting;
    /// <summary>What is written in the field is nothing that could be sent.</summary>
    private bool wrong;
    /// <summary>What the project has, as far as this field knows.</summary>
    private string taken = "";

    /// <summary>What is written in the field; for a choice its name.</summary>
    [ObservableProperty]
    public partial string Text { get; set; } = "";

    [ObservableProperty]
    public partial bool IsOn { get; set; }

    /// <summary>Why the value was not taken.</summary>
    [ObservableProperty]
    public partial string? Error { get; private set; }

    internal FieldViewModel(string owner, FieldValue value, ICommandBus commands)
    {
        this.owner = owner;
        this.commands = commands;
        path = value.Path;
        Label = value.Label;
        Depth = value.Depth;
        IsHeading = value.IsHeading;
        Choices = value.Schema.Values ?? [];
        Kind = value.Schema.Type switch
        {
            "string" or "color" => FieldKind.Text,
            "text" => FieldKind.LongText,
            "float" => FieldKind.Number,
            "int" => FieldKind.WholeNumber,
            "bool" => FieldKind.Switch,
            "enum" => FieldKind.Choice,
            _ => FieldKind.ReadOnly,
        };
        Take(value);
    }

    public string Label { get; }

    public int Depth { get; }

    /// <summary>Only a name for the fields below.</summary>
    public bool IsHeading { get; }

    public FieldKind Kind { get; }

    public IReadOnlyList<string> Choices { get; }

    /// <summary>The author has gone somewhere else: what comes next is another step.</summary>
    public void Leave() => joins = false;

    internal bool Fits(FieldValue value) =>
        value.Path == path && value.Label == Label && value.IsHeading == IsHeading;

    internal void Take(FieldValue value)
    {
        // What the author is writing is newer.
        var written = Written(value);
        if (sending || Error is not null && Same(written, taken))
        {
            return;
        }
        taking = true;
        taken = written;
        IsOn = value.Value is { ValueKind: JsonValueKind.True };
        if (!Same(Text, taken))
        {
            Text = taken;
        }
        Error = null;
        wrong = false;
        taking = false;
    }

    /// <summary>What was not sent yet is not sent any more.</summary>
    internal void Cancel() => waiting = null;

    /// <summary>Authors may write a number in another way than the project does, such as 10.0 on the way to 10.05.</summary>
    private bool Same(string one, string other) => one == other
        || Kind is FieldKind.Number or FieldKind.WholeNumber && Number(one) is { } number && number == Number(other);

    private static string Written(FieldValue value) => value.Value switch
    {
        null or { ValueKind: JsonValueKind.Null or JsonValueKind.Undefined } => "",
        { ValueKind: JsonValueKind.String } text => text.GetString()!,
        { } other => other.GetRawText(),
    };

    partial void OnTextChanged(string value)
    {
        if (taking || Kind is FieldKind.Switch or FieldKind.ReadOnly)
        {
            return;
        }
        if (Kind is not (FieldKind.Number or FieldKind.WholeNumber))
        {
            Send(Quoted(value), value);
        }
        else if (Number(value) is { } number)
        {
            Send(number, number);
        }
        else
        {
            waiting = null;
            wrong = true;
            Error = Words.Get(Kind == FieldKind.Number ? "Error.NotANumber" : "Error.NotAWholeNumber");
        }
    }

    partial void OnIsOnChanged(bool value)
    {
        if (!taking && Kind == FieldKind.Switch)
        {
            Send(value ? "true" : "false", value ? "true" : "false");
        }
    }

    private static string Quoted(string text) => JsonValue.Create(text).ToJsonString();

    /// <summary>A number as JSON has it. Authors may write a comma, whatever language they use.</summary>
    private string? Number(string text)
    {
        text = text.Trim().Replace(',', '.');
        if (Kind == FieldKind.WholeNumber)
        {
            return long.TryParse(text, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var whole)
                ? whole.ToString(CultureInfo.InvariantCulture) : null;
        }
        const NumberStyles Style = NumberStyles.AllowLeadingSign
            | NumberStyles.AllowDecimalPoint | NumberStyles.AllowExponent;
        return double.TryParse(text, Style, CultureInfo.InvariantCulture, out var number) && double.IsFinite(number)
            ? number.ToString("R", CultureInfo.InvariantCulture).Replace("E+", "e", StringComparison.Ordinal) : null;
    }

    private async void Send(string json, string text)
    {
        wrong = false;
        waiting = (json, text);
        if (sending)
        {
            return;
        }
        sending = true;
        while (waiting is { } next)
        {
            waiting = null;
            try
            {
                await commands.DispatchAsync(new SetFieldCommand(owner, path, next.Json, joins));
                joins = Kind is not (FieldKind.Switch or FieldKind.Choice);
                taken = next.Text;
                Error = wrong ? Error : null;
            }
            catch (BridgeException error)
            {
                Error = wrong ? Error : Mistakes.InWords(error);
            }
            catch (ObjectDisposedException)
            {
                waiting = null;
            }
        }
        sending = false;
    }
}
