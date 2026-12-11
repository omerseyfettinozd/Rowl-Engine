// Aday (c): uniffi-bindgen-cs'nin ürettiği Uniffi/rowl_bridge_uniffi.cs üstüne ortak arayüz.
// Üretilen kod nesne + istisna + geri çağırma arayüzü verir; sarmalayıcıda unsafe yok.
using uniffi.rowl_bridge_uniffi;
using UniffiError = uniffi.rowl_bridge_uniffi.BridgeException;

namespace BridgeBench;

public sealed class UniffiScene : IBridgeScene
{
    private readonly Scene _s;
    public string Name => "c-uniffi";

    private UniffiScene(Scene s) => _s = s;

    public static UniffiScene Open(string path)
    {
        try { return new UniffiScene(Scene.Open(path)); }
        catch (UniffiError.Failed e) { throw new BridgeBench.BridgeException(e.code, e.message); }
    }

    public ulong Noop(ulong x) => RowlBridgeUniffiMethods.Noop(x);

    public void SetField(ulong objectId, string component, string field, string json)
    {
        try { _s.SetField(objectId, component, field, json); }
        catch (UniffiError.Failed e) { throw new BridgeBench.BridgeException(e.code, e.message); }
    }

    public string GetField(ulong objectId, string component, string field)
    {
        try { return _s.GetField(objectId, component, field); }
        catch (UniffiError.Failed e) { throw new BridgeBench.BridgeException(e.code, e.message); }
    }

    public IDisposable Subscribe(Action<FieldChange> handler)
    {
        var id = _s.Subscribe(new Listener(handler));
        return new Sub(_s, id);
    }

    private sealed class Listener(Action<FieldChange> h) : FieldListener
    {
        public void OnFieldChanged(ulong objectId, string component, string field, string json) =>
            h(new FieldChange(objectId, component, field, json));
    }

    private sealed class Sub(Scene s, ulong id) : IDisposable
    {
        public void Dispose() => s.Unsubscribe(id);
    }

    public void Dispose() => _s.Dispose();
}
