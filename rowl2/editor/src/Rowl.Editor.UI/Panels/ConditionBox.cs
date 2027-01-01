// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Threading;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>A condition: a sentence that is put together, or its text for those who would rather write it.</summary>
internal sealed class ConditionBox : UserControl
{
    private readonly ConditionViewModel model;
    private readonly TextBox text;
    private readonly PhraseView phrase;
    private readonly Button other;
    private readonly TextBlock notice = new() { TextWrapping = TextWrapping.Wrap };
    private bool isCode;
    private bool wantsFocus;

    /// <param name="name">What it is a condition of.</param>
    /// <param name="text">Where its text is written; it belongs to whoever made it.</param>
    public ConditionBox(ConditionViewModel model, string name, TextBox text)
    {
        (this.model, this.text, isCode) = (model, text, model.WritesCode);
        phrase = new PhraseView(model);
        text.FontFamily = FontFamily.Parse("monospace");
        AutomationProperties.SetName(this, name);
        AutomationProperties.SetName(text, name);
        AutomationProperties.SetLiveSetting(notice, AutomationLiveSetting.Polite);
        other = Rows.Small("Terminal", Words.Get("Block.ShowCode"), Turn);
        other.VerticalAlignment = VerticalAlignment.Top;
        DockPanel.SetDock(other, Dock.Right);
        Content = new StackPanel
        {
            Spacing = 2,
            Children = { new DockPanel { HorizontalSpacing = 4, Children = { other, new Panel { Children = { phrase, text } } } }, notice },
        };
        text.GotFocus += (_, _) => Show();
        text.LostFocus += (_, _) => Show();
        phrase.AddHandler(KeyDownEvent, OnKey, RoutingStrategies.Tunnel);
    }

    /// <summary>Somebody wants to go on in it, as soon as it can be seen.</summary>
    public void Enter()
    {
        wantsFocus = true;
        Show();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void Turn()
    {
        isCode = !isCode;
        model.PreferCode(isCode);
        text.IsVisible = isCode;
        Show();
        _ = isCode ? text.Focus() : phrase.Enter();
    }

    /// <summary>The keys go from part to part; whatever is around has its own use for them.</summary>
    private void OnKey(object? sender, KeyEventArgs e)
    {
        var by = e.KeyModifiers != KeyModifiers.None || e.Source is TextBox ? 0 : e.Key switch { Key.Right => 1, Key.Left => -1, _ => 0 };
        e.Handled = by != 0 && phrase.Step(by);
    }

    private void Show()
    {
        if (model.Parts is { } parts)
        {
            phrase.Take(parts);
        }
        // What cannot be read can only be set right as a text.
        // It stays while somebody is in it, whether it is right by now or not.
        var isText = isCode || model.Broken is not null || (text.IsVisible && text.IsKeyboardFocusWithin) || (model.Parts is null && model.IsSettled);
        (text.IsVisible, phrase.IsVisible) = (isText, !isText && model.Parts is not null);
        var name = Words.Get(isText ? "Block.Show" : "Block.ShowCode");
        ((Theme.Icon)other.Content!).Kind = isText ? "Puzzle" : "Terminal";
        ToolTip.SetTip(other, name);
        AutomationProperties.SetName(other, name);
        other.IsVisible = model.Broken is null && (isCode || !isText);
        // Nobody wants to hear about a mistake in what they have not finished yet.
        var words = model.Broken is { } wrong && !text.IsKeyboardFocusWithin ? wrong.InWords : isText ? null : model.Notice;
        (notice.Text, notice.IsVisible) = (words, words is not null);
        notice.Classes.Set("mistake", model.Broken is not null);
        notice.Classes.Set("warning", model.Broken is null);
        if (wantsFocus && (isText || phrase.IsVisible))
        {
            wantsFocus = false;
            // It is drawn first.
            Dispatcher.UIThread.Post(() => _ = isText ? text.Focus() : phrase.Enter(), DispatcherPriority.Input);
        }
    }
}
