// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.Tests;

public sealed class DeskTests
{
    private static readonly Area Room = new(0, 0, 1200, 800);

    private static readonly Desk Two = new(
        new Workspace("one", new SplitLayout(false, 0.5, new TabsLayout("a"), new SplitLayout(true, 0.25, new TabsLayout("b", "c"), new TabsLayout("d")))),
        new Workspace("two", new TabsLayout("a")));

    private static string Draw(PanelLayout? layout) => layout switch
    {
        TabsLayout tabs => $"[{string.Join('|', tabs.Tabs.Select(tab => tab == tabs.Front ? tab + "*" : tab))}]",
        SplitLayout split => $"({Draw(split.First)} {(split.Stacked ? '/' : '-')} {Draw(split.Second)})",
        _ => "",
    };

    private static string Draw(Desk desk) => Draw(desk.Now.Tiles);

    [Fact]
    public void A_new_panel_shares_the_longer_side()
    {
        var desk = new Desk(new Workspace("one", (PanelLayout?)null));
        desk = desk.Open("a", Room);
        Assert.Equal("[a*]", Draw(desk));
        desk = desk.Open("b", Room);
        Assert.Equal("([a*] - [b*])", Draw(desk));
        desk = desk.Open("c", Room);
        Assert.Equal("([a*] - ([b*] / [c*]))", Draw(desk));
        // 600 by 400 has room for two beside each other, 300 by 400 only for two above each other.
        desk = desk.Open("d", Room).Open("e", Room);
        Assert.Equal("([a*] - ([b*] / ([c*] - ([d*] / [e*]))))", Draw(desk));
        desk = desk.Open("f", Room);
        Assert.Equal("([a*] - ([b*] / ([c*] - ([d*] / [e|f*]))))", Draw(desk));
        Assert.Equal("f", desk.Now.Focus);
        // One that is there comes to the front.
        Assert.Equal("([a*] - ([b*] / ([c*] - ([d*] / [e*|f]))))", Draw(desk.Open("e", Room)));
    }

    [Fact]
    public void Neighbours_are_found_by_their_edges()
    {
        string? Go(string from, PanelSide side) => Two.Neighbour(from, side, Room);
        Assert.Equal("d", Go("a", PanelSide.Right));
        Assert.Equal(("a", "a", "b", "d"), (Go("b", PanelSide.Left), Go("d", PanelSide.Left), Go("d", PanelSide.Above), Go("c", PanelSide.Below)));
        Assert.All([PanelSide.Left, PanelSide.Above, PanelSide.Below, PanelSide.Inside], side => Assert.Null(Go("a", side)));
        Assert.Null(Go("x", PanelSide.Left));
    }

    [Fact]
    public void Boxes_are_swapped_turned_and_made_larger()
    {
        Assert.Equal("([b*|c] - ([a*] / [d*]))", Draw(Two.Swap("a", "c")));
        Assert.Same(Two, Two.Swap("b", "c"));
        Assert.Equal("([a*] - ([b*|c] - [d*]))", Draw(Two.Turn("d")));
        Assert.Equal("([a*] / ([b*|c] / [d*]))", Draw(Two.Turn("a")));
        double Share(Desk desk, bool inner) => ((SplitLayout)desk.Now.Tiles!) is var outer && inner ? ((SplitLayout)outer.Second).Share : outer.Share;
        Assert.Equal(0.5 + (32 / 1200.0), Share(Two.MoveEdge("d", false, 32, Room), false), 6);
        Assert.Equal(0.25 + (32 / 800.0), Share(Two.MoveEdge("d", true, 32, Room), true), 6);
        Assert.Equal(Desk.LeastHeight / 800, Share(Two.MoveEdge("d", true, -320, Room), true), 6);
        Assert.Equal(Desk.LeastWidth / 1200, Share(Two.MoveEdge("a", false, -900, Room), false), 6);
        Assert.Same(Two, Two.MoveEdge("a", true, 32, Room));
    }

