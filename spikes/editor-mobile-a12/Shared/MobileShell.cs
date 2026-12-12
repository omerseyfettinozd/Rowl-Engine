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
