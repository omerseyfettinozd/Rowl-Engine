using System;
using System.Runtime.InteropServices;

namespace RowlEngine.Editor.Native
{
    /// <summary>
    /// Karakter ifade animasyonu — native C API'nin ince managed sarmalayicisi
    /// (ROWL_ENGINE_CAPABILITY_CHARACTER_ANIMATION). Veri modeli sahne JSON'undaki
    /// character bileseninin <c>data.animation</c> objesidir (docs/CHARACTER_ANIMATION_CONTRACT.md).
    /// Handle gerektiren cagrilar motor thread'inde yapilmalidir.
    /// </summary>
    internal static class CharacterAnimationBridge
    {
        /// <summary>Mirrors ROWL_ENGINE_CAPABILITY_CHARACTER_ANIMATION.</summary>
        internal const ulong CapabilityCharacterAnimation = 67108864UL;

        internal static bool IsSupported()
        {
            try
            {
                return NativeBridge.RowlEngine_GetCapabilities(out ulong caps) == NativeBridge.ResultCode.Ok
                    && (caps & CapabilityCharacterAnimation) != 0;
            }
            catch (DllNotFoundException) { return false; }
            catch (EntryPointNotFoundException) { return false; }
        }

        /// <summary>Handle-free: {"ok","error","normalized","assets"} raporu (null = cagri reddedildi).</summary>
        internal static string? Validate(string animationJson) =>
            ReadUtf8((IntPtr b, uint s, out uint r) =>
                NativeBridge.RowlEngine_ValidateCharacterAnimationJson(animationJson, b, s, out r));

        /// <summary>Handle-free: [{"x","y","w","h"}] (null = gecersiz izgara/boyut).</summary>
        internal static string? SliceSpriteSheet(int textureWidth, int textureHeight, int cols, int rows, int count) =>
            ReadUtf8((IntPtr b, uint s, out uint r) =>
                NativeBridge.RowlEngine_SliceSpriteSheetJson(textureWidth, textureHeight, cols, rows, count, b, s, out r));

        internal static string? GetState(IntPtr handle) =>
            ReadUtf8((IntPtr b, uint s, out uint r) =>
                NativeBridge.RowlEngine_GetCharacterAnimationStateJson(handle, b, s, out r));

        internal static NativeBridge.ResultCode SetExpression(IntPtr handle, string characterId, string expression,
            float transitionSeconds = -1f) =>
            NativeBridge.RowlEngine_SetCharacterAnimationExpression(handle, characterId, expression, transitionSeconds);

        internal static NativeBridge.ResultCode SetTalking(IntPtr handle, string characterId, int mode) =>
            NativeBridge.RowlEngine_SetCharacterAnimationTalking(handle, characterId, mode);

        internal static NativeBridge.ResultCode SetSeed(IntPtr handle, string characterId, ulong seed) =>
            NativeBridge.RowlEngine_SetCharacterAnimationSeed(handle, characterId, seed);

        internal static NativeBridge.ResultCode SetLayerVisible(IntPtr handle, string characterId, string layer,
            bool visible) =>
            NativeBridge.RowlEngine_SetCharacterAnimationLayerVisible(handle, characterId, layer, visible ? 1 : 0);

        private delegate NativeBridge.ResultCode Getter(IntPtr buffer, uint size, out uint required);

        private static string? ReadUtf8(Getter getter)
        {
            if (getter(IntPtr.Zero, 0, out uint required) != NativeBridge.ResultCode.Ok || required == 0)
                return null;
            IntPtr buffer = Marshal.AllocHGlobal((int)required);
            try
            {
                if (getter(buffer, required, out _) != NativeBridge.ResultCode.Ok)
                    return null;
                return Marshal.PtrToStringUTF8(buffer) ?? string.Empty;
            }
            finally
            {
                Marshal.FreeHGlobal(buffer);
            }
        }
    }
}
