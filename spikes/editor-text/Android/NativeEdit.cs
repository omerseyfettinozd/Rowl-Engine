using System.Diagnostics;
using Android.Content;
using Android.Text;
using Android.Views;
using Android.Views.InputMethods;
using Android.Widget;
using Avalonia;
using Avalonia.Android;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Platform;
using Avalonia.VisualTree;

namespace K41;

/// Android EditText denetimini Avalonia NativeControlHost içinde barındırır.
/// AvaloniaView.DispatchTouchEvent, dokunuşu çocuklara ilettikten sonra RequestFocus() ile
/// odağı geri alır; bu sınıf AvaloniaView'ın DescendantFocusability değerini dokunuştan önce
/// (tünel PointerPressed) ayarlayarak odağın EditText'te kalmasını sağlar.
public sealed class NativeEditHost(Func<Context, EditText> factory) : NativeControlHost
{
    private const double RecentTouchMs = 300;

    private EditText? _editText;
    private ViewGroup? _avaloniaView;
    private TopLevel? _topLevel;
    private long _lastNativePressTs;

    protected override IPlatformHandle CreateNativeControlCore(IPlatformHandle parent)
    {
        var context = (parent as AndroidViewControlHandle)?.View.Context ?? Android.App.Application.Context;
        var editText = factory(context);
        AttachEdit(editText);
        return new AndroidViewControlHandle(editText);
    }

    protected override void DestroyNativeControlCore(IPlatformHandle control)
    {
        DetachEdit();
        base.DestroyNativeControlCore(control);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        UnhookTopLevel();
        _topLevel = TopLevel.GetTopLevel(this);
        _topLevel?.AddHandler(
            InputElement.PointerPressedEvent,
            OnTopLevelPointerPressed,
            RoutingStrategies.Tunnel,
            handledEventsToo: true);
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        UnhookTopLevel();
        base.OnDetachedFromVisualTree(e);
    }

    private void UnhookTopLevel()
    {
        _topLevel?.RemoveHandler(InputElement.PointerPressedEvent, OnTopLevelPointerPressed);
        _topLevel = null;
    }

    private void AttachEdit(EditText editText)
    {
        DetachEdit();
        _editText = editText;
        editText.ViewAttachedToWindow += OnEditAttachedToWindow;
        editText.ViewDetachedFromWindow += OnEditDetachedFromWindow;
        editText.FocusChange += OnEditFocusChange;
        if (editText.IsAttachedToWindow)
            _avaloniaView = editText.Parent as ViewGroup;
    }

    private void DetachEdit()
    {
        if (_editText is { } old)
        {
            old.ViewAttachedToWindow -= OnEditAttachedToWindow;
            old.ViewDetachedFromWindow -= OnEditDetachedFromWindow;
            old.FocusChange -= OnEditFocusChange;
        }
        RestoreFocusability();
        _editText = null;
        _avaloniaView = null;
        _lastNativePressTs = 0;
    }

    private void OnEditAttachedToWindow(object? sender, Android.Views.View.ViewAttachedToWindowEventArgs e)
    {
        if (_editText is { } edit)
            _avaloniaView = edit.Parent as ViewGroup;
    }

    private void OnEditDetachedFromWindow(object? sender, Android.Views.View.ViewDetachedFromWindowEventArgs e)
    {
        RestoreFocusability();
        _avaloniaView = null;
        _lastNativePressTs = 0;
    }

    private void RestoreFocusability()
    {
        if (_avaloniaView is { } host)
            host.DescendantFocusability = DescendantFocusability.BeforeDescendants;
    }

    /// Tünel yönlü; PointerHelper.DispatchMotionEvent içinde, AvaloniaView.RequestFocus()'tan
    /// ÖNCE eşzamanlı çalışır. Avalonia ve Android UI iş parçacığı aynıdır.
    private void OnTopLevelPointerPressed(object? sender, PointerPressedEventArgs e)
    {
        var edit = _editText;
        var host = _avaloniaView;
        if (edit is null || host is null)
            return;

        if (IsNativePress(e))
        {
            _lastNativePressTs = Stopwatch.GetTimestamp();
            host.DescendantFocusability = DescendantFocusability.AfterDescendants;
        }
        else
        {
            _lastNativePressTs = 0;
            host.DescendantFocusability = DescendantFocusability.BeforeDescendants;
            if (edit.IsFocused)
            {
                edit.ClearFocus();
                GetImm(edit)?.HideSoftInputFromWindow(edit.WindowToken, HideSoftInputFlags.None);
            }
        }
    }

    private bool IsNativePress(PointerPressedEventArgs e)
    {
        if (e.Source is Visual v && (ReferenceEquals(v, this) || this.IsVisualAncestorOf(v)))
            return true;

        // Ek güvence: host isabet testine girmese bile (arka planı yok) dokunuş noktası
        // host sınırları içindeyse Android dokunuşu zaten EditText'e iletmiştir.
        if (!IsEffectivelyVisible)
            return false;
        var p = e.GetPosition(this);
        return new Rect(Bounds.Size).Contains(p);
    }

    private void OnEditFocusChange(object? sender, Android.Views.View.FocusChangeEventArgs e)
    {
        if (e.HasFocus)
            return;
        var edit = _editText;
        if (edit is null || !TouchedRecently())
            return;

        // Tek seferlik yeniden deneme; döngüyü engelle.
        _lastNativePressTs = 0;
        edit.Post(() =>
        {
            if (!edit.IsAttachedToWindow)
                return;
            edit.RequestFocus();
            GetImm(edit)?.ShowSoftInput(edit, ShowFlags.Implicit);
        });
    }

    private bool TouchedRecently()
    {
        var ts = _lastNativePressTs;
        return ts != 0 && Stopwatch.GetElapsedTime(ts).TotalMilliseconds <= RecentTouchMs;
    }

