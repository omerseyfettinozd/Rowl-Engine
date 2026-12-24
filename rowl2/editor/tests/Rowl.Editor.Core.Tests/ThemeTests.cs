// SPDX-License-Identifier: FSL-1.1-MIT
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Theme;
using Rowl.Editor.Core.ViewModels;

namespace Rowl.Editor.Core.Tests;

public sealed class ThemeTests
{
    private sealed class Store(string? text = null) : ITextStore
    {
        public string? Text { get; private set; } = text;

        public string? Read() => Text;

        public void Write(string layout) => Text = layout;
    }

    [Theory]
    [InlineData("#7AA7F7", "#7AA7F7")]
    [InlineData("7aa7f724", "#7AA7F724")]
    [InlineData(" #fa0 ", "#FFAA00")]
    [InlineData("#fa08", "#FFAA0088")]
    [InlineData("#7AA7F", null)]
    [InlineData("#GGGGGG", null)]
    [InlineData("-12345", null)]
    [InlineData("", null)]
    [InlineData(null, null)]
    public void Colors_are_read_and_written(string? text, string? expected) => Assert.Equal(expected, Rgba.Parse(text)?.ToString());

    [Fact]
    public void Hues_lead_back_to_the_same_color()
    {
        var random = new Random(3);
        for (var turn = 0; turn < 20_000; turn++)
        {
            var color = new Rgba((byte)random.Next(256), (byte)random.Next(256), (byte)random.Next(256));
            var (hue, strength, value) = color.Hsv;
            Assert.InRange(hue, 0, 360);
            Assert.Equal(color, Rgba.FromHsv(hue, strength, value));
        }
        Assert.Equal((0, 0, 1), new Rgba(255, 255, 255).Hsv);
        Assert.Equal((120, 1, 1), new Rgba(0, 255, 0).Hsv);
        Assert.Equal(new Rgba(255, 0, 0), Rgba.FromHsv(360, 1, 1));
        Assert.Equal(21, Rgba.Contrast(new(0, 0, 0), new(255, 255, 255)), 3);
    }

    [Theory]
    [InlineData(false, false)]
    [InlineData(false, true)]
    [InlineData(true, false)]
    [InlineData(true, true)]
    public void Everything_can_be_read(bool light, bool strong)
    {
        var colors = Palette.Make(light, null, strong);
        Assert.Equal(Palette.Names.Order(), colors.Keys.Order());
        Assert.All(Palette.Names, name => Assert.Null(Palette.Unreadable(name, colors)));
    }

    [Fact]
    public void What_belongs_to_a_color_follows_it()
    {
        var normal = Palette.Make(false);
        var colors = Palette.Make(false, new Dictionary<string, string> { ["Accent"] = "#204080", ["Window"] = "nonsense", ["Old"] = "#000000" });
        Assert.Equal("#204080", colors["Accent"].ToString());
        Assert.Equal("#FFFFFF", colors["AccentInk"].ToString());
        Assert.Equal((0x20, normal["AccentSoft"].Solid), (colors["AccentSoft"].Red, colors["AccentSoft"].Solid));
        Assert.Equal(normal["Window"], colors["Window"]);
        Assert.Equal(normal.Count, colors.Count);
        var own = Palette.Make(false, new Dictionary<string, string> { ["Accent"] = "#204080", ["AccentInk"] = "#FFFF00" });
        Assert.Equal("#FFFF00", own["AccentInk"].ToString());
        Assert.Equal(("Panel", true), Palette.Unreadable("Text", Palette.Make(true, new Dictionary<string, string> { ["Text"] = "#DDDDDD" })) is var (other, ink, _) ? (other, ink) : default);
    }

    [Fact]
    public void Settings_are_saved_and_found_again()
    {
        var store = new Store("""{"theme":"Light","scale":99,"later":{"a":1}}""");
        var service = new SettingsService(store);
        Assert.Equal((ThemeChoice.Light, EditorSettings.LargestScale, null), (service.Now.Theme, service.Now.Scale, service.Now.HighContrast));
        service.Change(now => now.WithColor(true, "Panel", new Rgba(1, 2, 3)));
        Assert.DoesNotContain("010203", store.Text!, StringComparison.Ordinal);
        service.Save();
        var again = new SettingsService(store).Now;
        Assert.Equal("#010203", again.LightColors["Panel"]);
        Assert.Empty(again.DarkColors);
        Assert.Contains("later", store.Text!, StringComparison.Ordinal);
        foreach (var bad in new[] { null, "", "{", "[]", "null", "{\"theme\":\"Pink\"}", "{\"darkColors\":null}", "{\"darkColors\":{\"Text\":null}}" })
        {
            Assert.Equal((ThemeChoice.Dark, 1), (EditorSettings.Load(bad).Theme, EditorSettings.Load(bad).Scale));
            _ = Palette.Make(false, EditorSettings.Load(bad).DarkColors);
        }
    }

    [Fact]
    public void Colors_are_chosen_and_taken_back()
    {
        var store = new Store();
        var service = new SettingsService(store);
        var light = false;
        using var settings = new SettingsViewModel(service, () => (light, false), new ActionRegistry(), new LanguageFolder("none"));
        var page = settings.Pages.OfType<ColorsPage>().Single();
        ColorViewModel Color(string name) => page.Groups.SelectMany(group => group.Colors).Single(color => color.Key == name);
        var text = Color("Text");
        var before = text.Color;
        Assert.False(text.ResetCommand.CanExecute(null) || page.ResetCommand.CanExecute(null));
        text.Color = new Rgba(0x22, 0x22, 0x22);
        Color("Accent").Color = new Rgba(0x20, 0x40, 0x80);
        Assert.NotNull(text.Warning);
        Assert.True(text.IsChosen);
        Assert.False(Color("AccentInk").IsChosen);
        Assert.Equal("#FFFFFF", Color("AccentInk").Color.ToString());
        // The light theme has its own.
        service.Change(now => now with { Theme = ThemeChoice.Light });
        Assert.False(text.IsChosen);
        service.Change(now => now with { Theme = ThemeChoice.System });
        Assert.True(text.IsChosen);
        light = true;
        settings.Refresh();
        Assert.False(text.IsChosen);
        light = false;
        settings.Refresh();
        page.ResetCommand.Execute(null);
        Assert.Equal((before, false, null), (text.Color, text.IsChosen, text.Warning));
        page.RestoreCommand.Execute(null);
        Assert.Equal("#222222", text.Color.ToString());
        text.ResetCommand.Execute(null);
        Assert.Equal(before, text.Color);
        Assert.False(page.CanRestore);
    }

    [Fact]
    public void Appearance_is_chosen()
    {
        var store = new Store();
        var service = new SettingsService(store);
        var changes = 0;
        service.Changed += () => changes++;
        using (var settings = new SettingsViewModel(service, () => (false, true), new ActionRegistry(), new LanguageFolder("none")))
        {
            var page = settings.Pages.OfType<AppearancePage>().Single();
            Assert.True(page.HighContrast);
            page.HighContrast = true;
            (page.Theme, page.Scale) = (null, null);
            Assert.Equal((0, null), (changes, service.Now.HighContrast));
            page.HighContrast = false;
            page.Scale = page.Scales[^1];
            page.LessMotion = true;
            page.Theme = page.Themes.Single(one => one.Value == ThemeChoice.Light);
            Assert.Equal((4, false, 1.5, true), (changes, service.Now.HighContrast, service.Now.Scale, service.Now.LessMotion));
        }
        Assert.Equal(ThemeChoice.Light, EditorSettings.Load(store.Text).Theme);
    }
}