    [Fact]
    public void Panels_leave_their_box_and_come_back()
    {
        Assert.Equal("([a*] - (([c*] / [b*]) / [d*]))", Draw(Two.Move("c", "c", PanelSide.Above)));
        Assert.Equal("(([a*] - ([b*] / [d*])) / [c*])", Draw(Two.MoveToEdge("c", PanelSide.Below)));
        var loose = Two.Loosen("c", new Area(10, 20, 5, double.NaN));
        Assert.Equal("([a*] - ([b*] / [d*]))", Draw(loose));
        Assert.Equal(new Area(10, 20, Desk.LeastWidth, Desk.LeastHeight), loose.Now.Loose.Single().Area);
        Assert.Equal("c", loose.Now.Focus);
        Assert.Equal("([a|c*] - ([b*] / [d*]))", Draw(loose.Move("c", "a", PanelSide.Inside)));
        Assert.Equal(4, loose.Fasten("c", Room).Now.Tiles!.Panels.Count());
        var stack = loose.Loosen("b", Room).FocusOn("c");
        Assert.Equal(["b", "c"], stack.Now.Loose.Select(one => one.Panel));
        Assert.Same(stack, stack.FocusOn("c"));
    }

    [Fact]
    public void Every_panel_keeps_enough_room_as_long_as_there_is_any()
    {
        var layout = Two.MoveEdge("a", false, -300, Room).Now.Tiles!;
        Assert.Equal((520, 360), layout.Least);
        Assert.All(layout.Boxes(new Area(5, 5, 520, 360)), box => Assert.Equal((260, true), (box.Area.Width, box.Area.Height >= 180)));
        // Too little for all: everybody gets its share of it.
        Assert.All(layout.Boxes(new Area(0, 0, 400, 100)), box => Assert.True(box.Area is { Width: > 40, Height: > 20 }));
        Assert.Equal([(false, 1200.0), (true, 900.0)], ((SplitLayout)layout).Edges(Room).Select(edge => (edge.Split.Stacked, edge.Area.Width)));
        Assert.Equal(new Area(100, 0, 200, 100), new Area(500, -50, 200, 300).Within(new Area(0, 0, 300, 100)));
    }

    [Theory]
    [InlineData(2, 400, null, PanelSide.Left, "([c*] - ([a*] - ([b*] / [d*])))")]
    [InlineData(1190, 400, null, PanelSide.Right, "(([a*] - ([b*] / [d*])) - [c*])")]
    [InlineData(300, 5, null, PanelSide.Above, "([c*] / ([a*] - ([b*] / [d*])))")]
    [InlineData(300, 30, "a", PanelSide.Inside, "([a|c*] - ([b*] / [d*]))")]
    [InlineData(300, 400, "a", PanelSide.Inside, "([a|c*] - ([b*] / [d*]))")]
    [InlineData(560, 400, "a", PanelSide.Right, "(([a*] - [c*]) - ([b*] / [d*]))")]
    [InlineData(900, 780, "d", PanelSide.Below, "([a*] - ([b*] / ([d*] / [c*])))")]
    [InlineData(900, 60, "b", PanelSide.Above, "([a*] - (([c*] / [b*]) / [d*]))")]
    public void A_panel_goes_where_somebody_lets_go_of_it(double x, double y, string? target, PanelSide side, string expected)
    {
        var drop = Drop.At(Two, "c", Room, x, y, 34)!;
        Assert.Equal((target, side), (drop.Target, drop.Side));
        Assert.True(drop.Mark.Has(x, y));
        Assert.Equal(expected, Draw(drop.Do(Two, "c")));
        Assert.Equal(expected, Draw(drop.Do(Two.Loosen("c", Room), "c")));
    }

    [Fact]
    public void A_panel_let_go_of_where_it_is_stays()
    {
        Assert.Null(Drop.At(Two, "a", Room, 300, 400, 34));
        Assert.Null(Drop.At(Two, "a", Room, 560, 400, 34));
        Assert.Null(Drop.At(Two, "c", Room, 900, 100, 34));
        Assert.Null(Drop.At(Two, "a", Room, -1, 400, 34));
        Assert.Null(Drop.At(new Desk(new Workspace("one", new TabsLayout("a"))), "a", Room, 1, 400, 34));
        var empty = new Desk(new Workspace("one", (PanelLayout?)null)).SetApart("a", Room);
        Assert.Equal("[a*]", Draw(Drop.At(empty, "a", Room, 300, 400, 34)!.Do(empty, "a")));
    }

    [Fact]
    public void Tabs_are_put_into_another_order()
    {
        Assert.Equal("([a*] - ([c*|b] / [d*]))", Draw(Two.MoveToTab("c", "b", "b")));
        Assert.Equal("([a*] - ([c|b*] / [d*]))", Draw(Two.MoveToTab("b", "b", null)));
        Assert.Equal("([b|a*|c] / [d*])", Draw(Two.MoveToTab("a", "b", "c")));
        Assert.Same(Two, Two.MoveToTab("a", "b", "d"));
        Assert.Same(Two, Two.MoveToTab("a", "x", null));
    }