    private static InputMethodManager? GetImm(EditText edit) =>
        edit.Context?.GetSystemService(Context.InputMethodService) as InputMethodManager;
}

/// Android'in kendi EditText'i üzerinden INativeText uygulaması.
public sealed class NativeEditText : INativeText
{
    private readonly NativeEditHost _host;
    private readonly TaskCompletionSource<EditText> _ready = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private readonly FrameCallback _frameCallback;
    private readonly DrawListener _drawListener;
    private readonly List<Action<long>> _frameWaiters = new();
    private Action<long>? _onDraw;
    private long _lastFrameTs;
    private volatile string _model;

    public NativeEditText(string text)
    {
        _model = text;
        _frameCallback = new FrameCallback(OnChoreographerFrame);
        _drawListener = new DrawListener(OnEditDraw);
        _host = new NativeEditHost(CreateEditText);
    }

    public Control Root => _host;
    public string Text => _model;

    private EditText CreateEditText(Context context)
    {
        var editText = new EditText(context)
        {
            InputType = InputTypes.ClassText | InputTypes.TextFlagMultiLine,
            Gravity = GravityFlags.Top | GravityFlags.Start,
            Hint = "Diyalog metni",
            Text = _model,
        };
        editText.SetTextColor(Android.Graphics.Color.White);
        editText.SetBackgroundColor(Android.Graphics.Color.Black);
        editText.SetTextSize(Android.Util.ComplexUnitType.Sp, 14f);

        var density = context.Resources?.DisplayMetrics?.Density ?? 1f;
        var pxH = (int)Math.Round(8 * density);
        var pxV = (int)Math.Round(4 * density);
        editText.SetPadding(pxH, pxV, pxH, pxV);

        editText.TextChanged += (_, _) => _model = editText.Text ?? "";
        editText.ViewTreeObserver!.AddOnDrawListener(_drawListener);
        _ready.TrySetResult(editText);
        return editText;
    }

    public Task NextFrame() => RunOnUiAsync<bool>((_, tcs) =>
        PostFrame(_ => tcs.TrySetResult(true)));

    public Task Place(int offset) => RunOnUiAsync<bool>((edit, tcs) =>
    {
        edit.RequestFocus();
        var clamped = Math.Clamp(offset, 0, edit.Text?.Length ?? 0);
        edit.SetSelection(clamped);
        if (edit.Layout is { } layout)
        {
            var line = layout.GetLineForOffset(clamped);
            var maxY = Math.Max(0, layout.Height - edit.Height);
            edit.ScrollTo(0, Math.Clamp(layout.GetLineTop(line), 0, maxY));
        }
        else
        {
            edit.BringPointIntoView(clamped);
        }
        tcs.TrySetResult(true);
    });

    public Task<(double total, double draw)> Type(string s) => RunOnUiAsync<(double total, double draw)>((edit, tcs) =>
        PostFrame(_ =>
        {
            var t0 = Stopwatch.GetTimestamp();
            if (edit.EditableText is { } editable)
            {
                var pos = edit.SelectionEnd;
                if (pos < 0 || pos > editable.Length()) pos = editable.Length();
                editable.Insert(pos, s);
            }
            else
            {
                edit.Append(s);
            }
            edit.Invalidate();

            // Çizim tamamlandıktan sonraki ilk Choreographer karesini yakala.
            _onDraw = tDraw => PostFrame(_ =>
            {
                var tTotal = Stopwatch.GetTimestamp();
                tcs.TrySetResult((
                    Stopwatch.GetElapsedTime(t0, tTotal).TotalMilliseconds,
                    Stopwatch.GetElapsedTime(t0, tDraw).TotalMilliseconds));
            });
        }));

    public Task<double> ScrollFrame(double fraction) => RunOnUiAsync<double>((edit, tcs) =>
    {
        if (edit.Layout is { } layout)
            edit.ScrollTo(0, (int)(fraction * Math.Max(0, layout.Height - edit.Height)));
        var prev = _lastFrameTs != 0 ? _lastFrameTs : Stopwatch.GetTimestamp();
        PostFrame(ts => tcs.TrySetResult(Stopwatch.GetElapsedTime(prev, ts).TotalMilliseconds));
    });

    private async Task<T> RunOnUiAsync<T>(Action<EditText, TaskCompletionSource<T>> action)
    {
        var edit = await _ready.Task.ConfigureAwait(false);
        var tcs = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        edit.Post(() =>
        {
            try { action(edit, tcs); }
            catch (Exception ex) { tcs.TrySetException(ex); }
        });
        return await tcs.Task.ConfigureAwait(false);
    }

    private void PostFrame(Action<long> onFrame)
    {
        _frameWaiters.Add(onFrame);
        if (_frameWaiters.Count == 1)
            Choreographer.Instance!.PostFrameCallback(_frameCallback);
    }

    private void OnChoreographerFrame(long frameTimeNanos)
    {
        var ts = Stopwatch.GetTimestamp();
        _lastFrameTs = ts;
        var batch = _frameWaiters.ToArray();
        _frameWaiters.Clear();
        foreach (var cb in batch) cb(ts);
    }

    private void OnEditDraw()
    {
        var cb = _onDraw;
        _onDraw = null;
        cb?.Invoke(Stopwatch.GetTimestamp());
    }

    private sealed class FrameCallback(Action<long> onFrame) : Java.Lang.Object, Choreographer.IFrameCallback
    {
        public void DoFrame(long frameTimeNanos) => onFrame(frameTimeNanos);
    }

    private sealed class DrawListener(Action onDraw) : Java.Lang.Object, ViewTreeObserver.IOnDrawListener
    {
        public void OnDraw() => onDraw();
    }
}
