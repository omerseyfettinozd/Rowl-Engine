// SPDX-License-Identifier: FSL-1.1-MIT
using CommunityToolkit.Mvvm.ComponentModel;
using Rowl.Bridge;
using Rowl.Editor.Core.Blocks;
using Rowl.Editor.Core.Models;
using Rowl.Editor.Core.Panels;

namespace Rowl.Editor.Core.ViewModels;

/// <summary>A condition as blocks. Its text is the only thing that is kept.</summary>
/// <param name="write">Gets the text that was made.</param>
/// <param name="leave">Told that what comes next is a step of its own.</param>
/// <param name="isOnScreen">Screens have other names for variables, as they know much more than the story.</param>
public sealed partial class ConditionViewModel(IEditorServices services, Action<string> write, Action leave, bool isOnScreen = false) : PhraseHost(services)
{
    /// <summary>What a screen calls a variable begins with this.</summary>
    private const string InScreens = "var_";

    private string? known;
    private string text = "";
    private int turn;
    private bool waits;
    private bool sending;

    /// <summary>The condition in words; null as long as nobody knows it, or if it cannot be read.</summary>
    [ObservableProperty]
    public partial IReadOnlyList<BlockPart>? Parts { get; private set; }

    /// <summary>What is wrong with the text.</summary>
    [ObservableProperty]
    public partial BlockMistake? Broken { get; private set; }

    /// <summary>Only the script engine understands it.</summary>
    [ObservableProperty]
    public partial bool IsScript { get; private set; }

    /// <summary>Everything is read and written.</summary>
    [ObservableProperty]
    public partial bool IsSettled { get; private set; }

    public bool WritesCode => Services.Settings?.Now.WritesCode == true;

    public void PreferCode(bool code) => Services.Settings?.Change(now => now with { WritesCode = code });

    /// <summary>Takes the text that the project has, or that somebody wrote.</summary>
    public async void Read(string now)
    {
        if (now == text && (known is not null || !IsSettled) && turn > 0)
        {
            return;
        }
        text = now;
        if (sending)
        {
            return;
        }
        var own = ++turn;
        IsSettled = false;
        try
        {
            var answer = await Services.Project.BlocksAsync(now, isCondition: true);
            if (own != turn)
            {
                return;
            }
            (Broken, IsScript, Notice) = (answer.Mistake, !answer.IsData && answer.Mistake is null, null);
            (Sheet, known) = answer.Mistake is null ? (BlockSheet.OfCondition(answer.Value), now) : (null, null);
            Parts = Sheet?.Condition();
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            if (own != turn)
            {
                return;
            }
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
        IsSettled = true;
    }

    public override void Leave() => leave();

    protected override BlockVariable Called(BlockVariable variable) => isOnScreen ? variable with { Name = $"{InScreens}{variable.Name}" } : variable;

    protected override async void Changed(bool isWriting)
    {
        Parts = Sheet?.Condition();
        if (!isWriting)
        {
            Leave();
        }
        waits = true;
        turn++;
        if (sending)
        {
            return;
        }
        (sending, IsSettled) = (true, false);
        try
        {
            while (waits && Sheet is { } sheet)
            {
                waits = false;
                if (sheet.HasHoles)
                {
                    // Half a condition would be wrong in the game.
                    Notice = Words.Get("Block.Unfinished");
                    continue;
                }
                var before = text;
                var answer = await Services.Project.TextOfConditionAsync(sheet.Json);
                if (waits || text != before)
                {
                    continue;
                }
                if (answer.Mistake is { } mistake)
                {
                    Notice = Words.Get("Block.NotKept", mistake.InWords);
                    continue;
                }
                (known, text, Notice, IsScript) = (answer.Text, answer.Text, null, !answer.IsData);
                write(answer.Text);
            }
        }
        catch (Exception error) when (error is BridgeException or ObjectDisposedException)
        {
            Notice = error is BridgeException told ? Mistakes.InWords(told) : null;
        }
        sending = false;
        if (text != known)
        {
            // Somebody else changed it meanwhile, and that is what counts.
            var (now, _) = (text, turn = 0);
            Read(now);
            return;
        }
        IsSettled = true;
    }
}
