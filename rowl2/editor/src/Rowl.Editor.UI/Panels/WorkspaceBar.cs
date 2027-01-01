// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.VisualTree;
using Rowl.Editor.Core;
using Rowl.Editor.Core.Panels;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>The workspaces below each other beside the panels, and a button for one more. Panels can be let go of here.</summary>
public sealed class WorkspaceBar : Border
{
    private readonly StackPanel all = new() { Spacing = 2 };
    private ShellViewModel? shell;

    public WorkspaceBar()
    {
        Classes.Add("workspaces");
        // There may be more of them than fit below each other.
        Child = new ScrollViewer { Content = all, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, VerticalScrollBarVisibility = ScrollBarVisibility.Hidden };
        AutomationProperties.SetName(this, Words.Get("Workspace.All"));
    }

    protected override Type StyleKeyOverride => typeof(Border);

    public static string NameOf(Workspace one) => one.Name ?? Words.Get($"Workspace.{one.Id}");

    public void Show(ShellViewModel model)
    {
        shell = model;
        var desk = model.Desk;
        if (!all.Children.OfType<Button>().SkipLast(1).Select(button => (button.Tag, button.DataContext)).SequenceEqual(
            desk.Workspaces.Select(one => ((object?)one.Id, (object?)(PhoneBar.IconOf(model, one), NameOf(one))))))
        {
            all.Children.Clear();
            foreach (var one in desk.Workspaces)
            {
                all.Children.Add(Choice(one));
            }
            var add = new Button { Classes = { "icon" }, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 4), Content = new Icon { Kind = "Plus" } };
            ToolTip.SetTip(add, Words.Get("Workspace.New"));
            AutomationProperties.SetName(add, Words.Get("Workspace.New"));
            add.Click += (_, _) => model.Arrange(WithOneMore);
            all.Children.Add(add);
        }
        foreach (var button in all.Children.OfType<Button>())
        {
            var front = button.Tag as string == desk.Current;
            button.Classes.Set("front", front);
            if (front)
            {
                button.BringIntoView();
            }
            AutomationProperties.SetItemStatus(button, front ? Words.Get("Panel.Front") : null);
        }
    }

    /// <summary>The workspace at a place, seen from another control.</summary>
    internal static string? At(Visual from, Point place) => Of(from)?.all.Children.OfType<Button>().FirstOrDefault(button =>
        button.Tag is string && from.TranslatePoint(place, button) is { } inside && new Rect(button.Bounds.Size).Contains(inside))?.Tag as string;

    /// <summary>Shows that something would go there.</summary>
    internal static void Mark(Visual from, string? workspace)
    {
        foreach (var button in Of(from)?.all.Children.OfType<Button>() ?? [])
        {
            button.Classes.Set("target", workspace is not null && button.Tag as string == workspace);
        }
    }

    private static WorkspaceBar? Of(Visual from) =>
        from.FindAncestorOfType<MainView>()?.GetVisualDescendants().OfType<WorkspaceBar>().FirstOrDefault();

    internal static Desk WithOneMore(Desk desk) => desk.AddWorkspace(Unused(desk));

    /// <summary>A number that no workspace has in its name.</summary>
    private static string Unused(Desk desk) => Enumerable.Range(desk.Workspaces.Count + 1, 100)
        .Select(number => Words.Get("Workspace.Own", number))
        .First(name => desk.Workspaces.All(one => NameOf(one) != name));

    private Button Choice(Workspace one)
    {
        var (icon, name) = (PhoneBar.IconOf(shell!, one), NameOf(one));
        var button = new Button { Classes = { "place" }, Tag = one.Id, DataContext = (icon, name), Content = PhoneBar.FaceOf(icon, name, 4) };
        // Long names do not fit.
        ToolTip.SetTip(button, name);
        AutomationProperties.SetName(button, name);
        button.Click += (_, _) => shell!.Arrange(desk => desk.GoTo(one.Id));
        button.DoubleTapped += (_, _) => Rename(button, one, shell!);
        button.ContextFlyout = MenuOf(button, one, shell!);
        return button;
    }

    /// <summary>What can be done with a workspace.</summary>
    internal static MenuFlyout MenuOf(Button button, Workspace one, ShellViewModel shell)
    {
        var menu = new MenuFlyout();
        menu.Items.Add(DeskView.Item("Edit", Words.Get("Workspace.Rename"), "", () => Rename(button, one, shell)));
        var remove = Removal(one, shell, Words.Get("Workspace.Remove"));
        menu.Items.Add(remove);
        menu.Opening += (_, _) => remove.IsEnabled = shell.Desk.Workspaces.Count > 1;
        return menu;
    }

    internal static MenuItem Removal(Workspace one, ShellViewModel shell, string text)
    {
        var remove = DeskView.Item("Trash", text, "", () => shell.Arrange(desk => desk.RemoveWorkspace(one.Id)));
        remove.Classes.Add("danger");
        return remove;
    }

    /// <summary>What was written counts however the box is left, only not with Escape.</summary>
    internal static void Rename(Button button, Workspace one, ShellViewModel shell)
    {
        var box = new TextBox { Text = NameOf(one), Width = 200, MaxLength = 40 };
        AutomationProperties.SetName(box, Words.Get("Workspace.Rename"));
        var flyout = new Flyout { Content = box };
        var keep = true;
        box.KeyDown += (_, what) =>
        {
            if (what.Key is Key.Enter or Key.Escape)
            {
                (keep, what.Handled) = (what.Key == Key.Enter, true);
                flyout.Hide();
            }
        };
        flyout.Opened += (_, _) =>
        {
            box.Focus();
            box.SelectAll();
        };
        flyout.Closed += (_, _) =>
        {
            if (keep && box.Text != NameOf(one))
            {
                shell.Arrange(desk => desk.Rename(one.Id, box.Text ?? ""));
            }
        };
        FlyoutBase.SetAttachedFlyout(button, flyout);
        flyout.ShowAt(button);
    }
}
