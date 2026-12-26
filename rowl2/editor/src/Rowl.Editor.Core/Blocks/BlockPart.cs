// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;

namespace Rowl.Editor.Core.Blocks;

/// <summary>A piece of the sentence that says what a block does.</summary>
/// <param name="At">Where the value is in the blocks, such as <c>/blocks/0/do/1/of/0</c>.</param>
/// <param name="Label">What it is, for whoever does not see it.</param>
public abstract record BlockPart(string At, string Label);

public sealed record BlockWord(string Text) : BlockPart("", "");

public enum BoxKind
{
    Number,
    Text,

    /// <summary>The name of a function or a value in the script.</summary>
    Name,

    /// <summary>Names with commas between them.</summary>
    Names,

    Note,
    Code,
}

/// <summary>Something that is written.</summary>
/// <param name="HasList">Something else can stand there instead.</param>
public sealed record BlockBox(string At, string Label, string Text, BoxKind Kind, bool HasList) : BlockPart(At, Label);

/// <summary>Something that is chosen from a list.</summary>
/// <param name="IsEmpty">Nothing was chosen yet.</param>
public sealed record BlockPick(string At, string Label, string Text, string Icon = "", bool IsEmpty = false) : BlockPart(At, Label);

/// <summary>Brings one more, such as another condition.</summary>
public sealed record BlockMore(string At, string Label) : BlockPart(At, Label);

/// <summary>A value that is made of others.</summary>
public sealed record BlockGroup(string At, string Label, IReadOnlyList<BlockPart> Parts) : BlockPart(At, Label);

/// <summary>Something that can be done with a place in the blocks.</summary>
public sealed record BlockChoice(string Icon, string Name, string Detail, Action Run);

/// <summary>A line of the list of blocks.</summary>
/// <param name="Node">What it stands for; it stays the same while the block is moved.</param>
/// <param name="Kind">The kind of the block, or <c>case</c>, <c>otherwise</c> or <c>add</c>.</param>
/// <param name="Body">Where the blocks inside it are; empty if nothing can be in it.</param>
/// <param name="Inside">How many are directly in it.</param>
public sealed record BlockRow(
    JsonNode Node, string At, string Kind, int Depth, string Icon, IReadOnlyList<BlockPart> Parts, string Body = "", int Inside = 0, bool HasGap = false)
{
    /// <summary>What it says as one text.</summary>
    public string Text => BlockText.Say(Parts);

    public bool IsAdd => Kind == "add";

    /// <summary>A part of a block that belongs to the row where the block begins.</summary>
    public bool IsBranch => Kind is "case" or "otherwise";
}

public static class BlockText
{
    public static string Say(IEnumerable<BlockPart> parts) => string.Join(' ', parts.Select(part => part switch
    {
        BlockWord word => word.Text,
        BlockBox box => box.Text,
        BlockPick pick => pick.Text,
        BlockGroup group => Say(group.Parts),
        _ => "",
    }).Where(text => text.Length > 0));

    /// <summary>Whether these are the same places, whatever is in them; then nothing new has to be made to show them.</summary>
    public static bool IsAlike(IReadOnlyList<BlockPart> one, IReadOnlyList<BlockPart> other) =>
        one.Count == other.Count && one.Zip(other).All(pair => pair switch
        {
            (BlockWord a, BlockWord b) => a.Text == b.Text,
            (BlockBox a, BlockBox b) => a.Kind == b.Kind && a.HasList == b.HasList,
            (BlockGroup a, BlockGroup b) => IsAlike(a.Parts, b.Parts),
            var (a, b) => a.GetType() == b.GetType(),
        });
}

/// <summary>What the project and the engine have that can be chosen in blocks.</summary>
/// <param name="Names">The answer of the engine to <c>script_names</c>.</param>
/// <param name="Objects">The names of the objects of the scene.</param>
/// <param name="Fields">Such as <c>sprite.opacity</c>, with what they are and what type they have.</param>
public sealed record BlockFacts(
    IReadOnlyList<BlockVariable> Variables, IReadOnlyDictionary<string, IReadOnlyList<string>> Names, IReadOnlyList<string> Sounds,
    IReadOnlyList<string> Objects, IReadOnlyList<BlockField> Fields)
{
    public static BlockFacts None { get; } = new([], new Dictionary<string, IReadOnlyList<string>>(), [], [], []);

    /// <summary>The type of a variable: <c>int</c>, <c>list</c>, <c>map</c>...; empty for one that nobody knows.</summary>
    public string TypeOf(string variable) => Variables.FirstOrDefault(one => one.Name == variable)?.Type.Split('<')[0] ?? "";
}

public sealed record BlockVariable(string Name, string Type, string About);

public sealed record BlockField(string Name, string About, string Type);
