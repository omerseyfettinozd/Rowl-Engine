// SPDX-License-Identifier: FSL-1.1-MIT
using System.ComponentModel;
using Android.Content;
using Android.Text;
using Android.Views;
using Android.Views.InputMethods;
using Android.Widget;
using Avalonia;
using Avalonia.Android;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Platform;
using Avalonia.Threading;
using Rowl.Editor.Core.ViewModels;
using Rowl.Editor.UI.Panels;

namespace Rowl.Editor.Android;

/// <summary>
/// Long texts on Android: the box of the system, with its keyboards and its way to select (ADR 0006).
/// Only the text that is being written is such a box, all others are shown by the editor.
/// </summary>
internal sealed class EditTextHost : ILongTextHost
{
    public Control Create(FieldViewModel field) => new LongTextView(field);
}

/// <summary>Shows a text; a touch makes it a box to write in, until the author goes somewhere else.</summary>
internal sealed class LongTextView : Border
{
    private readonly FieldViewModel field;
    private readonly TextBlock shown;

    public LongTextView(FieldViewModel field)
    {
        this.field = field;
        shown = new TextBlock { Text = field.Text, TextWrapping = TextWrapping.Wrap, MinHeight = 32, FontSize = 16 };
        Padding = new Thickness(8, 6);
        BorderThickness = new Thickness(1);
        BorderBrush = Brushes.Gray;
        CornerRadius = new CornerRadius(3);
        // Without one only the letters could be touched.
        Background = Brushes.Transparent;
        Child = shown;
        Tapped += (_, _) => Write();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        shown.Text = field.Text;
        field.PropertyChanged += OnFieldChanged;
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        field.PropertyChanged -= OnFieldChanged;
        base.OnDetachedFromVisualTree(e);
    }

    private void OnFieldChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName == nameof(field.Text))
        {
            shown.Text = field.Text;
        }
    }

    private void Write()
    {
        if (Child != shown)
        {
            return;
        }
        var box = new EditTextControl(field);
        AutomationProperties.SetName(box, field.Label);
        box.Left += () =>
        {
            if (Child == box)
            {
                Child = shown;
            }
        };
        Child = box;
    }
}

/// <summary>
/// A box of Android inside of the editor. The view around it takes the focus back after every touch;
/// it is told beforehand whether the touch is for this box.
/// </summary>
[System.Diagnostics.CodeAnalysis.SuppressMessage(
    "Design", "CA1001", Justification = "The box goes away with the control that shows it.")]
internal sealed class EditTextControl(FieldViewModel field) : NativeControlHost
{
    private const double Lowest = 48;
    private const double Highest = 320;
    private EditText? box;
    private ViewGroup? around;
    private TopLevel? window;
    private bool over;
    private double room;

    /// <summary>Avalonia may throw the box away before it says so.</summary>
    private EditText? Box => box is { Handle: not 0 } ? box : null;

    /// <summary>The author has gone somewhere else, and nothing is being touched any more.</summary>
    public event Action? Left;

    protected override IPlatformHandle CreateNativeControlCore(IPlatformHandle parent)
    {
        var context = (parent as AndroidViewControlHandle)?.View.Context
            ?? global::Android.App.Application.Context;
        var made = new EditText(context)
        {
            InputType = InputTypes.ClassText | InputTypes.TextFlagMultiLine | InputTypes.TextFlagCapSentences,
            Gravity = GravityFlags.Top | GravityFlags.Start,
            Text = field.Text,
            ContentDescription = field.Label,
            ImeOptions = ImeAction.None | (ImeAction)ImeFlags.NoExtractUi,
        };
        made.SetBackgroundColor(global::Android.Graphics.Color.Transparent);
        made.SetTextSize(global::Android.Util.ComplexUnitType.Dip, 16);
        made.SetPadding(0, 0, 0, 0);
        made.SetSelection(made.Text?.Length ?? 0);
        made.TextChanged += (_, _) => field.Text = made.Text ?? "";
        made.LayoutChange += (_, what) =>
        {
            Fit();
            if (what.Bottom - what.Top != what.OldBottom - what.OldTop)
            {
                ShowCaret();
            }
        };
        made.ViewAttachedToWindow += (_, _) =>
        {
            around = made.Parent as ViewGroup;
            made.Post(Begin);
        };
        made.FocusChange += (_, what) =>
        {
            if (!what.HasFocus)
            {
                made.Post(() =>
                {
                    // The window may only have been left for a moment, and the focus comes back then.
                    if (Box is { IsFocused: false, HasWindowFocus: true })
                    {
                        End();
                        Left?.Invoke();
                    }
                });
            }
        };
        box = made;
        field.PropertyChanged += OnFieldChanged;
        return new AndroidViewControlHandle(made);
    }

