// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.Tests;

public sealed class LayoutTests
{
    private static readonly PanelLayout Three =
        new SplitLayout(false, 0.3, new TabsLayout("a"), new TabsLayout("b", "c"));

    /// <summary>A short picture of a layout: <c>[a|b*]</c> are tabs, <c>(x - y)</c> and <c>(x / y)</c> halves.</summary>
    private static string Draw(PanelLayout? layout) => layout switch
    {
        TabsLayout tabs => $"[{string.Join('|', tabs.Tabs.Select(tab => tab == tabs.Front ? tab + "*" : tab))}]",
        SplitLayout split => $"({Draw(split.First)} {(split.Stacked ? '/' : '-')} {Draw(split.Second)})",
        _ => "",
    };

    [Theory]
    [InlineData("a", "c", PanelSide.Inside, "[b|c|a*]")]
    [InlineData("a", "b", PanelSide.Below, "([b*|c] / [a*])")]
    [InlineData("a", "b", PanelSide.Above, "([a*] / [b*|c])")]
    [InlineData("b", "a", PanelSide.Left, "(([b*] - [a*]) - [c*])")]
    [InlineData("b", "a", PanelSide.Right, "(([a*] - [b*]) - [c*])")]
    [InlineData("b", "c", PanelSide.Above, "([a*] - ([b*] / [c*]))")]
    [InlineData("b", "c", PanelSide.Inside, "([a*] - [c|b*])")]
    [InlineData("a", "a", PanelSide.Left, "([a*] - [b*|c])")]
    [InlineData("a", "x", PanelSide.Left, "([a*] - [b*|c])")]
    public void Every_panel_goes_everywhere(string panel, string target, PanelSide side, string expected) =>
        Assert.Equal(expected, Draw(Three.Move(panel, target, side)));

    [Fact]
    public void A_closed_panel_comes_back()
    {
        var closed = Three.Without("a")!;
        Assert.Equal("[b*|c]", Draw(closed));
        Assert.Equal("([a*] - [b*|c])", Draw(closed.Move("a", "b", PanelSide.Left)));
        Assert.Null(closed.Without("b")!.Without("c"));
        Assert.Equal("([a*] - [b|c*])", Draw(Three.Show("c")));
        Assert.Equal("([a*] - [b*|c])", Draw(Three.Show("x")));
    }

    [Theory]
    [InlineData(0.5, 0.5)]
    [InlineData(-3, 0.1)]
    [InlineData(1, 0.9)]
    [InlineData(double.NaN, 0.5)]
    public void Nothing_becomes_too_small(double wanted, double given)
    {
        var inner = new SplitLayout(true, 0.4, new TabsLayout("a"), new TabsLayout("b"));
        var outer = new SplitLayout(false, 0.4, inner, new TabsLayout("c"));
        var changed = (SplitLayout)outer.Resize(inner, wanted);
        Assert.Equal((0.4, given), (changed.Share, ((SplitLayout)changed.First).Share));
    }

    [Fact]
    public void A_layout_is_saved_and_found_again()
    {
        var text = Three.Show("c").Save();
        Assert.Equal("([a*] - [b|c*])", Draw(PanelLayout.Load(text, _ => true)));
        Assert.Equal("([a*] - [b*])", Draw(PanelLayout.Load(text, panel => panel != "c")));
        Assert.Null(PanelLayout.Load(text, _ => false));
        // By hand or from a broken disk.
        Assert.Equal("[a*]", Draw(PanelLayout.Load(text.Replace("\"b\"", "\"a\"", StringComparison.Ordinal), panel => panel == "a")));
        foreach (var bad in new[] { "", "{", "null", "[]", "{}", "{\"$type\":\"x\"}", "{\"$type\":\"split\"}", "{\"$type\":\"tabs\"}" })
        {
            Assert.Null(PanelLayout.Load(bad, _ => true));
        }
    }

    [Fact]
    public void Whatever_is_moved_nothing_gets_lost()
    {
        var random = new Random(7);
        var names = new[] { "a", "b", "c", "d", "e", "f" };
        PanelLayout layout = new TabsLayout(names);
        for (var step = 0; step < 20_000; step++)
        {
            string Any() => names[random.Next(names.Length)];
            layout = layout.Move(Any(), Any(), (PanelSide)random.Next(5)).Show(Any());
            Assert.Equal(names, layout.Panels.Order());
        }
        Assert.Equal(Draw(layout), Draw(PanelLayout.Load(layout.Save(), _ => true)));
    }
}
