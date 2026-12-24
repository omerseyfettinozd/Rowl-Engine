// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json;
using System.Text.Json.Nodes;
using Rowl.Editor.Core.Cast;
using Rowl.Editor.Core.Models;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>What the inspector shows of a variable.</summary>
internal static class VariableCards
{
    public const string Whole = "file.variable";

    /// <summary>What it can hold. Others can be written in the file, such as lists of lists.</summary>
    public static readonly IReadOnlyList<string> Types =
        ["bool", "int", "float", "string", "list<string>", "list<int>", "list<float>", "map<string,string>", "map<string,int>", "map<string,float>", "map<string,bool>"];

    private static readonly IReadOnlyList<string> Scopes = ["game", "persistent"];

    /// <summary>Only a variable has a type and a value that it begins with.</summary>
    public static bool Is(JsonObject written) => written.ContainsKey("type") && written.ContainsKey("default") && !written.ContainsKey("format");

    public static IReadOnlyList<InspectorViewModel.Card> Of(string id, JsonObject written)
    {
        var type = Json.Text(written["type"]);
        IReadOnlyList<FieldSchema> fields =
        [
            new("type", "enum", "Variable.Type", null, Types, null),
            new("default", type, "Variable.Default", null, null, null),
            new("scope", "enum", "Variable.Scope", JsonElement.Parse("\"game\""), Scopes, null),
        ];
        var content = new ComponentContent(id, "", Whole, true, null, JsonSerializer.SerializeToElement(written, EngineJson.Default.JsonObject), fields);
        return [new InspectorViewModel.Card(content, id, "") { Title = Words.Get("Variable.Named", Json.Text(written["name"])) }];
    }
}
