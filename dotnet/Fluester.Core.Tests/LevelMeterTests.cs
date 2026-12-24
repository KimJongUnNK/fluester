using Fluester.Core;
using Xunit;

public class LevelMeterTests
{
    [Fact]
    public void QuietMicSpeechFillsTheBar()
    {
        var m = new LevelMeter();
        // Leises Mikrofon: Rauschen bei 0,10, Sprache nur bis 0,40 (≈ -37 dB)
        for (int i = 0; i < 20; i++) m.Next(0.10f);
        float max = 0;
        for (int i = 0; i < 40; i++) max = Math.Max(max, m.Next(i % 4 == 0 ? 0.40f : 0.28f));
        Assert.True(max > 0.8f, $"Sprache zu klein: {max}");
    }

    [Fact]
    public void SilenceStaysFlat()
    {
        var m = new LevelMeter();
        float max = 0;
        for (int i = 0; i < 60; i++) max = Math.Max(max, m.Next(0.12f + (i % 3) * 0.01f));
        Assert.True(max < 0.15f, $"Rauschen zu groß: {max}");
    }

    [Fact]
    public void LoudMicDoesNotClipForever()
    {
        var m = new LevelMeter();
        for (int i = 0; i < 10; i++) m.Next(0.2f);
        var vals = new List<float>();
        for (int i = 0; i < 40; i++) vals.Add(m.Next(i % 2 == 0 ? 0.95f : 0.6f));
        Assert.Contains(vals, v => v < 0.9f);   // Unterschiede bleiben sichtbar
        Assert.Contains(vals, v => v > 0.95f);
    }
}