    [Fact]
    public void A_panel_with_its_own_window_is_nowhere_else()
    {
        var desk = Two.SetApart("a", new Area(0, 0, 500, 400));
        Assert.True(desk.IsApart("a") && desk.IsSeen("a"));
        Assert.All(desk.Workspaces, one => Assert.False(one.Has("a")));
        Assert.Same(desk, desk.Open("a", Room));
        Assert.Equal(700, desk.Place("a", new Area(0, 0, 700, 400)).Apart.Single().Area.Width);
        var back = desk.GoTo("two").Fasten("a", Room);
        Assert.Equal("[a*]", Draw(back));
        Assert.Empty(back.Apart);
        Assert.Empty(desk.Close("a").Apart);
    }

    [Fact]
    public void One_panel_has_all_the_room_for_a_while()
    {
        var full = Two.ToggleFull("c");
        Assert.Equal(("c", "c", "c"), (full.Now.Full, full.Now.Focus, ((TabsLayout)((SplitLayout)((SplitLayout)full.Now.Tiles!).Second).First).Front));
        Assert.True(full.IsSeen("c"));
        Assert.False(full.IsSeen("a"));
        Assert.Null(full.ToggleFull("c").Now.Full);
        Assert.Null(full.LeaveFull().Now.Full);
        Assert.Null(full.FocusOn("a").Now.Full);
        Assert.Null(full.Open("e", Room).Now.Full);
        Assert.Null(full.Close("c").Now.Full);
        Assert.Equal("d", full.ToggleFull("d").Now.Full);
    }

    [Fact]
    public void Workspaces_come_and_go()
    {
        var desk = Two.AddWorkspace("Ses").AddWorkspace("Çeviri");
        Assert.Equal(("own-2", null), (desk.Current, desk.Now.Tiles));
        Assert.Equal(["one", "two", "own-1", "own-2"], desk.Workspaces.Select(one => one.Id));
        desk = desk.RemoveWorkspace("own-1");
        Assert.Equal("own-2", desk.Current);
        Assert.Equal("two", desk.RemoveWorkspace("own-2").Current);
        Assert.Equal("Yazı", desk.Rename("one", " Yazı ").Workspaces[0].Name);
        Assert.Same(desk, desk.Rename("one", " "));
        Assert.Single(Two.RemoveWorkspace("one").RemoveWorkspace("two").Workspaces);
        Assert.Same(Two, Two.GoTo("three"));

        var sent = Two.Send("d", "two", Room);
        Assert.Equal(("one", "([a*] - [b*|c])", "([a*] - [d*])"), (sent.Current, Draw(sent), Draw(sent.GoTo("two"))));
        Assert.Equal("[a*]", Draw(Two.Send("a", "two", Room).GoTo("two")));
        Assert.Same(Two, Two.Send("d", "one", Room));
    }

    [Fact]
    public void A_desk_is_saved_and_found_again()
    {
        var desk = Two.Loosen("c", new Area(1, 2, 300, 200)).AddWorkspace("Ses").Open("e", Room).ToggleFull("e").SetApart("d", Room);
        var again = Desk.Load(desk.Save(), _ => true)!;
        Assert.Equal(desk.Save(), again.Save());
        Assert.Equal(("own-1", "e", "e"), (again.Current, again.Now.Full, again.Now.Focus));
        var less = Desk.Load(desk.Save(), panel => panel is not ("d" or "e"))!;
        Assert.Empty(less.Apart);
        Assert.Equal((null, null, null), (less.Now.Tiles, less.Now.Full, less.Now.Focus));
        foreach (var bad in new[] { "", "{", "null", "[]", "{}", """{"workspaces":[]}""", """{"workspaces":[null,{}]}""" })
        {
            Assert.Null(Desk.Load(bad, _ => true));
        }
        var odd = Desk.Load("""{"workspaces":[{"id":"x"},{"id":"x"}],"current":"y","apart":[null,{"panel":"a"}]}""", _ => true)!;
        Assert.Equal((1, "x", 0), (odd.Workspaces.Count, odd.Current, odd.Apart.Count));
    }

