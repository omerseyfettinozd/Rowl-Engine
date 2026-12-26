// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Data;
using Avalonia.Input;
using Rowl.Editor.Core;
using Rowl.Editor.UI.Theme;

namespace Rowl.Editor.UI.Panels;

/// <summary>
/// Where a common place is, who one is, and what lets one in there. The panel and the home screen ask for
/// the same, each with its own properties.
/// </summary>
internal sealed class ShareFields : StackPanel
{
    private readonly TextBox secret = new() { Name = "ShareSecret", PasswordChar = '•' };
    private readonly StackPanel secrets;
    private readonly StackPanel names;
    private readonly Button page = new() { Name = "ShareTokenPage", Content = Words.Get("Share.TokenPage"), HorizontalAlignment = Avalonia.Layout.HorizontalAlignment.Left };
    private readonly Button forget = new() { Name = "ShareForget", Content = Words.Get("Share.Forget") };
    private Uri? tokenPage;

    /// <param name="paths">The names of the properties of the data context for address, who, name and secret.</param>
    /// <param name="canPick">Whether a folder can be the common place.</param>
    /// <param name="hint">What explains the address.</param>
    /// <param name="submit">What Enter does.</param>
    /// <param name="drop">Forgets the secret that is kept.</param>
    public ShareFields((string Address, string Who, string Name, string Secret) paths, bool canPick, string hint, Action submit, Action drop)
    {
        Spacing = 12;
        var address = Box("ShareAddress", "Share.Address", paths.Address);
        address.PlaceholderText = "https://github.com/…";
        var line = new DockPanel { HorizontalSpacing = 8 };
        if (canPick)
        {
            var pick = new Button { Name = "SharePick" };
            pick.Content = new Icon { Kind = "Folder", Size = 14 };
            ToolTip.SetTip(pick, Words.Get("Share.PickFolder"));
            AutomationProperties.SetName(pick, Words.Get("Share.PickFolder"));
            pick.Click += async (_, _) =>
            {
                if (TopLevel.GetTopLevel(this) is { } window)
                {
                    using var chosen = await FolderPicker.AskAsync(window, "Share.PickFolder");
                    if (chosen?.Path is { IsAbsoluteUri: true, IsFile: true } path)
                    {
                        address.Text = path.LocalPath;
                    }
                }
            };
            DockPanel.SetDock(pick, Dock.Right);
            line.Children.Add(pick);
        }
        line.Children.Add(address);
        secret.Bind(TextBox.TextProperty, new Binding(paths.Secret) { Mode = BindingMode.TwoWay });
        AutomationProperties.SetName(secret, Words.Get("Share.Secret"));
        AutomationProperties.SetHelpText(secret, Words.Get("Share.SecretHint"));
        page.Click += async (_, _) =>
        {
            try
            {
                if (tokenPage is { } there && TopLevel.GetTopLevel(this) is { } window)
                {
                    await window.Launcher.LaunchUriAsync(there);
                }
            }
            catch (Exception error) when (error is not OutOfMemoryException)
            {
                // Every system fails in its own way when it has no browser.
                Core.Services.Activity.Note(error);
            }
        };
        var who = Box("ShareWho", "Share.Who", paths.Who);
        var name = Box("ShareName", "Share.Name", paths.Name);
        secrets = Field("Share.Secret", secret, Hint("Share.SecretHint"), new WrapPanel { ItemSpacing = 8, LineSpacing = 8, Children = { page, forget } });
        forget.Click += (_, _) => drop();
        names = Field("Share.Name", name);
        Children.AddRange([
            Field("Share.Address", line, Hint(hint)),
            Field("Share.Who", who, Hint("Share.WhoHint")),
            names,
            secrets,
        ]);
        foreach (var box in new[] { address, who, name, secret })
        {
            box.KeyDown += (_, what) =>
            {
                if (what.Key == Key.Enter)
                {
                    what.Handled = true;
                    submit();
                }
            };
        }
    }

    /// <summary>What the address asks for.</summary>
    public void Show(bool needsSecret, bool needsName, bool hasSecret, Uri? page)
    {
        (secrets.IsVisible, names.IsVisible, this.page.IsVisible, tokenPage) = (needsSecret, needsName, page is not null, page);
        forget.IsVisible = hasSecret;
        secret.PlaceholderText = hasSecret ? Words.Get("Share.SecretKept") : "";
    }

    /// <summary>A label, what belongs to it, and what explains it.</summary>
    internal static StackPanel Field(string label, params Control[] parts)
    {
        var all = new StackPanel { Spacing = 4, Children = { new TextBlock { Text = Words.Get(label), Classes = { "second" } } } };
        all.Children.AddRange(parts);
        return all;
    }

    internal static TextBlock Hint(string key) => new() { Text = Words.Get(key), Classes = { "quiet" }, TextWrapping = Avalonia.Media.TextWrapping.Wrap };

    private static TextBox Box(string name, string label, string path)
    {
        var box = new TextBox { Name = name, MaxLength = 1000 };
        box.Bind(TextBox.TextProperty, new Binding(path) { Mode = BindingMode.TwoWay });
        AutomationProperties.SetName(box, Words.Get(label));
        return box;
    }
}
