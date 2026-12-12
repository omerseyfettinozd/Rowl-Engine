namespace EditorMobile;

/// <summary>
/// How a panel behaves on a phone (Draft A in
/// docs/design/k12-mobil-editor-arastirma.md). The shell never branches on
/// concrete panel classes; it consults this registry instead.
/// </summary>
public enum PhonePanelBehavior
{
    /// <summary>One of the phone bottom tabs; full width, single primary panel.</summary>
    PrimaryTab,

    /// <summary>Opens in the bottom sheet over the primary panel.</summary>
    BottomSheet,

    /// <summary>Visible only in its mode (Draft C: play controls in the test mode).</summary>
    ModeOnly,

    /// <summary>Hidden on phones; shown on tablet/desktop panes.</summary>
    DesktopTabletOnly,
}

/// <summary>
/// One panel registry entry. <see cref="PhoneTab"/> names the phone tab that
/// hosts or opens the panel; <see cref="TabletPane"/> names the Draft B pane
/// ("Sol", "Merkez", "Sag", "Alt") or "Ust palet" for the shell-level palette.
/// </summary>
public sealed record PanelDescriptor(
    string Id,
    string Title,
    PhonePanelBehavior Phone,
    string PhoneTab,
    string TabletPane);

public static class PanelRegistry
{
    // Order matters: phone tabs and tablet tab rows follow registry order.
    public static IReadOnlyList<PanelDescriptor> All { get; } =
    [
        new("scene", "Sahne Görünümü", PhonePanelBehavior.PrimaryTab, "Sahne", "Merkez"),
        new("story", "Hikâye Grafiği (liste)", PhonePanelBehavior.PrimaryTab, "Yazma", "Merkez"),
        new("choice", "Seçim Düzenleyici", PhonePanelBehavior.PrimaryTab, "Seçim", "Merkez"),
        new("play", "Oyna ve Hata Ayıklayıcı", PhonePanelBehavior.PrimaryTab, "Sına", "Merkez"),
        // Prototype addition from Draft C: the play-mode bar, ModeOnly in the test mode.
        new("play-controls", "Oyna Araç Çubuğu", PhonePanelBehavior.ModeOnly, "Sına", "Merkez"),
        new("hierarchy", "Hiyerarşi", PhonePanelBehavior.BottomSheet, "Sahne", "Sol"),
        new("inspector", "Denetçi", PhonePanelBehavior.BottomSheet, "Sahne", "Sag"),
        new("assets", "Varlıklar", PhonePanelBehavior.BottomSheet, "Yazma", "Alt"),
        new("console", "Konsol/Çıktı Günlüğü", PhonePanelBehavior.BottomSheet, "Sına", "Alt"),
        new("issues", "Sorunlar", PhonePanelBehavior.BottomSheet, "Yazma", "Alt"),
        new("history", "Geçmiş Zaman Çizelgesi", PhonePanelBehavior.BottomSheet, "Yazma", "Sag"),
        // Draft A makes search a full-screen top palette; the prototype hosts
        // that palette in the same bottom-sheet container (no extra enum value).
        new("search", "Genel Arama", PhonePanelBehavior.BottomSheet, "Yazma", "Ust palet"),
        new("localization", "Yerelleştirme/Çeviri Masası", PhonePanelBehavior.DesktopTabletOnly, "", "Merkez"),
        new("script", "Betik ve Blok Editörü", PhonePanelBehavior.DesktopTabletOnly, "", "Merkez"),
        new("ai", "Yapay Zekâ Yardımcısı", PhonePanelBehavior.DesktopTabletOnly, "", "Sag"),
    ];

    public static PanelDescriptor ById(string id) =>
        All.FirstOrDefault(p => p.Id == id) ?? All[0];

    /// <summary>Phone bottom tabs, in registry order (Sahne, Yazma, Seçim, Sına).</summary>
    public static IReadOnlyList<string> PhoneTabs { get; } =
        All.Where(p => p.Phone == PhonePanelBehavior.PrimaryTab)
           .Select(p => p.PhoneTab)
           .Distinct()
           .ToArray();

    public static IEnumerable<PanelDescriptor> TabletPane(string pane) =>
        All.Where(p => p.TabletPane == pane);
}
