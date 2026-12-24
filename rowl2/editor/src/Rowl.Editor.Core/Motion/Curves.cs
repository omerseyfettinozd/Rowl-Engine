// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;

namespace Rowl.Editor.Core.Motion;

/// <summary>How something gets from one value to the next, drawn as the engine moves it.</summary>
public static class Curves
{
    /// <summary>Those that have a name.</summary>
    public static IReadOnlyList<string> Named { get; } =
        ["linear", "ease_in", "ease_out", "ease_in_out", "smooth_step", "hold", "back", "elastic", "bounce"];

    /// <summary>The two points of <c>bezier(x1, y1, x2, y2)</c>; null if it is something else.</summary>
    public static (double X1, double Y1, double X2, double Y2)? Bezier(string curve)
    {
        var text = curve.Trim();
        if (!text.StartsWith("bezier(", StringComparison.Ordinal) || !text.EndsWith(')'))
        {
            return null;
        }
        var numbers = text[7..^1].Split(',').Select(one =>
            double.TryParse(one, NumberStyles.Float, CultureInfo.InvariantCulture, out var number) && double.IsFinite(number) ? number : double.NaN).ToList();
        return numbers is [>= 0 and <= 1, var y1, >= 0 and <= 1, var y2] && !double.IsNaN(y1) && !double.IsNaN(y2)
            ? (numbers[0], y1, numbers[2], y2) : null;
    }

    public static string Bezier(double x1, double y1, double x2, double y2)
    {
        static string Short(double number) => Math.Round(number, 3).ToString(CultureInfo.InvariantCulture);
        return $"bezier({Short(Math.Clamp(x1, 0, 1))}, {Short(y1)}, {Short(Math.Clamp(x2, 0, 1))}, {Short(y2)})";
    }

    /// <summary>Where it is after a part of the time: from 0 to 1, and beyond in between.</summary>
    public static double At(string curve, double t)
    {
        if (!(t > 0))
        {
            return 0;
        }
        if (t >= 1)
        {
            return 1;
        }
        switch (curve.Trim())
        {
            case "ease_in":
                return t * t;
            case "ease_out":
                return t * (2 - t);
            case "ease_in_out":
                return t < 0.5 ? 4 * t * t * t : 1 - (Math.Pow(2 - (2 * t), 3) / 2);
            case "smooth_step":
                return t * t * (3 - (2 * t));
            case "hold":
                return 0;
            case "back":
                var left = t - 1;
                return 1 + (2.70158 * left * left * left) + (1.70158 * left * left);
            case "elastic":
                return (Math.Pow(2, -10 * t) * Math.Sin(((t * 10) - 0.75) * Math.Tau / 3)) + 1;
            case "bounce":
                var (middle, high) = (t * 2.75) switch { < 1 => (0, 0), < 2 => (1.5, 0.75), < 2.5 => (2.25, 0.9375), _ => (2.625, 0.984375) };
                var away = t - (middle / 2.75);
                return (7.5625 * away * away) + high;
        }
        if (Bezier(curve) is not var (x1, y1, x2, y2))
        {
            return t;
        }
        static double Along(double one, double other, double t) => (3 * (1 - t) * (1 - t) * t * one) + (3 * (1 - t) * t * t * other) + (t * t * t);
        // It only ever goes to the right, so halving finds the place.
        var (low, top) = (0.0, 1.0);
        for (var step = 0; step < 24; step++)
        {
            var half = (low + top) / 2;
            (low, top) = Along(x1, x2, half) < t ? (half, top) : (low, half);
        }
        return Along(y1, y2, (low + top) / 2);
    }
}
