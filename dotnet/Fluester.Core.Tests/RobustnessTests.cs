using Fluester.Engine;

namespace Fluester.Core.Tests;

/// <summary>Kaputte Dateien, Rechte und Text-Regeln, die früher still Daten verloren oder Wörter verschluckt haben.</summary>
public class RobustnessTests
{
    const string Valid = """{ "hotkey": "capsLock", "dictionary": [ { "term": "Beeni" } ], "snippets": [ { "trigger": "adresse", "text": "Musterweg 1" } ] }""";

    [Fact]
    public void BrokenSettingsAreBackedUpInsteadOfSilentlyOverwritten()
    {
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "settings.json");
        // Von Hand bearbeitet, Komma vergessen
        var broken = Valid.Replace("\"capsLock\",", "\"capsLock\"");
        File.WriteAllText(file, broken);
        var store = new SettingsStore(file);
        Assert.Equal(HotkeyChoice.RightCtrl, store.Current.Hotkey);
        var backup = Assert.Single(Directory.GetFiles(h.Dir, "settings.json.kaputt-*"));
        Assert.Equal(broken, File.ReadAllText(backup));
        // Nächstes Speichern überschreibt die Datei – Wörterbuch und Textbausteine liegen aber noch in der Sicherung
        store.Update(s => s.Sounds = false);
        Assert.Contains("Beeni", File.ReadAllText(backup));
    }

    [Fact]
    public void ReloadKeepsCurrentSettingsWhileTheFileIsBroken()
    {
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "settings.json");
        File.WriteAllText(file, Valid);
        var store = new SettingsStore(file);
        int changes = 0;
        store.Changed += _ => changes++;
        File.WriteAllText(file, "{ \"hotkey\": ");
        store.Reload();
        Assert.Equal(HotkeyChoice.CapsLock, store.Current.Hotkey);
        Assert.Equal("Beeni", store.Current.Dictionary[0].Term);
        Assert.Equal(0, changes);
        File.WriteAllText(file, Valid.Replace("capsLock", "f8"));
        store.Reload();
        Assert.Equal(HotkeyChoice.F8, store.Current.Hotkey);
        Assert.Equal(1, changes);
    }

    [Fact]
    public void BrokenHandEditIsBackedUpBeforeTheAppSaves()
    {
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "settings.json");
        File.WriteAllText(file, Valid);
        var store = new SettingsStore(file);
        // Neue Einträge von Hand ergänzt, Tippfehler drin – dann speichert die App selbst etwas
        File.WriteAllText(file, Valid.Replace("[ { \"term\": \"Beeni\" } ]", "[ { \"term\": \"Beeni\" } { \"term\": \"Handarbeit\" } ]"));
        store.Update(s => s.MicrophoneName = "Yeti");
        Assert.Contains("Handarbeit", File.ReadAllText(Assert.Single(Directory.GetFiles(h.Dir, "settings.json.kaputt-*"))));
        Assert.Equal("Beeni", new SettingsStore(file).Current.Dictionary[0].Term);
    }

    [Fact]
    public void NullEntriesInSettingsDoNotCrashLater()
    {
        Assert.True(Settings.TryFromJson("""
            { "dictionary": [ null, { "term": null, "soundsLike": [ null, "bini" ] } ],
              "snippets": [ null, { "trigger": null, "text": null } ],
              "cloudChat": { "baseUrl": null, "model": null, "providerId": null },
              "whisperModelId": null }
            """, out var s));
        var entry = Assert.Single(s.Dictionary);
        Assert.Equal("", entry.Term);
        Assert.Equal(new[] { "bini" }, entry.SoundsLike);
        Assert.Equal("", Assert.Single(s.Snippets).Trigger);
        Assert.Equal("", s.CloudChat.BaseUrl);
        Assert.Equal("groq", s.CloudChat.ProviderId);
        Assert.Equal("turbo-q5", s.WhisperModelId);
        // Und die Regeln laufen damit durch
        Assert.Equal("Hallo bini", TextPipeline.RuleBased("hallo bini", CleanupOptions.From(s, WritingStyle.Formal), s.Dictionary));
        Assert.Equal(("hallo", false), Vocabulary.ExpandSnippets("hallo", s.Snippets));
        Assert.False(Settings.TryFromJson("kaputt", out var d));
        Assert.Equal(HotkeyChoice.RightCtrl, d.Hotkey);
        Assert.True(Settings.TryFromJson("", out _));
    }

    [Fact]
    public void BrokenHistoryIsBackedUp()
    {
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "history.json");
        File.WriteAllText(file, "[ { \"text\": \"Wichtiges Diktat\" }, ");
        var store = new HistoryStore(file);
        Assert.Empty(store.Items);
        store.Add(new HistoryItem { Text = "Neu" });
        var backup = Assert.Single(Directory.GetFiles(h.Dir, "history.json.kaputt-*"));
        Assert.Contains("Wichtiges Diktat", File.ReadAllText(backup));
        // Einzelne null-Einträge fallen still weg
        File.WriteAllText(file, "[ null, { \"text\": \"ok\" } ]");
        Assert.Equal("ok", Assert.Single(new HistoryStore(file).Items).Text);
    }

    [Fact]
    public void KeyFileIsPrivateAndBrokenKeysAreBackedUp()
    {
        using var h = new TempHome();
        var file = Path.Combine(h.Dir, "keys.json");
        var store = new FileSecretStore(file);
        store.Set("custom", "  geheim  ");
        Assert.Equal("geheim", store.Get("custom"));
        if (!OperatingSystem.IsWindows())
            Assert.Equal(UnixFileMode.UserRead | UnixFileMode.UserWrite, File.GetUnixFileMode(file));
        File.WriteAllText(file, "{ kaputt");
        store.Set("custom", "neu");
        Assert.Equal("neu", store.Get("custom"));
        Assert.Contains("kaputt", File.ReadAllText(Assert.Single(Directory.GetFiles(h.Dir, "keys.json.kaputt-*"))));
    }

    static string Rules(string s) => TextPipeline.RuleBased(s, new CleanupOptions());

    [Fact]
    public void StuttersAcrossACommaOnlyAtTheStartOfAClause()
    {
        // Zwei Teilsätze – das zweite „ich“ ist kein Stotterer
        Assert.Equal("Das glaube ich, ich bin sicher.", Rules("Das glaube ich, ich bin sicher"));
        Assert.Equal("Das meine ich, ich meine es ernst.", Rules("Das meine ich, ich meine es ernst"));
        // Echte Stotterer am Satzanfang, auch mit Komma
        Assert.Equal("Ich wollte fragen.", Rules("Ich, ich wollte fragen"));
        Assert.Equal("Ich wollte fragen.", Rules("Ähm, ich, ich wollte fragen"));
        Assert.Equal("Gut. Ich wollte fragen.", Rules("Gut. Ich, ich wollte fragen"));
        // Ohne Komma wie bisher
        Assert.Equal("Wir müssen los.", Rules("wir wir müssen los"));
    }

    static string Heard(string s) => TextPipeline.RuleBased(TextPipeline.StripHallucinations(s), new CleanupOptions());

    [Fact]
    public void RealSentencesAreNotMistakenForHallucinations()
    {
        // Früher fiel der ganze Satz weg – das komplette Diktat war leer
        Assert.Equal("Danke dir, bis zum nächsten Mal.", Heard("Danke dir, bis zum nächsten Mal"));
        Assert.Equal("Viel Erfolg. Bis zum nächsten Mal.", Heard("Viel Erfolg. Bis zum nächsten Mal."));
        Assert.Equal("", Heard("Bis zum nächsten Mal."));                       // allein: Whisper bei Stille
        Assert.Equal("Das Meeting war gut.", Heard("Das Meeting war gut. Vielen Dank fürs Zuschauen."));
        Assert.Equal("Ich sagte am Ende vielen Dank fürs Zuschauen und ging.", Heard("Ich sagte am Ende vielen Dank fürs Zuschauen und ging"));
        Assert.Equal("", Heard("Untertitel der Amara.org-Community"));
        Assert.Equal("Das kostet 5 * 3 * 2 Euro.", Heard("Das kostet 5 * 3 * 2 Euro"));
        Assert.Equal("Er nickt kurz.", Heard("Er *lacht* nickt kurz"));
    }

    [Fact]
    public void SpokenCommandsAreContentAfterAnArticle()
    {
        Assert.Equal("Die neue Zeile im Code ist falsch.", Rules("Die neue Zeile im Code ist falsch"));
        Assert.Equal("Wir brauchen einen neuen Absatz im Vertrag.", Rules("Wir brauchen einen neuen Absatz im Vertrag"));
        Assert.Equal("Hallo Lisa\nWie geht es dir.", Rules("Hallo Lisa, neue Zeile, wie geht es dir"));
        Assert.Equal("Erster Teil\n\nZweiter Teil", Rules("erster Teil neuer Absatz zweiter Teil"));
        var spoken = new CleanupOptions(SpokenPunctuation: true);
        Assert.Equal("Der Punkt ist wichtig und das Komma auch.", TextPipeline.RuleBased("Der Punkt ist wichtig und das Komma auch", spoken));
        Assert.Equal("Hallo, wie geht es dir?", TextPipeline.RuleBased("Hallo Komma wie geht es dir Fragezeichen", spoken));
    }

    [Fact]
    public void SelfCorrectionsAndListsAvoidFalsePositives()
    {
        Assert.Equal("Bitte lies den Text, korrigiere Fehler.", Rules("Bitte lies den Text, korrigiere Fehler"));
        Assert.Equal("Das ist schlecht.", Rules("Das ist gut, sorry, ich meine schlecht"));
        Assert.Equal("Schreib an Peter.", Rules("Schreib an Paul, oder besser an Peter"));
        // „first“/„second“ als normale Wörter sind keine Aufzählung
        Assert.Equal("The first time I saw it was great, the second time was boring.", Rules("The first time I saw it was great, the second time was boring"));
        Assert.Equal("I came first, second was Tom.", Rules("I came first, second was Tom"));
        Assert.Equal("1. We go home\n2. We eat", Rules("First we go home, second we eat"));
        Assert.Equal("Ich brauche:\n1. Milch\n2. Brot\n3. Eier", Rules("Ich brauche erstens Milch zweitens Brot und drittens Eier"));
    }

    [Theory]
    // „streich das“ mit Objekt oder Verneinung ist Inhalt – früher war der halbe Satz weg
    [InlineData("Bitte vergiss das nicht.", "Bitte vergiss das nicht.")]
    [InlineData("Vergiss das Meeting morgen nicht.", "Vergiss das Meeting morgen nicht.")]
    [InlineData("Streich das Treffen aus dem Kalender.", "Streich das Treffen aus dem Kalender.")]
    [InlineData("Wir sehen uns morgen. Don't forget that.", "Wir sehen uns morgen. Don't forget that.")]
    [InlineData("Vergiss das nicht. Ich nehme den Bus, streich das, ich nehme das Rad.", "Vergiss das nicht. Ich nehme das Rad.")]
    [InlineData("Ich komme morgen, scratch that.", "")]
    // Punkt in Datum, Uhrzeit und Abkürzung ist kein Satzende
    [InlineData("Das Treffen ist am 3. Mai. Streich das. Das Treffen ist am 4. Mai.", "Das Treffen ist am 4. Mai.")]
    [InlineData("Hallo Paul. Wir starten um 15.30 Uhr, streich das, wir telefonieren.", "Hallo Paul. Wir telefonieren.")]
    [InlineData("Ich treffe Dr. Müller, streich das, ich treffe Frau Huber.", "Ich treffe Frau Huber.")]
    [InlineData("Wir treffen uns um 4. Ich nehme den Bus, streich das, Ich nehme das Rad.", "Wir treffen uns um 4. Ich nehme das Rad.")]
    [InlineData("Ich komme am 3. Mai, ich meine am 4. Mai.", "Ich komme am 4. Mai.")]
    // Zahl ersetzt nur eine Zahl, nicht das Wort dahinter („Das kostet 5 6“)
    [InlineData("Wir brauchen 5 Stühle, ich meine 6.", "Wir brauchen 5 Stühle, ich meine 6.")]
    [InlineData("Das kostet 3,50 Euro, ich meine 4,50 Euro.", "Das kostet 3,50 Euro, ich meine 4,50 Euro.")]
    [InlineData("Das kostet 3.50 Euro, ich meine 4.50 Euro.", "Das kostet 3.50 Euro, ich meine 4.50 Euro.")]
    [InlineData("Das kostet 3,50, ich meine 4,50.", "Das kostet 4,50.")]
    [InlineData("Das kostet ca. 5 Euro, ich meine ca. 6 Euro.", "Das kostet ca. 6 Euro.")]
    [InlineData("Wir sind fünf, ich meine sechs.", "Wir sind sechs.")]
    public void SelfCorrectionsDoNotEatContent(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Theory]
    [InlineData("Hat er ihr ihr Buch gegeben?", "Hat er ihr ihr Buch gegeben?")]
    [InlineData("I gave her her book.", "I gave her her book.")]
    [InlineData("Please call nine one one now.", "Please call nine one one now.")]
    [InlineData("Die Nummer ist eins eins null.", "Die Nummer ist eins eins null.")]
    [InlineData("Das ERM zeigt alle Tabellen.", "Das ERM zeigt alle Tabellen.")]
    [InlineData("Er kam früher, um, wie besprochen, die Pläne zu holen.", "Er kam früher, um, wie besprochen, die Pläne zu holen.")]
    [InlineData("Das Ergebnis ist 5*3*2 Euro.", "Das Ergebnis ist 5*3*2 Euro.")]
    public void RealWordsAreNotFillers(string said, string expected) => Assert.Equal(expected, Heard(said));

    [Theory]
    [InlineData("Was brauchen wir? Erstens Milch, zweitens Brot.", "Was brauchen wir?\n1. Milch\n2. Brot")]
    [InlineData("Einkauf neue Zeile erstens Milch, zweitens Brot", "Einkauf\n1. Milch\n2. Brot")]
    [InlineData("First of all, we need money, second of all, we need time", "1. We need money\n2. We need time")]
    public void ListIntroStaysClean(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Theory]
    [InlineData("Das läuft mit .NET und einer .env Datei.", "Das läuft mit .NET und einer .env Datei.")]
    [InlineData(".env Dateien nie hochladen.", ".env Dateien nie hochladen.")]
    [InlineData("iPhone laden. eBay prüfen.", "iPhone laden. eBay prüfen.")]
    [InlineData("Erstens iPhone, zweitens milch", "1. iPhone\n2. Milch")]
    [InlineData("max@example.com ist meine Adresse.", "max@example.com ist meine Adresse.")]
    [InlineData("e-Mail kommt gleich.", "E-Mail kommt gleich.")]
    [InlineData("Das ist gut .", "Das ist gut.")]
    public void NamesKeepTheirSpelling(string said, string expected) => Assert.Equal(expected, Rules(said));

    [Fact]
    public void LinksSurviveTheVeryCasualStyle() =>
        Assert.Equal("schau mal https://youtu.be/dQw4w9WgXcQ an",
            TextPipeline.RuleBased("Schau mal https://youtu.be/dQw4w9WgXcQ an.", new CleanupOptions(Style: WritingStyle.VeryCasual)));

    [Theory]
    [InlineData("Wie geht es dir, Fragezeichen?", "Wie geht es dir?")]
    [InlineData("Wichtig Doppelpunkt: morgen kommen", "Wichtig: morgen kommen.")]
    [InlineData("Die E Bindestrich Mail ist da", "Die E-Mail ist da.")]
    public void SpokenPunctuationIsNotDoubled(string said, string expected) =>
        Assert.Equal(expected, TextPipeline.RuleBased(said, new CleanupOptions(SpokenPunctuation: true)));

    [Fact]
    public void DottedAbbreviationsDoNotStartASentence()
    {
        Assert.Equal("Das ist z.B. so und d.h. wir gehen.", Rules("das ist z.B. so und d.h. wir gehen"));
        Assert.Equal("Am 3. Nov. kommt er. Dann sehen wir.", Rules("am 3. Nov. kommt er. dann sehen wir"));
        Assert.Equal("Das mag ich so. Dann eben nicht.", Rules("das mag ich so. dann eben nicht"));
    }
}
