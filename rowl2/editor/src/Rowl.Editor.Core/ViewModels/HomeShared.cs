// SPDX-License-Identifier: FSL-1.1-MIT
using System.Text.Json.Nodes;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rowl.Bridge;
using Rowl.Editor.Core.Services;
using Rowl.Editor.Core.Sharing;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A project that others share is brought here.</summary>
public sealed partial class HomeViewModel
{
    private static readonly TimeSpan Often = TimeSpan.FromMilliseconds(120);

    /// <summary>Whether somebody fills in where the shared project is.</summary>
    [ObservableProperty]
    public partial bool IsJoining { get; private set; }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShareHost), nameof(NeedsSecret), nameof(NeedsShareName), nameof(TokenPage), nameof(HasSecret))]
    [NotifyCanExecuteChangedFor(nameof(JoinCommand))]
    public partial string ShareAddressText { get; set; } = "";

    /// <summary>What the others see.</summary>
    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(JoinCommand))]
    public partial string ShareWho { get; set; } = "";

    /// <summary>The name at a server that the editor does not know.</summary>
    [ObservableProperty]
    public partial string ShareName { get; set; } = "";

    /// <summary>An access token; empty takes the one that is kept for that server.</summary>
    [ObservableProperty]
    public partial string ShareSecret { get; set; } = "";

    /// <summary>What is done while the project is on its way; null while it is not.</summary>
    [ObservableProperty]
    public partial string? JoinStep { get; private set; }

    /// <summary>Somebody wants it to end, and a network may take a while to let go.</summary>
    [ObservableProperty]
    public partial bool IsStopping { get; private set; }

    /// <summary>From 0 to 1; null while nobody can tell.</summary>
    [ObservableProperty]
    public partial double? JoinProgress { get; private set; }

    public string? ShareHost => ShareAddress.HostOf(ShareAddressText);

    public bool NeedsSecret => ShareHost is not null;

    public bool NeedsShareName => ShareHost is not null && ShareAddress.TokenPage(ShareHost) is null;

    public Uri? TokenPage => ShareAddress.TokenPage(ShareHost);

    public bool HasSecret => Keys.For(ShareAddressText) is { Secret.Length: > 0 };

    private ShareKeys Keys => new(ShareKeys.Beside(shell.Places.Key));

    partial void OnShareAddressTextChanged(string oldValue, string newValue)
    {
        // What was typed for one server is not for another one.
        if (ShareAddress.HostOf(oldValue) is { } before && before != ShareAddress.HostOf(newValue))
        {
            (ShareName, ShareSecret) = ("", "");
        }
        if (ShareAddress.HostOf(oldValue) != ShareAddress.HostOf(newValue) && Keys.For(newValue) is { } key)
        {
            ShareName = key.Name;
        }
    }

    /// <summary>The token of that server is not kept any more.</summary>
    public void ForgetSecret()
    {
        Keys.Forget(ShareAddressText);
        OnPropertyChanged(nameof(HasSecret));
    }

    [RelayCommand(CanExecute = nameof(IsFree))]
    private void OpenShared()
    {
        Tell(null);
        Make(null, null);
        ShareWho = ShareWho.Length > 0 ? ShareWho : Keys.Who is { Length: > 0 } who ? who : ShareKeys.Here;
        IsJoining = true;
    }

    [RelayCommand(CanExecute = nameof(IsFree))]
    private void CloseShared() => (IsJoining, ShareSecret) = (false, "");

    private bool CanJoin => !IsBusy && !string.IsNullOrWhiteSpace(ShareAddressText) && !string.IsNullOrWhiteSpace(ShareWho);

    [RelayCommand(CanExecute = nameof(CanJoin))]
    private Task JoinAsync() => WorkAsync(async () =>
    {
        var (address, who, into) = (ShareAddressText.Trim(), ShareWho.Trim(), Into);
        var (name, secret) = NeedsSecret ? (NeedsShareName ? ShareName.Trim() : "", ShareSecret.Trim()) : ("", "");
        var keys = Keys;
        var kept = keys.For(address);
        var called = ShareAddress.FolderNameOf(address) is { Length: > 0 } last ? last : Words.Get("Home.NewName");
        var folder = await Task.Run(() => ProjectShelf.Free(Path.GetFullPath(into), called));
        try
        {
            JoinStep = Words.Get("Share.Step.look");
            var state = await GetAsync(new JsonObject
            {
                ["get"] = "start",
                ["address"] = address,
                ["folder"] = folder,
                ["who"] = who,
                ["name"] = name.Length > 0 ? name : kept?.Name ?? "",
                ["secret"] = secret.Length > 0 ? secret : kept?.Secret ?? "",
            });
            if (IsStopping)
            {
                // It was stopped before it began.
                state = await GetAsync(new JsonObject { ["get"] = "stop" });
            }
            while ((bool?)state?["running"] == true)
            {
                var (step, done, all) = ((string?)state["step"] ?? "look", (long?)state["done"] ?? 0, (long?)state["all"] ?? 0);
                if (!IsStopping)
                {
                    (JoinStep, JoinProgress) = (Words.Get($"Share.Step.{step}"), all > 0 ? (double)done / all : null);
                }
                await Task.Delay(Often);
                state = await GetAsync(new JsonObject { ["get"] = "now" });
            }
            if (state?["error"] is { } error)
            {
                Tell(ShareRoom.InWords(error));
                return;
            }
            if ((string?)state?["folder"] is null)
            {
                Tell(Words.Get("Share.Error.broken"));
                return;
            }
        }
        finally
        {
            (JoinStep, JoinProgress, IsStopping) = (null, null, false);
        }
        keys.Keep(who, address, name, secret);
        (IsJoining, ShareSecret, ShareAddressText) = (false, "", "");
        // Somebody may have opened something else meanwhile.
        if (shell.Panels is null)
        {
            await Open(folder);
        }
    });

    /// <summary>The author does not want to wait any more.</summary>
    public async Task StopJoiningAsync()
    {
        if (JoinStep is null || IsStopping)
        {
            return;
        }
        (IsStopping, JoinStep, JoinProgress) = (true, Words.Get("Share.Stopping"), null);
        try
        {
            await GetAsync(new JsonObject { ["get"] = "stop" });
        }
        catch (BridgeException error)
        {
            Tell(Mistakes.InWords(error));
        }
    }

    private static Task<JsonNode?> GetAsync(JsonObject order)
    {
        var json = order.ToJsonString();
        return Task.Run(() => JsonNode.Parse(EngineProject.Get(json)));
    }
}