    [Fact]
    public void Whatever_is_done_every_panel_is_at_one_place()
    {
        var random = new Random(11);
        string[] names = ["a", "b", "c", "d", "e", "f"];
        var desk = Two;
        for (var step = 0; step < 30_000; step++)
        {
            string Any() => names[random.Next(names.Length)];
            string Where() => desk.Workspaces[random.Next(desk.Workspaces.Count)].Id;
            var side = (PanelSide)random.Next(5);
            var (panel, before) = (Any(), desk);
            desk = random.Next(19) switch
            {
                0 or 1 => desk.Open(panel, Room),
                2 => desk.Close(panel),
                3 => desk.Move(panel, Any(), side),
                4 => desk.MoveToEdge(panel, side),
                5 => desk.Swap(panel, Any()),
                6 => desk.Send(panel, Where(), Room),
                7 => desk.Loosen(panel, new Area(random.Next(500), 0, 300, 300)),
                8 => desk.Fasten(panel, Room),
                9 => desk.SetApart(panel, Room),
                10 => desk.ToggleFull(panel),
                11 => desk.Turn(panel),
                12 => desk.MoveEdge(panel, random.Next(2) == 0, random.Next(-900, 900), Room),
                13 => desk.GoTo(Where()),
                14 => desk.Workspaces.Count < 5 ? desk.AddWorkspace("x") : desk.RemoveWorkspace(Where()),
                15 => desk.LeaveFull(),
                17 => desk.MoveToTab(panel, Any(), random.Next(2) == 0 ? null : Any()),
                16 => desk.Neighbour(panel, side, Room) is { } beside ? desk.FocusOn(beside) : desk,
                _ => desk.FocusOn(panel),
            };
            foreach (var one in desk.Workspaces)
            {
                Assert.Equal(one.Panels.Distinct(), one.Panels);
                Assert.True(one.Focus is null ? !one.Panels.Any() || step == 0 || one.Id is "one" or "two" : one.Has(one.Focus), $"{step}: {one}");
                Assert.True(one.Full is null || one.Has(one.Full));
                Assert.DoesNotContain(one.Panels, desk.IsApart);
            }
            Assert.Equal(desk.Apart.Distinct(), desk.Apart);
            if (step % 500 == 0)
            {
                Assert.Equal(desk.Save(), Desk.Load(desk.Save(), _ => true)!.Save());
            }
        }
    }

    [Fact]
    public void Columns_without_room_become_tabs_of_the_main_one()
    {
        var right = new SplitLayout(true, 0.5, new TabsLayout("d"), new TabsLayout("e"));
        var inner = new SplitLayout(false, 0.6, new TabsLayout("m", "n"), right);
        var all = new SplitLayout(false, 0.25, new TabsLayout("a", "b"), inner);
        string Seen(PanelLayout? tiles, double width, string? focus = null, string? main = "m") => string.Join(" | ", Fold.Of(tiles, main, Room with { Width = width })
            .Boxes(Room with { Width = width }, focus).Select(one => $"{string.Join(' ', one.Box.Tabs)} ({one.Box.Front})"));

        // 0.75 * 0.6 of 800 is less than what is needed, of 850 it is enough.
        Assert.Equal("a b (a) | m n (m) | d (d) | e (e)", Seen(all, 900));
        Assert.Equal("a b m n (m) | d (d) | e (e)", Seen(all, 800));
        Assert.Equal("a b m n (b) | d (d) | e (e)", Seen(all, 800, "b"));
        Assert.Equal("a b m n (m) | d (d) | e (e)", Seen(all, 800, "d"));
        Assert.Equal(inner, Fold.Of(all, "m", Room with { Width = 800 }).Rest);
        // On the other side, and from both.
        var mirrored = new SplitLayout(false, 0.75, new SplitLayout(false, 0.4, new TabsLayout("d"), new TabsLayout("m")), new TabsLayout("a"));
        Assert.Equal("d (d) | m a (m)", Seen(mirrored, 800));
        var many = new SplitLayout(false, 0.2, new TabsLayout("x"), all);
        Assert.Equal("x a b m n (m) | d (d) | e (e)", Seen(many, 640));
        // Two columns stay, and so does everything where there is room, or nothing that it is there for.
        Assert.Equal("m (m) | d (d)", Seen(new SplitLayout(false, 0.3, new TabsLayout("m"), new TabsLayout("d")), 640));
        Assert.Equal(4, Seen(many, 1000).Split('|').Length - 1);
        Assert.Equal("a b (a) | m n (m) | d (d) | e (e)", Seen(all, 640, main: null));
        Assert.Equal("a b (a) | m n (m) | d (d) | e (e)", Seen(all, 0));
        Assert.Equal("", Seen(null, 640));
        Assert.True(Fold.Of(all, "m", Room with { Width = 700 }).IsLike(Fold.Of(all, "m", Room with { Width = 800 })));
        Assert.False(Fold.Of(all, "m", Room with { Width = 700 }).IsLike(Fold.Of(all, "m", Room with { Width = 900 })));
    }
}
