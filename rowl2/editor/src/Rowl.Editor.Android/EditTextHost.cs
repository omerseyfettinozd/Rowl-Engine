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
using Avalonia.Controls.Documents;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using Avalonia.Platform;
using Avalonia.Threading;
using Rowl.Editor.Core.Script;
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

    public Control CreateCode(CodeText code) => new ScrollViewer { Content = new LongTextView(code), Padding = new Thickness(12, 4) };
}

/// <summary>Shows a text; a touch makes it a box to write in, until the author goes somewhere else.</summary>
internal sealed class LongTextView : Border
{
    private readonly ILongText field;
    private readonly TextBlock shown;

    public LongTextView(ILongText field)
    {
        this.field = field;
        shown = new TextBlock { Text = field.Text, TextWrapping = TextWrapping.Wrap, MinHeight = 32, FontSize = 16 };
        if (field is CodeText)
        {
            (shown.FontFamily, shown.FontSize) = (CodeLook.Font, 14);
            ActualThemeVariantChanged += (_, _) => ShowText();
        }
        // Without one only the letters could be touched.
        Background = Brushes.Transparent;
        Child = shown;
        Tapped += (_, _) => Write();
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        ShowText();
        field.PropertyChanged += OnFieldChanged;
        if (field is CodeText code)
        {
            code.Went += OnWent;
            code.Inserted += OnInserted;
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        field.PropertyChanged -= OnFieldChanged;
        if (field is CodeText code)
        {
            code.Went -= OnWent;
            code.Inserted -= OnInserted;
        }
        base.OnDetachedFromVisualTree(e);
    }

    private void OnFieldChanged(object? sender, PropertyChangedEventArgs what)
    {
        if (what.PropertyName is nameof(field.Text) or nameof(CodeText.Mistakes))
        {
            ShowText();
        }
    }

    /// <summary>A script has colors, and its lines with mistakes stand out.</summary>
    private void ShowText()
    {
        if (field is not CodeText code)
        {
            shown.Text = field.Text;
            return;
        }
        var (text, at) = (code.Text, 0);
        var wrong = code.Mistakes.Select(one => (From: CodeLook.StartOf(text, one.Line), To: CodeLook.StartOf(text, one.Line + 1))).ToList();
        shown.Inlines ??= [];
        shown.Inlines.Clear();
        void Add(int to, string color)
        {
            while (at < to)
            {
                // A piece ends where a line with a mistake begins or ends.
                var end = wrong.SelectMany(one => new[] { one.From, one.To }).Where(edge => edge > at && edge < to).DefaultIfEmpty(to).Min();
                var run = new Run(text[at..end]) { Foreground = CodeLook.BrushOf(this, color) };
                if (wrong.Any(one => one.From <= at && at < one.To))
                {
                    run.Background = CodeLook.BrushOf(this, "Rowl.WarningSoft");
                }
                shown.Inlines.Add(run);
                at = end;
            }
        }
        foreach (var piece in LuauText.Read(text))
        {
            Add(piece.At, "Rowl.Text");
            Add(piece.End, CodeLook.ColorOf(piece.Part));
        }
        Add(text.Length, "Rowl.Text");
    }

    private void OnWent(int line, bool write)
    {
        if (write)
        {
            Write();
            (Child as EditTextControl)?.Go(line);
        }
    }

    private void OnInserted(string text)
    {
        Write();
        (Child as EditTextControl)?.Insert(text);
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
internal sealed class EditTextControl(ILongText field) : NativeControlHost
{
    private const double Lowest = 48;
    private const double Highest = 320;
    private EditText? box;
    private ViewGroup? around;
    private TopLevel? window;
    private bool over;
    private double room;
    private Action<EditText>? wanted;

    /// <summary>Avalonia may throw the box away before it says so.</summary>
    private EditText? Box => box is { Handle: not 0 } ? box : null;

    /// <summary>The author has gone somewhere else, and nothing is being touched any more.</summary>
    public event Action? Left;

    /// <summary>Goes to a line, counted from one, as soon as there is a box.</summary>
    public void Go(int line) => Later(box => box.SetSelection(CodeLook.StartOf(box.Text ?? "", line)));

    /// <summary>Writes something where the caret is.</summary>
    public void Insert(string text) => Later(box =>
    {
        var (from, to) = (Math.Min(box.SelectionStart, box.SelectionEnd), Math.Max(box.SelectionStart, box.SelectionEnd));
        box.EditableText?.Replace(Math.Max(from, 0), Math.Max(to, 0), text);
    });

    private void Later(Action<EditText> run)
    {
        if (Box is { IsAttachedToWindow: true } there)
        {
            run(there);
            ShowCaret();
        }
        else
        {
            wanted += run;
        }
    }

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
        if (field is CodeText)
        {
            // Nobody corrects the words of a script.
            made.InputType = InputTypes.ClassText | InputTypes.TextFlagMultiLine | InputTypes.TextFlagNoSuggestions;
            made.Typeface = global::Android.Graphics.Typeface.Monospace;
        }
        made.SetBackgroundColor(global::Android.Graphics.Color.Transparent);
        made.SetTextSize(global::Android.Util.ComplexUnitType.Dip, field is CodeText ? 14 : 16);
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
        if (Box is { } there)
        {
            wanted?.Invoke(there);
            wanted = null;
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
            Height = Math.Clamp(lines.Height / top.RenderScaling, Lowest, field is CodeText ? double.MaxValue : Highest);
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
