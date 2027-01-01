using Fluester.Engine;

namespace Fluester.Core.Tests;

/// <summary>Im Zweifel bleibt der Text, wie er gesagt wurde: Fälle, in denen die Regeln früher Wörter, Sätze oder Dateien verloren haben.</summary>
public class NoLostWordsTests
{
    static string Rules(string s, CleanupOptions? o = null) => TextPipeline.RuleBased(s, o ?? new CleanupOptions());

    [Theory]
    // Hauptwort + gleich klingendes Tunwort ist kein Stotterer
    [InlineData("Die Waren waren zu teuer.", "Die Waren waren zu teuer.")]
    [InlineData("Die Kosten kosten uns den Kopf.", "Die Kosten kosten uns den Kopf.")]
    [InlineData("Wir wollen gutes Essen essen.", "Wir wollen gutes Essen essen.")]
    [InlineData("Wir waren Waren kaufen.", "Wir waren Waren kaufen.")]
    [InlineData("Die, die die Arbeit machen, sind müde.", "Die, die die Arbeit machen, sind müde.")]
    [InlineData("Der, der der Oma hilft, ist nett.", "Der, der der Oma hilft, ist nett.")]
    [InlineData("Weißt du, was was kostet?", "Weißt du, was was kostet?")]
    [InlineData("Das schreibt man O T T O.", "Das schreibt man O T T O.")]
    [InlineData("Die Nummer ist zwanzig zwanzig.", "Die Nummer ist zwanzig zwanzig.")]
    // Echte Stotterer weiterhin
    [InlineData("Ich ich wollte das das das sagen.", "Ich wollte das sagen.")]
    [InlineData("I I think we we should go.", "I think we should go.")]
    [InlineData("Wir müssen müssen los.", "Wir müssen los.")]
    public void Stutters(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Theory]
    [InlineData("Ich habe Paul gesehen, ich meine Peter.", "Ich habe Paul gesehen, ich meine Peter.")]
    [InlineData("Kannst du Lisa anrufen, ich meine Anna?", "Kannst du Lisa anrufen, ich meine Anna?")]
    [InlineData("Ruf Paul an, ich meine Peter.", "Ruf Paul an, ich meine Peter.")]
    [InlineData("Ich weiß nicht, ich meine ja, aber das geht nicht.", "Ich weiß nicht, ich meine ja, aber das geht nicht.")]
    [InlineData("Das Essen war gut, ich meine das Dessert war schlecht.", "Das Essen war gut, ich meine das Dessert war schlecht.")]
    [InlineData("Das ist schön, ich meine das ernst.", "Das ist schön, ich meine das ernst.")]
    [InlineData("Ich war in Berlin, ich meine in der Stadt war wirklich viel los.", "Ich war in Berlin, ich meine in der Stadt war wirklich viel los.")]
    // Eindeutige Korrekturen weiterhin
    [InlineData("Nimm das Rad, ich meine das Auto.", "Nimm das Auto.")]
    [InlineData("Ich will das rote Rad, ich meine das blaue Auto.", "Ich will das blaue Auto.")]
    [InlineData("Wir treffen uns morgen, ich meine wir treffen uns übermorgen.", "Wir treffen uns übermorgen.")]
    [InlineData("Ruf Paul, ich meine Peter.", "Ruf Peter.")]
    [InlineData("Wir kommen am Montag, nein warte, am Dienstag Nachmittag um 4.", "Wir kommen am Dienstag Nachmittag um 4.")]
    [InlineData("Take the car, I mean the bike.", "Take the bike.")]
    public void Corrections(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Theory]
    [InlineData("Ich nehme den Bus... streich das... ich nehme das Rad.", "Ich nehme das Rad.")]
    [InlineData("Ich nehme den Bus… Streich das. Ich nehme das Rad.", "Ich nehme das Rad.")]
    [InlineData("Kommst du?! Streich das. Komm bitte.", "Komm bitte.")]
    [InlineData("Das kostet 3 Mio. Euro. Streich das. Es ist gratis.", "Es ist gratis.")]
    [InlineData("Er hat 3 Mio. Das ist viel. Streich das. Gut.", "Er hat 3 Mio. Gut.")]
    [InlineData("Hallo. Ich wohne in der Hauptstr. 5. Streich das. Ich ziehe um.", "Hallo. Ich ziehe um.")]
    [InlineData("Hallo Lisa\nIch nehme den Bus.\nStreich das.\nIch nehme das Rad.", "Hallo Lisa\nIch nehme das Rad.")]
    [InlineData("Wir treffen uns um 4. Ich nehme den Bus. Streich das. ich laufe lieber.", "Wir treffen uns um 4. Ich laufe lieber.")]
    public void ScratchThatTakesExactlyOneSentence(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Theory]
    [InlineData("Ähm.", "")]
    [InlineData("Ähm?", "")]
    [InlineData("Äh, ähm, öh.", "")]
    [InlineData("Wir treffen uns um 4. Ähm, ich nehme den Bus.", "Wir treffen uns um 4. Ich nehme den Bus.")]
    [InlineData("Wir treffen uns um 4. Ähm, äh, ich nehme den Bus.", "Wir treffen uns um 4. Ich nehme den Bus.")]
    [InlineData("Die Ehm-Welk-Straße ist gesperrt.", "Die Ehm-Welk-Straße ist gesperrt.")]
    public void Fillers(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Fact]
    public void OnlyAHesitationIsNothingInEveryStyleButASpokenPeriodStays()
    {
        foreach (var style in Enum.GetValues<WritingStyle>()) Assert.Equal("", Rules("Ähm.", new CleanupOptions(Style: style)));
        Assert.Equal(".", Rules("Punkt", new CleanupOptions(SpokenPunctuation: true)));
    }

