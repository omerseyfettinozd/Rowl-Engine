// SPDX-License-Identifier: FSL-1.1-MIT
using System.Globalization;

namespace Rowl.Editor.Core.Theme;

/// <summary>A color and how solid it is, from 0 to 1.</summary>
public readonly record struct Rgba(byte Red, byte Green, byte Blue, double Solid = 1)
{
    /// <summary><c>#7AA7F7</c>, or <c>#7AA7F724</c> if it is not solid.</summary>
    public override string ToString() =>
        Solid >= 1 ? Hex : $"{Hex}{(byte)Math.Round(Solid * 255):X2}";

    /// <summary>Without how solid it is.</summary>
    public string Hex => $"#{Red:X2}{Green:X2}{Blue:X2}";

    /// <summary>Reads what <see cref="ToString"/> writes, also short like <c>7af</c>.</summary>
    public static Rgba? Parse(string? text)
    {
        var digits = (text ?? "").Trim().TrimStart('#');
        if (digits.Length is 3 or 4)
        {
            digits = string.Concat(digits.Select(digit => new string(digit, 2)));
        }
        if (digits.Length is not (6 or 8)
            || !uint.TryParse(digits.PadRight(8, 'F'), NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture, out var all))
        {
            return null;
        }
        return new((byte)(all >> 24), (byte)(all >> 16), (byte)(all >> 8), (all & 0xFF) / 255.0);
    }

    public Rgba With(double solid) => this with { Solid = Math.Clamp(solid, 0, 1) };

    /// <summary>On the way to another color: 0 is this one, 1 is the other.</summary>
    public Rgba Toward(Rgba other, double way)
    {
        byte One(byte from, byte to) => (byte)Math.Round(from + ((to - from) * way));
        return new(One(Red, other.Red), One(Green, other.Green), One(Blue, other.Blue));
    }

    /// <summary>What is seen when this lies on something solid.</summary>
    public Rgba On(Rgba ground) => ground.Toward(this, Solid);

    /// <summary>How well one can be read on the other, from 1 to 21 (WCAG 2.2).</summary>
    public static double Contrast(Rgba one, Rgba other)
    {
        var (a, b) = (one.Light, other.Light);
        return (Math.Max(a, b) + 0.05) / (Math.Min(a, b) + 0.05);
    }

    /// <summary>How light it looks to people, from 0 to 1.</summary>
    public double Light
    {
        get
        {
            static double One(byte part)
            {
                var share = part / 255.0;
                return share <= 0.04045 ? share / 12.92 : Math.Pow((share + 0.055) / 1.055, 2.4);
            }
            return (0.2126 * One(Red)) + (0.7152 * One(Green)) + (0.0722 * One(Blue));
        }
    }

    /// <summary>From 0 to 360, 0 to 1 and 0 to 1.</summary>
    public (double Hue, double Strength, double Value) Hsv
    {
        get
        {
            var (red, green, blue) = (Red / 255.0, Green / 255.0, Blue / 255.0);
            var most = Math.Max(red, Math.Max(green, blue));
            var span = most - Math.Min(red, Math.Min(green, blue));
            var hue = span == 0 ? 0
                : most == red ? ((green - blue) / span) + 6
                : most == green ? ((blue - red) / span) + 2
                : ((red - green) / span) + 4;
            return (hue * 60 % 360, most == 0 ? 0 : span / most, most);
        }
    }

    public static Rgba FromHsv(double hue, double strength, double value, double solid = 1)
    {
        byte One(int shift)
        {
            var at = (shift + (hue / 60)) % 6;
            return (byte)Math.Round(255 * (value - (value * strength * Math.Clamp(Math.Min(at, 4 - at), 0, 1))));
        }
        return new(One(5), One(3), One(1), solid);
    }
}