    protected override void DestroyNativeControlCore(IPlatformHandle control)
    {
        field.PropertyChanged -= OnFieldChanged;
        box = null;
        around = null;
        base.DestroyNativeControlCore(control);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        if (double.IsNaN(Height))
        {
            Height = Lowest;
        }
        window = TopLevel.GetTopLevel(this);
        window?.AddHandler(PointerPressedEvent, OnPressed, RoutingStrategies.Tunnel, handledEventsToo: true);
        window?.AddHandler(PointerReleasedEvent, OnReleased, RoutingStrategies.Tunnel, handledEventsToo: true);
        EffectiveViewportChanged += OnViewport;
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        EffectiveViewportChanged -= OnViewport;
        window?.RemoveHandler(PointerPressedEvent, OnPressed);
        window?.RemoveHandler(PointerReleasedEvent, OnReleased);
        End();
        // The tree cannot be changed while it is taken apart.
        Dispatcher.UIThread.Post(() => Left?.Invoke());
        window = null;
        base.OnDetachedFromVisualTree(e);
    }

    private InputMethodManager? Keyboard =>
        Box?.Context?.GetSystemService(Context.InputMethodService) as InputMethodManager;

    private void Around(DescendantFocusability who)
    {
        if (around is { Handle: not 0 })
        {
            around.DescendantFocusability = who;
        }
    }

    private void Begin()
    {
        Around(DescendantFocusability.AfterDescendants);
        if (Box?.RequestFocus() == true)
        {
            Keyboard?.ShowSoftInput(Box, ShowFlags.Implicit);
        }
        ShowCaret();
    }

    private void End()
    {
        if (over)
        {
            return;
        }
        over = true;
        Keyboard?.HideSoftInputFromWindow(Box?.WindowToken, HideSoftInputFlags.None);
        Around(DescendantFocusability.BeforeDescendants);
        field.Leave();
    }

    /// <summary>This runs before the view around takes the focus.</summary>
    private void OnPressed(object? sender, PointerPressedEventArgs what)
    {
        if (new Rect(Bounds.Size).Contains(what.GetPosition(this)))
        {
            Around(DescendantFocusability.AfterDescendants);
        }
        else
        {
            End();
        }
    }

    /// <summary>Only now: the text may be higher than the box, and what was touched would move away.</summary>
    private void OnReleased(object? sender, PointerReleasedEventArgs what)
    {
        if (over)
        {
            Dispatcher.UIThread.Post(() => Left?.Invoke());
        }
    }

    private void OnFieldChanged(object? sender, PropertyChangedEventArgs what)
    {
        // Only what came from somewhere else: the keyboard may still be busy with the last word.
        if (what.PropertyName == nameof(field.Text) && Box is { } box && box.Text != field.Text)
        {
            var place = box.SelectionEnd;
            box.Text = field.Text;
            box.SetSelection(Math.Clamp(place, 0, box.Text?.Length ?? 0));
        }
    }

    /// <summary>As high as its lines, but never so high that nothing else is seen.</summary>
    private void Fit()
    {
        if (Box?.Layout is { } lines && window is { } top)
        {
            Height = Math.Clamp(lines.Height / top.RenderScaling, Lowest, Highest);
        }
    }

    /// <summary>Scrolls the panel to the line that is being written.</summary>
    private void ShowCaret() => Dispatcher.UIThread.Post(
        () =>
        {
            if (Box is { IsFocused: true, Layout: { } lines } box && window is { } top)
            {
                var line = lines.GetLineForOffset(Math.Max(box.SelectionEnd, 0));
                var from = (lines.GetLineTop(line) - box.ScrollY) / top.RenderScaling;
                var to = (lines.GetLineBottom(line) - box.ScrollY) / top.RenderScaling;
                this.BringIntoView(new Rect(0, from, Bounds.Width, to - from));
            }
        },
        DispatcherPriority.Background);

    /// <summary>The system knows nothing of panels that scroll, so it is told what of the box is seen.</summary>
    private void OnViewport(object? sender, EffectiveViewportChangedEventArgs what)
    {
        if (Box is not { } box || window is null)
        {
            return;
        }
        // The keyboard came: only then is there less room, scrolling leaves as much as before.
        if (what.EffectiveViewport.Height < room)
        {
            ShowCaret();
        }
        room = what.EffectiveViewport.Height;
        var seen = what.EffectiveViewport.Intersect(new Rect(Bounds.Size)) * window.RenderScaling;
        box.ClipBounds = new global::Android.Graphics.Rect(
            (int)seen.Left, (int)seen.Top, (int)seen.Right, (int)seen.Bottom);
    }
}
