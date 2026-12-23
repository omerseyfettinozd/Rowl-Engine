// SPDX-License-Identifier: FSL-1.1-MIT
namespace Rowl.Bridge;

/// <summary>Why the engine did not do something; the same numbers as <c>RowlStatus</c>.</summary>
public enum BridgeError
{
    NotFound = 1,
    InvalidJson = 2,
    InvalidHandle = 3,
    InvalidUtf8 = 4,
    BufferTooSmall = 5,

    /// <summary>The engine broke down. Every call answers this until <see cref="Engine.Shutdown"/>.</summary>
    Panic = 6,
    InvalidArgument = 7,
    Refused = 8,
    Changed = 9,
    Nothing = 10,
    File = 11,
    Project = 12,
    Picture = 13,
}

/// <summary>The engine did not do what it was asked. The message is for logs, not for authors.</summary>
public sealed class BridgeException(BridgeError code, string message) : Exception(message)
{
    public BridgeError Code { get; } = code;
}
