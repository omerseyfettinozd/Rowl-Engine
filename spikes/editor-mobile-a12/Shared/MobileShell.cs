using Avalonia;
using Avalonia.Controls;

namespace EditorMobile;

/// <summary>
/// Width switch between Draft A and Draft B: below 600dp the phone shell is
/// shown, at 600dp and above the tablet shell. Width is the shell's bounds
/// width (dp), so a desktop resize crosses the breakpoint the same way.
/// </summary>
public sealed class MobileShell : Grid
{
    private readonly PhoneShell _phone;
    private readonly TabletShell _tablet;

    public MobileShell(EditorState state)
    {
        _phone = new PhoneShell(state);
        _tablet = new TabletShell(state);
        Children.Add(_phone.Root);
        Children.Add(_tablet.Root);
        _tablet.Root.IsVisible = false;
        SizeChanged += (_, e) => ApplySize(e.NewSize);
    }

    /// <summary>
    /// Keeps the shell out from under the status and navigation bars. Android
    /// 15+ (API 35) draws apps edge to edge, and on the emulator (API 36) the
    /// top bar sat under the status bar and the bottom tabs under the gesture
    /// bar. The safe area is applied as the shell's margin and follows
    /// rotation and bar changes. Desktop has no insets manager.
    /// </summary>
    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        var insets = TopLevel.GetTopLevel(this)?.InsetsManager;
        if (insets is null) return;
        Margin = insets.SafeAreaPadding;
        insets.SafeAreaChanged += (_, args) => Margin = args.SafeAreaPadding;
    }

    /// <summary>Applies the phone/tablet switch for a width. Called on resize
    /// and synchronously by screenshot mode before it arranges the shell.</summary>
    public void ApplySize(Size size)
    {
        if (size.Width <= 0) return;
        var phone = size.Width < 600;
        _phone.Root.IsVisible = phone;
        _tablet.Root.IsVisible = !phone;
        if (!phone) _tablet.ArrangeFor(portrait: size.Height > size.Width);
    }
}
