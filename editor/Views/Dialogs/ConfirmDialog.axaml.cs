using Avalonia.Controls;
using Avalonia.Media;
using RowlEngine.Editor.Services;

namespace RowlEngine.Editor.Views.Dialogs
{
    public partial class ConfirmDialog : Window
    {
        public ConfirmDialog() : this(RowlEngine.Editor.Services.Strings.EditorStrings.T("Confirm.Title"), RowlEngine.Editor.Services.Strings.EditorStrings.T("Confirm.Message")) { }

        public ConfirmDialog(string title, string message, string confirmText = "Evet", bool isDestructive = false)
        {
            InitializeComponent();

            var titleBlock = this.FindControl<TextBlock>("TitleText");
            if (titleBlock != null) titleBlock.Text = title;

            var msgBlock = this.FindControl<TextBlock>("MessageText");
            if (msgBlock != null) msgBlock.Text = message;

            var noBtn = this.FindControl<Button>("NoButton");
            if (noBtn != null) noBtn.Click += (_, _) => Close(false);

            var yesBtn = this.FindControl<Button>("YesButton");
            if (yesBtn != null)
            {
                yesBtn.Content = confirmText;
                if (isDestructive)
                {
                    yesBtn.Background = this.FindResource("DangerButtonBg") as IBrush ?? ThemeFallbackColors.SurfaceBrush;
                }
                yesBtn.Click += (_, _) => Close(true);
            }
        }
    }
}