    [Theory]
    [InlineData("Ruf mich an neue Zeile Liebe Grüße", "Ruf mich an\nLiebe Grüße")]
    [InlineData("Ich mache das neue Zeile danke dir", "Ich mache das\nDanke dir")]
    [InlineData("Ich rufe dich an neuer Absatz bis dann", "Ich rufe dich an\n\nBis dann")]
    [InlineData("Das ist eine ganz neue Zeile.", "Das ist eine ganz neue Zeile.")]
    [InlineData("Am Anfang der letzten Seite steht der erste Zeilenumbruch.", "Am Anfang der letzten Seite steht der erste Zeilenumbruch.")]
    [InlineData("Füge eine neue Zeile ein.", "Füge eine neue Zeile ein.")]
    public void SpokenCommands(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Theory]
    [InlineData("Ich rufe dich an Punkt", "Ich rufe dich an.")]
    [InlineData("Das kostet 3 Komma 5 Euro", "Das kostet 3,5 Euro.")]
    [InlineData("Schau auf www Punkt google Punkt com nach", "Schau auf www.google.com nach.")]
    [InlineData("Wir starten um Punkt 8 Uhr", "Wir starten um Punkt 8 Uhr.")]
    [InlineData("Das gilt Klammer auf fast immer Klammer zu.", "Das gilt (fast immer).")]
    [InlineData("Der Punkt ist wichtig und das Komma auch", "Der Punkt ist wichtig und das Komma auch.")]
    public void SpokenPunctuation(string said, string expected) => Assert.Equal(expected, Rules(said, new CleanupOptions(SpokenPunctuation: true)));

    [Theory]
    [InlineData("https://example.com/form?Id=5,Abc")]
    [InlineData("https://example.com/a,b;c!D")]
    public void LinksStayIntact(string link) => Assert.Equal($"Der Link ist {link} dort", Rules($"der Link ist {link} dort", new CleanupOptions(Style: WritingStyle.Casual)));

    static string Clean(string said, WritingStyle style, params (string Trigger, string Text)[] snippets) =>
        new DictationService(new FileSecretStore(Path.Combine(Path.GetTempPath(), "fluester-test-keine.json")))
            .CleanTextAsync(said, style, "Test", new Settings { Snippets = snippets.Select(s => new Snippet { Trigger = s.Trigger, Text = s.Text }).ToList() }).GetAwaiter().GetResult().Text;

