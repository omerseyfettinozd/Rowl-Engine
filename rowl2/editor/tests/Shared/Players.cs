// SPDX-License-Identifier: FSL-1.1-MIT
using System.Buffers.Binary;

namespace Rowl.Tests;

/// <summary>Players that do nothing, but can be packed.</summary>
internal static class Players
{
    /// <summary>Puts one for Linux and one for Windows into the folder, and with it what installs a game.</summary>
    public static void Make(string folder, bool installs = false)
    {
        Write("linux-x86_64", "rowl-player", "linux"u8.ToArray());
        Write("windows-x86_64", "rowl-player.exe", Program());
        if (installs)
        {
            Write("windows-x86_64", "rowl-setup.exe", Program());
        }

        void Write(string system, string name, byte[] what) =>
            File.WriteAllBytes(Path.Combine(Directory.CreateDirectory(Path.Combine(folder, system)).FullName, name), what);
    }

    /// <summary>The least that Windows takes for a program. A game writes its name and its icon into it.</summary>
    private static byte[] Program()
    {
        var file = new byte[0x400];
        "MZ"u8.CopyTo(file);
        Put(0x3c, 0x80);
        "PE\0\0"u8.CopyTo(file.AsSpan(0x80));
        Put(0x84, 0x0001_8664);
        Put(0x94, 0x0022_00f0);
        Put(0x98, 0x20b);
        (int At, uint Number)[] head = [(0xa8, 0x1000), (0xb0, 0x40_0000), (0xb8, 0x1000), (0xbc, 0x200), (0xd0, 0x2000), (0xd4, 0x200), (0x104, 16)];
        foreach (var (at, number) in head)
        {
            Put(at, number);
        }
        ".text"u8.CopyTo(file.AsSpan(0x188));
        (int At, uint Number)[] section = [(0x190, 0x200), (0x194, 0x1000), (0x198, 0x200), (0x19c, 0x200)];
        foreach (var (at, number) in section)
        {
            Put(at, number);
        }
        return file;

        void Put(int at, uint number) => BinaryPrimitives.WriteUInt32LittleEndian(file.AsSpan(at), number);
    }
}
