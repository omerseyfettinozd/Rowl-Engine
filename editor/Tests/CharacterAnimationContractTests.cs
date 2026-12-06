using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.RegularExpressions;
using RowlEngine.Editor.Native;
using RowlEngine.Editor.Services;

namespace RowlEngine.Editor.Tests;

// Karakter ifade animasyonu: native/managed sozlesme uyumu.
//  1. c_api.h prototipleri <-> NativeBridge DllImport imzalari (tip, sira,
//     donus, Cdecl, UTF-8 marshal) birebir.
//  2. Gercek native kutuphaneye karsi canli cagrilar (yetenek biti,
//     handle-free yardimcilar, olu handle, canli motor uzerinde ifade/agiz).
// Canli host VIDEO lease'i surec-geneli oldugundan seri koleksiyonda kosar.
[Collection("StaticRootSequential")]
public sealed class CharacterAnimationContractTests
{
    private static readonly string[] Entries =
    {
        "RowlEngine_ValidateCharacterAnimationJson",
        "RowlEngine_SliceSpriteSheetJson",
        "RowlEngine_GetCharacterAnimationStateJson",
        "RowlEngine_SetCharacterAnimationExpression",
        "RowlEngine_SetCharacterAnimationTalking",
        "RowlEngine_SetCharacterAnimationSeed",
        "RowlEngine_SetCharacterAnimationLayerVisible",
    };

    private static string FindRepoRoot()
    {
        string? directory = AppContext.BaseDirectory;
        while (directory is not null)
        {
            if (File.Exists(Path.Combine(directory, "engine", "include", "rowl", "c_api.h")))
                return directory;
            directory = Directory.GetParent(directory)?.FullName;
        }
        throw new Exception("Repository root with engine/include/rowl/c_api.h could not be located.");
    }

    private static List<string> HeaderParams(string header, string name)
    {
        var match = Regex.Match(header,
            @"ROWL_API\s+RowlEngine_ResultCode\s+" + name + @"\s*\(([^;]*)\)\s*;");
        if (!match.Success)
            throw new Exception($"{name}: prototype with RowlEngine_ResultCode return not found in c_api.h");
        return match.Groups[1].Value
            .Split(',')
            .Select(p => Regex.Replace(p, @"\s+", " ").Trim())
            .Select(p => Regex.Replace(p, @"\s*\*\s*", "* "))
            .Select(p => p.Substring(0, p.LastIndexOf(' ')).Trim()) // ad at
            .ToList();
    }

    private static void AssertManagedMatches(string name, string cType, ParameterInfo p)
    {
        Type t = p.ParameterType;
        bool ok = cType switch
        {
            "RowlEngineHandle" => t == typeof(IntPtr),
            "const char*" => t == typeof(string) &&
                             p.GetCustomAttribute<MarshalAsAttribute>()?.Value == UnmanagedType.LPUTF8Str,
            "char*" => t == typeof(IntPtr),
            "uint32_t" => t == typeof(uint),
            "uint32_t*" => t.IsByRef && p.IsOut && t.GetElementType() == typeof(uint),
            "int" => t == typeof(int),
            "float" => t == typeof(float),
            "uint64_t" => t == typeof(ulong),
            _ => throw new Exception($"{name}: unmapped C type '{cType}'"),
        };
        if (!ok)
            throw new Exception($"{name}: parameter '{p.Name}' is {t} but c_api.h says '{cType}'");
    }

    [Fact]
    public void ManagedSignatures_MatchHeaderPrototypes()
    {
        string header = File.ReadAllText(Path.Combine(FindRepoRoot(), "engine", "include", "rowl", "c_api.h"));
        foreach (string name in Entries)
        {
            MethodInfo method = typeof(NativeBridge).GetMethod(name, BindingFlags.NonPublic | BindingFlags.Static)
                ?? throw new Exception($"{name}: missing from NativeBridge");
            var dll = method.GetCustomAttribute<DllImportAttribute>()
                ?? throw new Exception($"{name}: not a DllImport");
            Assert.Equal(CallingConvention.Cdecl, dll.CallingConvention);
            Assert.Equal(typeof(NativeBridge.ResultCode), method.ReturnType);

            List<string> cParams = HeaderParams(header, name);
            ParameterInfo[] managed = method.GetParameters();
            if (cParams.Count != managed.Length)
                throw new Exception($"{name}: c_api.h has {cParams.Count} params, managed has {managed.Length}");
            for (int i = 0; i < managed.Length; i++)
                AssertManagedMatches(name, cParams[i], managed[i]);
        }
        Assert.Contains("ROWL_ENGINE_CAPABILITY_CHARACTER_ANIMATION UINT64_C(" +
                        CharacterAnimationBridge.CapabilityCharacterAnimation + ")", header);
    }

