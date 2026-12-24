// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Editor.Core.Models;

/// <summary>A text that was found, and where: <see cref="About"/> and <see cref="At"/> as in an <see cref="Issue"/>.</summary>
/// <param name="Line">Only in scripts.</param>
public sealed record Place(string File, string About, string At, string? Scene, int? Line, string Text = "");

/// <summary>How often something was found, and the first of these places.</summary>
public sealed record SearchAnswer(int Total, IReadOnlyList<Place> Found);
