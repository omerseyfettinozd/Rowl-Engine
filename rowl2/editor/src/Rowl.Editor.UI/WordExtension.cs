// SPDX-License-Identifier: FSL-1.1-MIT
using Avalonia.Markup.Xaml;
using Rowl.Editor.Core;

namespace Rowl.Editor.UI;

/// <summary><c>{ui:Word App.Open}</c>: a word in the language of the author.</summary>
public sealed class WordExtension(string key) : MarkupExtension
{
    public override object ProvideValue(IServiceProvider serviceProvider) => Words.Get(key);
}
