// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Layout;
using Avalonia.Threading;
using Avalonia.Media;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// The workspaces where a thumb reaches them: the first ones, and one button for all others that shows
/// where the author is if it is there. Below the panels, or beside them when the phone lies.
/// </summary>
public sealed class PhoneBar : Border
{
    /// <summary>With a fourth one for the rest they still fit the narrowest phones.</summary>
    private const int Direct = 3;

    private readonly UniformGrid all = new();
    private bool isUpright = true;

    public PhoneBar()
    {
        Classes.Add("places");
        Child = all;
        AutomationProperties.SetName(this, Words.Get("Workspace.All"));
    }

    protected override Type StyleKeyOverride => typeof(Border);

    /// <summary>The phone stands; else the buttons are above each other.</summary>
    public bool IsUpright
    {
        get => isUpright;
        set
        {
            isUpright = value;
            Fit();
        }
    }

    public void Show(ShellViewModel shell)
    {
        var desk = shell.Desk;
        var (direct, rest) = (desk.Workspaces.Take(Direct).ToList(), desk.Workspaces.Skip(Direct).ToList());
        var elsewhere = rest.Find(one => one.Id == desk.Current);
        List<(string? Id, string Icon, string Name)> wanted =
        [
            .. direct.Select(one => ((string?)one.Id, IconOf(shell, one), WorkspaceBar.NameOf(one))),
            (null, elsewhere is null ? "More" : IconOf(shell, elsewhere), elsewhere is null ? Words.Get("Workspace.Others") : WorkspaceBar.NameOf(elsewhere)),
        ];
        var known = all.Children.OfType<Button>().ToList();
        // Who has the keyboard on a button keeps it.
        while (known.Count > wanted.Count)
        {
            all.Children.Remove(known[^1]);
            known.RemoveAt(known.Count - 1);
        }
        while (known.Count < wanted.Count)
        {
            var added = new Button { Classes = { "place" } };
            added.Click += (_, _) => Choose(added, shell);
            all.Children.Add(added);
            known.Add(added);
        }
        foreach (var (button, (id, icon, name)) in known.Zip(wanted))
        {
            var face = (id, icon, name);
            if (!Equals(button.Tag, face))
            {
                button.Tag = face;
                button.Content = FaceOf(icon, name, 2);
                AutomationProperties.SetName(button, name);
                button.ContextFlyout = desk.Workspaces.FirstOrDefault(one => one.Id == id) is { } there ? WorkspaceBar.MenuOf(button, there, shell) : null;
            }
            var front = id is null ? elsewhere is not null : id == desk.Current;
            button.Classes.Set("front", front);
            AutomationProperties.SetItemStatus(button, front ? Words.Get("Panel.Front") : null);
        }
        Fit();
    }

    /// <summary>A picture, and its name below it.</summary>
    internal static StackPanel FaceOf(string icon, string name, double spacing) => new()
    {
        Spacing = spacing,
        Children =
        {
            new Icon { Kind = icon, Size = 18, HorizontalAlignment = HorizontalAlignment.Center },
            new TextBlock { Text = name, TextTrimming = TextTrimming.CharacterEllipsis, TextAlignment = TextAlignment.Center },
        },
    };

    /// <summary>What the panel looks like that the workspace is there for.</summary>
    internal static string IconOf(ShellViewModel shell, Workspace one) =>
        (BuiltInPanels.MainOf(one) ?? one.Panels.FirstOrDefault()) is { } panel && shell.Registry.Find(panel) is { } known ? known.Icon : "Layout";

    private void Fit() => (all.Rows, all.Columns) = isUpright ? (1, all.Children.Count) : (all.Children.Count, 1);

    private static void Choose(Button button, ShellViewModel shell)
    {
        if (button.Tag is (string id, string _, string _))
        {
            shell.Arrange(desk => desk.GoTo(id));
            return;
        }
        var menu = new MenuFlyout();
        foreach (var one in shell.Desk.Workspaces.Skip(Direct))
        {
            var item = DeskView.Item(IconOf(shell, one), WorkspaceBar.NameOf(one), "", () => shell.Arrange(desk => desk.GoTo(one.Id)));
            item.Classes.Set("there", one.Id == shell.Desk.Current);
            menu.Items.Add(item);
        }
        menu.Items.Add(new Separator());
        menu.Items.Add(DeskView.Item("Plus", Words.Get("Workspace.New"), "", () => shell.Arrange(WorkspaceBar.WithOneMore)));
        // The one the author is in; a long press on it is not something everybody finds.
        var now = shell.Desk.Now;
        menu.Items.Add(DeskView.Item("Edit", Words.Get("Workspace.RenameThis", WorkspaceBar.NameOf(now)), "", () => Dispatcher.UIThread.Post(() => WorkspaceBar.Rename(button, now, shell))));
        if (shell.Desk.Workspaces.Count > 1)
        {
            menu.Items.Add(WorkspaceBar.Removal(now, shell, Words.Get("Workspace.RemoveThis", WorkspaceBar.NameOf(now))));
        }
        menu.ShowAt(button);
    }
}
