// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Media;
using Avalonia.Platform.Storage;
using Rowl.Editor.Core;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.UI.Panels;

/// <summary>How a style looks with a line and options, and the list of all styles. The values are in the inspector.</summary>
public sealed class StylesView : UserControl
{
    /// <summary>From here on the list stands beside the picture.</summary>
    private const double Wide = 620;

    private static readonly FilePickerFileType Fonts = new("TTF, OTF, TTC")
    {
        Patterns = ["*.ttf", "*.otf", "*.ttc"],
        MimeTypes = ["font/ttf", "font/otf", "font/collection"],
        AppleUniformTypeIdentifiers = ["public.font"],
    };

    private readonly StylesViewModel model;
    private readonly CopySceneView picture;
    private readonly TreePanel tree;
    private readonly Grid body;
    private readonly Button font = new() { Name = "GameFont", Classes = { "tab" }, MaxWidth = 260 };
    private readonly TextBlock fontText = new() { TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly ToggleButton touches = new() { Classes = { "tab" } };
    private readonly TextBlock told = new() { Classes = { "mistake" }, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(12, 4) };
    private bool? isWide;

    public StylesView(StylesViewModel model)
    {
        (DataContext, this.model) = (model, model);
        AutomationProperties.SetLiveSetting(told, AutomationLiveSetting.Polite);
        font.Content = fontText;
        ToolTip.SetTip(font, Words.Get("Styles.FontHint"));
        font.Click += async (_, _) => OfferMenu.Show(font, await model.FontsAsync(), model.KeysOf);
        touches.Content = Words.Get("Screens.Touched");
        ToolTip.SetTip(touches, Words.Get("Styles.TouchedHint"));
        touches.IsCheckedChanged += (_, _) => model.Touches = touches.IsChecked == true;
        var bar = new WrapPanel { Margin = new Thickness(8, 6), ItemSpacing = 6, LineSpacing = 4, Children = { font, touches } };

        picture = new CopySceneView(model);
        AutomationProperties.SetName(picture, Words.Get("Styles.Picture"));
        tree = new TreePanel(model);
        body = new Grid { Children = { picture, tree } };
        DockPanel.SetDock(bar, Dock.Top);
        DockPanel.SetDock(told, Dock.Bottom);
        Content = new DockPanel { Children = { bar, told, body } };
        SizeChanged += (_, size) => Arrange(size.NewSize.Width >= Wide);
        Arrange(true);
    }

    private void Arrange(bool wide)
    {
        if (wide == isWide)
        {
            return;
        }
        isWide = wide;
        body.ColumnDefinitions = new ColumnDefinitions(wide ? "220,*" : "*");
        body.RowDefinitions = new RowDefinitions(wide ? "*" : "4*,3*");
        Grid.SetColumn(picture, wide ? 1 : 0);
        Grid.SetRow(tree, wide ? 0 : 1);
        picture.Margin = new Thickness(wide ? 20 : 8);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        model.PropertyChanged += OnChanged;
        model.Asked += OnAsked;
        Show();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        model.PropertyChanged -= OnChanged;
        model.Asked -= OnAsked;
        // Nobody sees it now.
        model.Resize(0, 0);
    }

    private void OnChanged(object? sender, PropertyChangedEventArgs what) => Show();

    private void Show()
    {
        fontText.Text = Words.Get("Styles.GameFont", model.GameFont ?? Words.Get("Styles.EngineFont"));
        (told.Text, told.IsVisible) = (model.Told, model.Told is not null);
        touches.IsChecked = model.Touches;
        picture.IsVisible = model.HasStyle;
    }

    private async void OnAsked(string what)
    {
        if (what != "import-font" || TopLevel.GetTopLevel(this)?.StorageProvider is not { CanOpen: true } storage)
        {
            return;
        }
        try
        {
            var files = await storage.OpenFilePickerAsync(new FilePickerOpenOptions { Title = Words.Get("Styles.AddFont"), AllowMultiple = true, FileTypeFilter = [Fonts] });
            await Carried.WithPathsAsync(files, model.ImportFontsAsync);
        }
        catch (Exception error)
        {
            model.Tell(error);
        }
    }
}
