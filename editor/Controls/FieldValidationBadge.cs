using System;
using Avalonia;
using Avalonia.Controls;
using RowlEngine.Editor.Services.Inspector;
using RowlEngine.Editor.Services;

namespace RowlEngine.Editor.Controls
{
    /// <summary>
    /// Faz 4 Dilim 4 — inline field validation badge. Binds to the shared
    /// <see cref="InspectorValidationService"/> and shows the first matching
    /// issue for one (node, field) pair: red for errors, amber for
    /// warnings (full message in the tooltip). Collapsed when the field is
    /// clean. Refresh is event-driven (<c>InspectorValidationService.Changed</c>),
    /// so typing in the Inspector updates badges without polling.
    /// </summary>
    public class FieldValidationBadge : Border
    {
        public static readonly StyledProperty<InspectorValidationService?> ValidationProperty =
            AvaloniaProperty.Register<FieldValidationBadge, InspectorValidationService?>(nameof(Validation));

        public static readonly StyledProperty<ulong> NodeIdProperty =
            AvaloniaProperty.Register<FieldValidationBadge, ulong>(nameof(NodeId));

        public static readonly StyledProperty<string?> FieldKeyProperty =
            AvaloniaProperty.Register<FieldValidationBadge, string?>(nameof(FieldKey));

        public InspectorValidationService? Validation
        {
            get => GetValue(ValidationProperty);
            set => SetValue(ValidationProperty, value);
        }

        public ulong NodeId
        {
            get => GetValue(NodeIdProperty);
            set => SetValue(NodeIdProperty, value);
        }

        public string? FieldKey
        {
            get => GetValue(FieldKeyProperty);
            set => SetValue(FieldKeyProperty, value);
        }

        private readonly TextBlock _label;

        public FieldValidationBadge()
        {
            CornerRadius = new CornerRadius(4);
            Padding = new Thickness(6, 2);
            Margin = new Thickness(0, 2, 0, 0);
            _label = new TextBlock
            {
                FontSize = 10,
                FontWeight = Avalonia.Media.FontWeight.SemiBold,
                TextWrapping = Avalonia.Media.TextWrapping.Wrap,
            };
            Child = _label;
            IsVisible = false;
        }

        static FieldValidationBadge()
        {
            ValidationProperty.Changed.AddClassHandler<FieldValidationBadge>((b, _) => b.Rehook());
            NodeIdProperty.Changed.AddClassHandler<FieldValidationBadge>((b, _) => b.Refresh());
            FieldKeyProperty.Changed.AddClassHandler<FieldValidationBadge>((b, _) => b.Refresh());
        }

        private InspectorValidationService? _hooked;

        private void Rehook()
        {
            if (!ReferenceEquals(_hooked, Validation))
            {
                if (_hooked is not null)
                    _hooked.Changed -= OnValidationChanged;
                _hooked = Validation;
                if (_hooked is not null)
                    _hooked.Changed += OnValidationChanged;
            }
            Refresh();
        }

        private void OnValidationChanged(object? sender, EventArgs e) => Refresh();

        /// <summary>Re-evaluates the badge (tests + property changes).</summary>
        public void Refresh()
        {
            if (Validation is null || string.IsNullOrEmpty(FieldKey) || NodeId == 0)
            {
                IsVisible = false;
                return;
            }
            var hits = Validation.IssuesFor(NodeId, FieldKey);
            if (hits.Count == 0)
            {
                IsVisible = false;
                return;
            }
            var first = hits[0];
            foreach (var hit in hits)
            {
                if (hit.IsError)
                {
                    first = hit;
                    break;
                }
            }
            _label.Text = first.IsError ? string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Validation.Badge.Error"), first.Message) : string.Format(RowlEngine.Editor.Services.Strings.EditorStrings.T("Validation.Badge.Warning"), first.Message);
            bool isError = first.IsError;
            // Zemin ile metin aynı renkti → mesaj okunmuyordu. Soluk durum zemini
            // + aynı aileden açık metin (Faz 1 / K3).
            Background = this.FindResource(isError ? "ErrorSurface" : "WarningSurface") as Avalonia.Media.IBrush
                ?? ThemeFallbackColors.SurfaceBrush;
            BorderBrush = this.FindResource(isError ? "ErrorBrush" : "WarningBrush") as Avalonia.Media.IBrush
                ?? ThemeFallbackColors.BorderBrush;
            BorderThickness = new Thickness(1);
            _label.Foreground = this.FindResource(isError ? "ErrorBrush" : "WarningBrush") as Avalonia.Media.IBrush
                ?? ThemeFallbackColors.TextBrush;
            ToolTip.SetTip(this, first.Message);
            IsVisible = true;
        }
    }
}