    [Fact]
    public void HandleFreeHelpers_AgainstRealNativeLibrary()
    {
        Assert.True(CharacterAnimationBridge.IsSupported(), "capability bit must be advertised");

        string? report = CharacterAnimationBridge.Validate(
            "{\"expressions\":{\"idle\":{\"sheet\":\"s.png\",\"cols\":4,\"rows\":2,\"fps\":12}}}");
        Assert.NotNull(report);
        using (var doc = JsonDocument.Parse(report!))
        {
            Assert.True(doc.RootElement.GetProperty("ok").GetBoolean());
            Assert.Equal("idle", doc.RootElement.GetProperty("normalized").GetProperty("expression").GetString());
        }

        report = CharacterAnimationBridge.Validate("{\"expressions\":{\"x\":{\"frames\":[\"a\"],\"fps\":0}}}");
        using (var doc = JsonDocument.Parse(report!))
        {
            Assert.False(doc.RootElement.GetProperty("ok").GetBoolean());
            Assert.Contains("fps", doc.RootElement.GetProperty("error").GetString());
        }

        string? cells = CharacterAnimationBridge.SliceSpriteSheet(64, 32, 4, 2, 6);
        using (var doc = JsonDocument.Parse(cells!))
        {
            Assert.Equal(6, doc.RootElement.GetArrayLength());
            Assert.Equal(16.0, doc.RootElement[5].GetProperty("x").GetDouble());
            Assert.Equal(16.0, doc.RootElement[5].GetProperty("y").GetDouble());
        }
        Assert.Null(CharacterAnimationBridge.SliceSpriteSheet(65, 32, 4, 2, 0));

        Assert.Equal(NativeBridge.ResultCode.InvalidHandle,
            NativeBridge.RowlEngine_GetCharacterAnimationStateJson(IntPtr.Zero, IntPtr.Zero, 0, out _));
        Assert.Equal(NativeBridge.ResultCode.InvalidHandle,
            CharacterAnimationBridge.SetExpression(IntPtr.Zero, "a", "b", 0f));
        Assert.Equal(NativeBridge.ResultCode.InvalidHandle,
            CharacterAnimationBridge.SetTalking(IntPtr.Zero, "a", 1));
        Assert.Equal(NativeBridge.ResultCode.InvalidHandle,
            CharacterAnimationBridge.SetSeed(IntPtr.Zero, "a", 1));
        Assert.Equal(NativeBridge.ResultCode.InvalidHandle,
            CharacterAnimationBridge.SetLayerVisible(IntPtr.Zero, "a", "b", true));
    }

    [Fact]
    public void LiveEngine_ExpressionTalkingSeedAndLayers()
    {
        NativeEnvironment.EnsureDisplayFreeDrivers();
        IntPtr handle = NativeBridge.RowlEngine_Create();
        Assert.NotEqual(IntPtr.Zero, handle);
        try
        {
            Assert.Equal(1, NativeBridge.RowlEngine_Init(handle, 64, 64, 0));
            const string scene = """
                [{"type":"character","id":"hero","enabled":true,
                  "data":{"x":0,"y":0,"width":1920,"height":1080,
                    "animation":{"expression":"talk","seed":3,"expressions":{
                      "talk":{"layers":[
                        {"name":"pose","image":"pose.png"},
                        {"name":"mouth","role":"talk","frames":["m0.png","m1.png"],"fps":12,"idle":"mc.png"}]},
                      "calm":{"image":"calm.png"}}}}}]
                """;
            NativeBridge.RowlEngine_UpdateSceneFromJson(handle, scene);

            string? state = CharacterAnimationBridge.GetState(handle);
            Assert.NotNull(state);
            using (var doc = JsonDocument.Parse(state!))
            {
                var hero = doc.RootElement.GetProperty("characters")[0];
                Assert.Equal("hero", hero.GetProperty("id").GetString());
                Assert.Equal("layered", hero.GetProperty("kind").GetString());
            }

            Assert.Equal(NativeBridge.ResultCode.Ok, CharacterAnimationBridge.SetTalking(handle, "hero", 1));
            Assert.Equal(NativeBridge.ResultCode.InvalidArgument, CharacterAnimationBridge.SetTalking(handle, "hero", 5));
            Assert.Equal(NativeBridge.ResultCode.Ok, CharacterAnimationBridge.SetSeed(handle, "hero", 99UL));
            Assert.Equal(NativeBridge.ResultCode.Ok, CharacterAnimationBridge.SetLayerVisible(handle, "hero", "mouth", false));
            Assert.Equal(NativeBridge.ResultCode.Ok, CharacterAnimationBridge.SetExpression(handle, "hero", "calm", 0.5f));
            Assert.Equal(NativeBridge.ResultCode.InvalidArgument,
                CharacterAnimationBridge.SetExpression(handle, "hero", "nope"));
            NativeBridge.RowlEngine_Step(handle, 0.25f);

            using (var doc = JsonDocument.Parse(CharacterAnimationBridge.GetState(handle)!))
            {
                var hero = doc.RootElement.GetProperty("characters")[0];
                Assert.Equal("calm", hero.GetProperty("expression").GetString());
                Assert.Equal("talk", hero.GetProperty("previous").GetString());
                Assert.InRange(hero.GetProperty("transition_progress").GetDouble(), 0.49, 0.51);
                Assert.True(hero.GetProperty("talking").GetBoolean());
                Assert.Contains("nope", doc.RootElement.GetProperty("last_error").GetString());
            }
            Assert.Equal(NativeBridge.ResultCode.InvalidArgument,
                CharacterAnimationBridge.SetLayerVisible(handle, "hero", "mouth", true)); // calm: katmansiz
        }
        finally
        {
            NativeBridge.RowlEngine_Shutdown(handle);
            NativeBridge.RowlEngine_Destroy(handle);
        }
    }
}