    [Fact]
    public void SnippetsInsideASentenceKeepTheirExactText()
    {
        Assert.Equal("Bitte hier eintragen: https://example.com/form?Id=5,Abc danke.",
            Clean("bitte hier eintragen: mein Formular danke", WritingStyle.Formal, ("mein Formular", "https://example.com/form?Id=5,Abc")));
        Assert.Equal("Der Code ist if (a,b)\n    run();\n\n\n\nende", Clean("der Code ist mein Block", WritingStyle.Casual, ("mein Block", "if (a,b)\n    run();\n\n\n\nende")));
        Assert.Equal("die nummer ist AbC-123-XyZ", Clean("Die Nummer ist meine Kennung", WritingStyle.VeryCasual, ("meine Kennung", "AbC-123-XyZ")));
        // Kein doppeltes Satzzeichen, sonst Punkt wie bisher
        Assert.Equal("Danke dir und Liebe Grüße!", Clean("danke dir und mein Gruß", WritingStyle.Formal, ("mein Gruß", "Liebe Grüße!")));
        Assert.Equal("Ich wohne in Musterweg 5.", Clean("ich wohne in meine Adresse", WritingStyle.Formal, ("meine Adresse", "Musterweg 5")));
        // „Mail“ steckt auch in „E-Mail“
        Assert.Equal("Schick mir eine E-Mail an anna@example.com bitte.", Clean("schick mir eine E-Mail an Mail bitte", WritingStyle.Formal, ("Mail", "anna@example.com")));
        // Zweimal hintereinander ist kein Stotterer
        Assert.Equal("Und dann hopp hopp los.", Clean("und dann Sprung Sprung los", WritingStyle.Formal, ("Sprung", "hopp")));
    }

    // ───────────── Leise Mikrofone

    static float[] Voice(double rms, double noise, double seconds = 2)
    {
        var r = new Random(3);
        var f = new float[(int)(16000 * (seconds + 1))];
        for (int i = 0; i < f.Length; i++)
        {
            bool speaking = i > 8000 && i < 8000 + seconds * 16000 && i / 3200 % 4 != 3;
            f[i] = (float)((speaking ? Math.Sin(i * 0.08) * rms * 1.41 : 0) + (r.NextDouble() - .5) * noise * 3.4);
        }
        return f;
    }

    [Fact]
    public void QuietSpeechCountsNoiseDoesNot()
    {
        foreach (var rms in new[] { 0.1, 0.03, 0.01, 0.007 })
        {
            var v = Voice(rms, 0.0003);
            var t = AudioUtil.TrimSilence(v, 16000);
            Assert.True(t.Length > 16000 * 1.8, $"{rms}: nur {t.Length / 16000.0:0.0} s übrig");
            Assert.True(AudioUtil.HasSpeech(t, 16000), $"{rms}");
        }
        Assert.False(AudioUtil.HasSpeech(AudioUtil.TrimSilence(Voice(0, 0.0003), 16000), 16000));
        Assert.False(AudioUtil.HasSpeech(AudioUtil.TrimSilence(Voice(0, 0.003), 16000), 16000));
        Assert.False(AudioUtil.HasSpeech(AudioUtil.TrimSilence(new float[32000], 16000), 16000));
        Assert.False(AudioUtil.HasSpeech(Array.Empty<float>(), 16000));
    }

    // ───────────── Kurz gesperrte Dateien (Virenscanner, Sicherung)

    static FileStream Lock(string file) => new(file, FileMode.Open, FileAccess.ReadWrite, FileShare.None);

