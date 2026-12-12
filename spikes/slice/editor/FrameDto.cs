using System.Text.Json.Serialization;

namespace SliceEditor;

/// <summary>slice_frame_json çıktısının C# karşılığı (bkz. slice.h).</summary>
internal sealed class FrameDto
{
    [JsonPropertyName("background")]
    public string? Background { get; set; }

    [JsonPropertyName("sprites")]
    public List<SpriteDto> Sprites { get; set; } = [];

    [JsonPropertyName("textbox")]
    public TextBoxDto? Textbox { get; set; }

    [JsonPropertyName("choices")]
    public List<ChoiceDto> Choices { get; set; } = [];

    [JsonPropertyName("revision")]
    public ulong Revision { get; set; }

    [JsonPropertyName("ended")]
    public bool Ended { get; set; }

    [JsonPropertyName("notice")]
    public string? Notice { get; set; }
}

internal sealed class SpriteDto
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = "";

    [JsonPropertyName("image")]
    public string Image { get; set; } = "";

    [JsonPropertyName("x")]
    public double X { get; set; }

    [JsonPropertyName("y_bottom")]
    public double YBottom { get; set; }

    [JsonPropertyName("height")]
    public double Height { get; set; }

    [JsonPropertyName("flip_x")]
    public bool FlipX { get; set; }

    [JsonPropertyName("tint")]
    public float[] Tint { get; set; } = [];
}

internal sealed class TextBoxDto
{
    [JsonPropertyName("speaker")]
    public string? Speaker { get; set; }

    [JsonPropertyName("text")]
    public string Text { get; set; } = "";

    [JsonPropertyName("line_id")]
    public string LineId { get; set; } = "";

    [JsonPropertyName("speaker_color")]
    public float[] SpeakerColor { get; set; } = [];
}

internal sealed class ChoiceDto
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = "";

    [JsonPropertyName("text")]
    public string Text { get; set; } = "";

    [JsonPropertyName("enabled")]
    public bool Enabled { get; set; }

    [JsonPropertyName("hint")]
    public string? Hint { get; set; }
}
