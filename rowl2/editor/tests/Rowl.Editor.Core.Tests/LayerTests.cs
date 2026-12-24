// SPDX-License-Identifier: FSL-1.1-MIT
using System.Reflection;
using System.Text.RegularExpressions;
using Rowl.Editor.Core.Panels;
using Rowl.Tests;

namespace Rowl.Editor.Core.Tests;

public sealed partial class LayerTests
{
    private const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance
        | BindingFlags.Static | BindingFlags.DeclaredOnly;

    private static readonly Assembly Core = typeof(IPanelDescriptor).Assembly;

    [Fact]
    public void The_core_knows_no_user_interface()
    {
        var used = Core.GetReferencedAssemblies().Select(name => name.Name!);
        Assert.DoesNotContain(used, name => name.StartsWith("Avalonia", StringComparison.Ordinal)
            || name.StartsWith("Dock", StringComparison.Ordinal) || name.StartsWith("Rowl.Editor", StringComparison.Ordinal));
    }

    [Fact]
    public void Services_do_not_know_what_shows_them()
    {
        var wrong = from type in Core.GetTypes()
                    where type.Namespace is { } space && !IsView(space)
                    from used in Uses(type)
                    where used.Namespace is { } other && IsView(other)
                    select $"{type} -> {used}";
        Assert.Empty(wrong);

        static bool IsView(string space) => $"{space}.".StartsWith("Rowl.Editor.Core.ViewModels.", StringComparison.Ordinal);
    }

    [Fact]
    public void Panels_do_not_know_each_other()
    {
        var panels = Core.GetTypes().Where(type => type.IsAssignableTo(typeof(IPanelViewModel)) && !type.IsAbstract).ToList();
        Assert.True(panels.Count >= 4);
        var wrong = from panel in panels
                    from used in Uses(panel)
                    where used != panel && panels.Contains(used) || used.Name.StartsWith("Shell", StringComparison.Ordinal)
                    select $"{panel} -> {used}";
        Assert.Empty(wrong);
    }

    /// <summary>All types that members, their parameters and the insides of methods name.</summary>
    private static IEnumerable<Type> Uses(Type type)
    {
        var named = type.GetFields(All).Select(field => field.FieldType)
            .Concat(type.GetProperties(All).Select(property => property.PropertyType))
            .Concat(type.GetInterfaces())
            .Append(type.BaseType ?? typeof(object));
        var methods = type.GetMethods(All).Cast<MethodBase>().Concat(type.GetConstructors(All)).ToList();
        named = named.Concat(methods.SelectMany(method => method.GetParameters()).Select(one => one.ParameterType))
            .Concat(type.GetMethods(All).Select(method => method.ReturnType))
            .Concat(methods.SelectMany(method => method.GetMethodBody()?.LocalVariables ?? []).Select(one => one.LocalType));
        return named.SelectMany(Parts).Concat(type.GetNestedTypes(All).SelectMany(Uses)).Distinct();
    }

    private static IEnumerable<Type> Parts(Type type) =>
        type.HasElementType ? Parts(type.GetElementType()!)
        : type.IsGenericType ? type.GetGenericArguments().SelectMany(Parts).Append(type)
        : [type];

    [Fact]
    public void All_words_are_there_in_every_language()
    {
        Assert.Equal(["en", "tr"], Words.Languages.Select(one => one.Code).Order());
        Assert.Equal(Words.Keys("en").Order(), Words.Keys("tr").Order());
        var schemas = Path.Combine(GameFolder.Engine, "schemas");
        var labels = Directory.EnumerateFiles(schemas, "*.json", SearchOption.AllDirectories)
            .SelectMany(file => Label().Matches(File.ReadAllText(file))).Select(match => match.Groups[1].Value).ToHashSet();
        Assert.True(labels.Count > 50, $"{labels.Count}");
        Assert.Empty(labels.Except(Words.Keys("tr")));
    }

    [GeneratedRegex("\"(Schema\\.[A-Za-z.]+)\"")]
    private static partial Regex Label();
}