    [Fact]
    public void LockedSettingsAreNeverReplacedByDefaults()
    {
        if (!OperatingSystem.IsWindows()) return;   // Linux kennt diese Sperren nicht
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "settings.json");
        File.WriteAllText(file, new Settings { OnboardingDone = true, Dictionary = { new DictionaryEntry { Term = "Beeni" } } }.ToJson());
        SettingsStore store;
        using (Lock(file))
        {
            store = new SettingsStore(file);
            Assert.True(store.Unread);
            store.Update(s => s.Sounds = false);
        }
        Assert.Contains("Beeni", File.ReadAllText(file));
        using var watcher = new SettingsFileWatcher(store, a => a());
        Assert.True(SpinWait.SpinUntil(() => store.Current.OnboardingDone, 5000), "nach der Sperre nicht nachgelesen");
        store.Update(s => s.Sounds = false);
        Assert.Contains("Beeni", File.ReadAllText(file));
        // Änderung von außen, während die Datei beim Nachlesen gesperrt ist
        File.WriteAllText(file, new Settings { OnboardingDone = true, CustomHotkeyName = "F13" }.ToJson());
        using (Lock(file)) Thread.Sleep(700);
        Assert.True(SpinWait.SpinUntil(() => store.Current.CustomHotkeyName == "F13", 5000), "Änderung verpasst");
    }

    [Fact]
    public void LockedKeyFileKeepsTheOtherKeys()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "keys.json");
        var store = new FileSecretStore(file);
        store.Set("mistral", "a");
        store.Set("xai", "b");
        using (Lock(file)) Assert.Throws<FluesterException>(() => store.Set("xai", "c"));
        Assert.Equal("a", store.Get("mistral"));
        Assert.Equal("b", store.Get("xai"));
        var t = Task.Run(() => { using (Lock(file)) Thread.Sleep(200); });
        Thread.Sleep(50);
        store.Set("xai", "c");
        t.Wait();
        Assert.Equal("a", store.Get("mistral"));
        Assert.Equal("c", store.Get("xai"));
    }

    [Fact]
    public void LockedHistoryDoesNotFailTheDictation()
    {
        if (!OperatingSystem.IsWindows()) return;
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "history.json");
        var store = new HistoryStore(file);
        store.Add(new HistoryItem { Text = "eins" });
        using (new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.Read)) store.Add(new HistoryItem { Text = "zwei" });
        store.Add(new HistoryItem { Text = "drei" });
        Assert.Equal(new[] { "drei", "zwei", "eins" }, new HistoryStore(file).Items.Select(i => i.Text));
    }

    [Fact]
    public void EmptyProviderFieldsUseTheDefaults()
    {
        var c = new ApiConfig("groq", "", " ").Filled(transcription: true);
        Assert.Equal((ProviderPreset.Groq.BaseUrl, ProviderPreset.Groq.TranscriptionModel), (c.BaseUrl, c.Model));
        Assert.Equal(ProviderPreset.Groq.ChatModel, new ApiConfig("groq", "", "").Filled(transcription: false).Model);
        Assert.Equal("mein-modell", new ApiConfig("groq", "", "mein-modell").Filled(transcription: true).Model);
        Assert.Equal("", new ApiConfig("unbekannt", "", "").Filled(transcription: true).Model);
    }

    sealed class SilentStream : MemoryStream
    {
        public override async ValueTask<int> ReadAsync(Memory<byte> buffer, CancellationToken ct = default) { await Task.Delay(Timeout.Infinite, ct); return 0; }
    }

    [Fact]
    public async Task StalledDownloadEndsWithAMessageACancelledOneDoesNot()
    {
        var e = await Assert.ThrowsAsync<FluesterException>(() => Updates.ReadAsync(new SilentStream(), new byte[8], default, TimeSpan.FromMilliseconds(100)));
        Assert.Contains("steht still", e.Message);
        using var cts = new CancellationTokenSource(100);
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => Updates.ReadAsync(new SilentStream(), new byte[8], cts.Token));
    }

    [Fact]
    public void InvisibleCharacterInTheKeyIsNamed() =>
        Assert.Contains("ungültige Zeichen", Assert.Throws<FluesterException>(() => new OpenAICompatibleClient("https://api.example.com/v1", "sk-abc\u200B").ChatRequest("m", "s", "u")).Message);
}
