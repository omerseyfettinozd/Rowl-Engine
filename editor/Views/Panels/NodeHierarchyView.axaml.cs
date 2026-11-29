using Avalonia;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.VisualTree;
using RowlEngine.Editor.ViewModels;

namespace RowlEngine.Editor.Views.Panels
{
    public partial class NodeHierarchyView : UserControl
    {
        public NodeHierarchyView()
        {
            InitializeComponent();
        }

        private HierarchyViewModel? Hierarchy => (DataContext as MainWindowViewModel)?.HierarchyViewModel;

        // Satır içi yeniden adlandırma: kutu görününce odaklanıp metni seçer.
        private void OnRenameAttached(object? sender, VisualTreeAttachmentEventArgs e)
        {
            if (sender is not TextBox box) return;
            box.PropertyChanged += (_, args) =>
            {
                if (args.Property == IsVisibleProperty && box.IsVisible)
                {
                    box.Text = (box.DataContext as FrameObjectViewModel)?.Name ?? string.Empty;
                    box.Focus();
                    box.SelectAll();
                }
            };
        }

        private void OnRenameKeyDown(object? sender, KeyEventArgs e)
        {
            if (sender is not TextBox { DataContext: FrameObjectViewModel obj } box) return;
            if (e.Key == Key.Enter)
            {
                Hierarchy?.CommitRename(obj, box.Text);
                e.Handled = true;
            }
            else if (e.Key == Key.Escape)
            {
                obj.IsRenaming = false;
                e.Handled = true;
            }
        }

        private void OnRenameLostFocus(object? sender, RoutedEventArgs e)
        {
            if (sender is TextBox { DataContext: FrameObjectViewModel { IsRenaming: true } obj } box)
                Hierarchy?.CommitRename(obj, box.Text);
        }
    }
}
