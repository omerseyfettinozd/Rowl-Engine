using System.Buffers;
using System.Text;

namespace BridgeBench;

public readonly record struct FieldChange(ulong ObjectId, string Component, string Field, string Json);

/// Üç aday aynı arayüzün arkasında; ölçüm döngüsü bunu çağırır.
public interface IBridgeScene : IDisposable
{
    string Name { get; }
    ulong Noop(ulong x);
    void SetField(ulong objectId, string component, string field, string json);
    string GetField(ulong objectId, string component, string field);
    IDisposable Subscribe(Action<FieldChange> handler);
}

public sealed class BridgeException(int code, string message) : Exception(message)
{
    public int Code { get; } = code;
}

internal static class Utf8Arg
{
    /// Kısa dizgiyi yığındaki tampona, uzununu yığına (heap) kodlar.
    public static ReadOnlySpan<byte> Encode(string s, Span<byte> stack)
    {
        if (Encoding.UTF8.GetMaxByteCount(s.Length) <= stack.Length)
            return stack[..Encoding.UTF8.GetBytes(s, stack)];
        return Encoding.UTF8.GetBytes(s);
    }
}
