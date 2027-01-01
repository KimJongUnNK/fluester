using System.Text;
using System.Text.RegularExpressions;

namespace Fluester.Core;

/// <summary>Optionen für die regelbasierte Bereinigung.</summary>
public sealed record CleanupOptions(
    bool RemoveFillers = true,
    bool SelfCorrections = true,
    bool SpokenCommands = true,
    bool SpokenPunctuation = false,
    bool FormatLists = true,
    WritingStyle Style = WritingStyle.Formal)
{
    public static CleanupOptions From(Settings s, WritingStyle style) =>
        new(s.RemoveFillers, s.ApplySelfCorrections, s.SpokenCommands, s.SpokenPunctuation, s.FormatLists, style);
}

/// <summary>Regelbasierte Textbereinigung – gleiches Verhalten wie FluesterCore (Swift) auf dem Mac.
/// Läuft immer: vor dem Sprachmodell (Füllwörter, Befehle) und danach (Wörterbuch, Leerzeichen, Stil).</summary>
public static class TextPipeline
{
    // ───────────────────────── Gesamtablauf

    public static string RuleBased(string raw, CleanupOptions options, IEnumerable<DictionaryEntry>? dictionary = null)
    {
        var t = Preprocess(raw, options);
        if (options.SelfCorrections && options.Style != WritingStyle.Raw) t = ApplySelfCorrections(t);
        if (options.FormatLists && options.Style != WritingStyle.Raw) t = FormatLists(t);
        return FinalizeText(t, options, dictionary);
    }

    /// <summary>Vor dem Sprachmodell: was Regeln sicher können.</summary>
    public static string Preprocess(string raw, CleanupOptions options)
    {
        var t = raw.Replace("\r\n", "\n");
        t = CollapseSpaces(t);
        if (options.SpokenCommands) t = ApplySpokenCommands(t);
        if (options.SpokenPunctuation) t = ApplySpokenPunctuation(t);
        if (options.RemoveFillers)
        {
            bool hadWords = HasWords(t);
            t = RemoveFillers(t);
            // Nur „Ähm.“ gesagt: nichts einfügen statt eines einsamen Punkts (ein diktiertes „Punkt“ bleibt)
            if (hadWords && !HasWords(t)) return "";
            t = RemoveStutters(t);
        }
        return FixSpacing(t);
    }

    static bool HasWords(string s) => s.Any(char.IsLetterOrDigit);

    /// <summary>Nach dem Sprachmodell: Wörterbuch, Leerzeichen, Großschreibung, Stil.</summary>
    public static string FinalizeText(string text, CleanupOptions options, IEnumerable<DictionaryEntry>? dictionary = null)
    {
        var t = Vocabulary.ApplyDictionary(text, dictionary ?? Enumerable.Empty<DictionaryEntry>());
        t = FixSpacing(t);
        switch (options.Style)
        {
            case WritingStyle.Raw:
                t = CapitalizeSentences(t);
                break;
            case WritingStyle.Formal:
            case WritingStyle.Excited:
                t = CapitalizeSentences(t);
                t = EnsureFinalPunctuation(t);
                break;
            case WritingStyle.Casual:
                t = CapitalizeSentences(t);
                t = DropFinalPeriod(t);
                break;
            case WritingStyle.VeryCasual:
                // Links bleiben, wie sie sind – klein geschrieben führen sie ins Leere
                t = Regex.Replace(DropFinalPeriod(t), @"\S+", m => m.Value.Contains("://") ? m.Value : m.Value.ToLowerInvariant());
                break;
        }
        return t.Trim();
    }

    // ───────────────────────── Whisper-Halluzinationen

    /// <summary>Abspann-Texte aus Untertiteln, die niemand diktiert: der ganze Satz, der sie enthält, fällt weg.</summary>
    static readonly string[] HallucinatedCredits =
    {
        "untertitel im auftrag des zdf", "untertitelung des zdf", "untertitel von stephanie geiges", "untertitelung im auftrag des zdf",
        "copyright wdr", "swr 2020", "amara.org", "subtitles by the amara.org community",
    };

    /// <summary>Floskeln, die Whisper bei Stille anhängt, die aber auch Teil eines echten Satzes sein können:
    /// nur entfernen, wenn sie als eigener Satz dastehen.</summary>
    static readonly string[] HallucinatedPhrases =
    {
        "vielen dank fürs zuschauen", "danke fürs zuschauen", "thank you for watching", "thanks for watching", "please subscribe",
    };

    /// <summary>Kann ein ganz normaler Gruß sein („Danke dir, bis zum nächsten Mal“): nur wenn sonst nichts erkannt wurde.</summary>
    static readonly string[] HallucinatedAlone = { "bis zum nächsten mal" };

    public static string StripHallucinations(string text)
    {
        // Marker wie [BLANK_AUDIO], (Musik), *lacht* – aber nicht „5 * 3 * 2“ oder „5*3*2“
        var t = Text.Replace(text, @"\[[^\]]{1,40}\]|\((?:musik|music|applaus|applause|lachen|laughter|stille|silence|räuspern|seufzen)[^)]{0,20}\)|(?<![\p{L}\p{N}])\*(?=\S)[^*]{1,30}(?<=\S)\*", " ");
        var low = t.ToLowerInvariant();
        foreach (var h in HallucinatedCredits)
            if (low.Contains(h)) t = Text.Replace(t, @"(?:^|(?<=[.!?]))\s*[^.!?]*" + Regex.Escape(h) + @"[^.!?]*[.!?]?", " ");
        foreach (var h in HallucinatedPhrases)
            if (low.Contains(h)) t = Text.Replace(t, @"(?:^|(?<=[.!?]))\s*" + Regex.Escape(h) + @"\s*[.!?]*(?=\s|$)", " ");
        t = CollapseSpaces(t).Trim();
        return HallucinatedAlone.Contains(Vocabulary.Normalize(t)) ? "" : t;
    }

    // ───────────────────────── Füllwörter und Stotterer

    /// <summary>Reine Verlegenheitslaute, die nie Inhalt sind.</summary>
    const string Hesitation = "(?:ä+h+m*|ö+h+m*|e+h+m+|u+h+m+|u+m{2,}|u+h{2,}|e+r+m+|h+m{2,}|ä+m+)";
    /// <summary>Mehrdeutig (dt. „um“ = Präposition): nur wenn mit Komma/Auslassung abgesetzt.</summary>
    const string Ambiguous = "(?:uh|um|hm|eh)";

    static readonly HashSet<string> CommaKeepers = new()
    {
        "dass", "weil", "wenn", "ob", "obwohl", "damit", "sodass", "bevor", "nachdem", "während", "falls",
        "sobald", "aber", "sondern", "denn", "doch", "jedoch", "als", "wie", "welche", "welcher", "welches",
        "but", "which", "who", "because",
    };

    /// <summary>„…, um, wie besprochen, die Pläne zu holen“ – hier ist „um“ die Präposition, kein englisches „um“.</summary>
    static readonly HashSet<string> AfterGermanUm = new() { "wie", "wenn", "falls", "soweit", "sofern", "ohne", "nach", "zum" };

    public static string RemoveFillers(string text)
    {
        var t = ReplaceFiller(text, Hesitation, requireDelimiter: false);
        return ReplaceFiller(t, Ambiguous, requireDelimiter: true);
    }

    static string ReplaceFiller(string text, string core, bool requireDelimiter)
    {
        var after = requireDelimiter ? @"(?:[ \t]*(?:,|…|\.\.\.))" : @"(?:[ \t]*(?:,|…|\.\.\.))?";
        var re = Text.Re(@"([ \t]*,)?[ \t]*(?<![\p{L}\p{N}])(" + core + @")(?![\p{L}\p{N}]|-\p{L})" + after);
        var sb = new StringBuilder();
        var chars = text.ToCharArray();
        int last = 0, sentence = -1;   // sentence: Hierhin ist der Satzanfang gewandert („Ähm, äh, ich“)
        foreach (Match m in re.Matches(text))
        {
            bool hadComma = m.Groups[1].Success;
            var filler = m.Groups[2].Value;
            if (filler.All(char.IsUpper)) continue; // Abkürzung („das ERM“), kein „erm“
            if (requireDelimiter)
            {
                var before = text[..m.Index];
                var bt = Text.TrimH(before);
                bool atStart = bt.Length == 0 || (before.Length > 0 && before[^1] == '\n') || ".!?".Contains(bt.Length > 0 ? bt[^1] : ' ');
                if (!hadComma && !atStart) continue;
            }
            int end = m.Index + m.Length;
            int k = end;
            while (k < text.Length && char.IsWhiteSpace(text[k])) k++;
            int w = k;
            while (w < text.Length && char.IsLetter(text[w])) w++;
            var nextWord = text[k..w].ToLowerInvariant();
            if (filler.Equals("um", StringComparison.OrdinalIgnoreCase) && AfterGermanUm.Contains(nextWord)) continue;
            // „Um 4. Ähm, ich komme“: Das große Ä stand am Satzanfang, also beginnt der Satz jetzt mit dem nächsten Wort
            int at = m.Groups[2].Index;
            if (char.IsUpper(chars[at]) && (at == sentence || AtSentenceStart(text, at)) && w > k && !KeepsLowerStart(text, k))
            {
                chars[k] = char.ToUpperInvariant(chars[k]);
                sentence = k;
            }
            sb.Append(chars, last, m.Index - last);
            sb.Append(hadComma && CommaKeepers.Contains(nextWord) ? ", " : " ");
            last = end;
        }
        sb.Append(chars, last, text.Length - last);
        return FixSpacing(sb.ToString());
    }

    /// <summary>Wörter, deren Verdopplung oft korrekt ist („die die“, „ja ja“).</summary>
    static readonly HashSet<string> DoubleOk = new()
    {
        "der", "die", "das", "den", "dem", "des", "had", "that", "sie", "is", "es", "ja", "nein", "no", "so",
        "na", "ha", "haha", "bye", "very", "sehr", "yeah", "tschüss", "danke", "bitte", "gut", "mal",
        "was", "wer", // „Weißt du, was was kostet?“
        "ihr", "her", // „Hat er ihr ihr Buch gegeben?“, „I gave her her book“
    };

    /// <summary>Zahlwörter: doppelt gehören sie zur Nummer („eins eins null“).</summary>
    static readonly HashSet<string> NumberWords = new()
    {
        "null", "eins", "zwei", "zwo", "drei", "vier", "fünf", "sechs", "sieben", "acht", "neun", "zehn", "elf", "zwölf",
        "zwanzig", "dreißig", "vierzig", "fünfzig", "sechzig", "siebzig", "achtzig", "neunzig", "hundert", "twenty", "thirty", "forty", "fifty",
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    };

    /// <summary>Zugleich Artikel und Relativpronomen: „Die, die die Arbeit machen“ ist ein richtiger Satz.</summary>
    static readonly HashSet<string> RelativePronouns = new() { "der", "die", "das", "den", "dem" };

    /// <summary>Stotterer: „ich ich wollte“ → „ich wollte“. Artikel erst ab dreifacher Wiederholung.
    /// Über ein Komma hinweg nur am Satz- bzw. Teilsatzanfang („Ich, ich wollte“) – „Das glaube ich, ich bin sicher“
    /// sind zwei Teilsätze, da fehlte sonst ein Wort.</summary>
    public static string RemoveStutters(string text)
    {
        var re = Text.Re(@"(?<![\p{L}\p{N}])(\p{L}+)((?:[ ,]+\1)+)(?![\p{L}\p{N}])");
        var sb = new StringBuilder();
        int last = 0;
        foreach (Match m in re.Matches(text))
        {
            var word = m.Groups[1].Value;
            int repeats = m.Groups[2].Value.Split(new[] { ' ', ',' }, StringSplitOptions.RemoveEmptyEntries).Length;
            if (DoubleOk.Contains(word.ToLowerInvariant()) && repeats < 2) continue;
            if (NumberWords.Contains(word.ToLowerInvariant())) continue;
            if (m.Groups[2].Value.Contains(',') && (RelativePronouns.Contains(word.ToLowerInvariant()) || !AtClauseStart(text, m.Index))) continue;
            // Buchstabiert („B B C“), außer dem englischen „I I think“
            if (word.Length == 1 && word is not ("I" or "i")) continue;
            // Groß- und Kleinschreibung verschieden: zwei Wörter („Die Waren waren teuer“, „gutes Essen essen“). Am Satzanfang
            // ist das erste ohnehin groß – dort nur kurze Wörter wie „Ich ich“, nicht „Kosten kosten“
            bool sameCase = Regex.Matches(m.Groups[2].Value, @"\p{L}+").All(r => r.Value == word);
            if (!sameCase && (word.Length > 4 || !AtClauseStart(text, m.Index))) continue;
            sb.Append(text, last, m.Index - last);
            sb.Append(word);
            last = m.Index + m.Length;
        }
        sb.Append(text, last, text.Length - last);
        return sb.ToString();
    }

    /// <summary>Steht vor <paramref name="index"/> nur Leerraum seit Textanfang oder einem Satz-/Teilsatzzeichen?</summary>
    static bool AtClauseStart(string text, int index)
    {
        int i = index - 1;
        while (i >= 0 && Text.IsHSpace(text[i])) i--;
        return i < 0 || ".!?,;:\n\"„“«»(–-".Contains(text[i]);
    }

    /// <summary>Steht vor <paramref name="index"/> nur Leerraum seit Textanfang, Zeilenanfang oder Satzende?</summary>
    static bool AtSentenceStart(string text, int index)
    {
        int i = index - 1;
        while (i >= 0 && Text.IsHSpace(text[i])) i--;
        return i < 0 || ".!?\n".Contains(text[i]);
    }

    // ───────────────────────── Gesprochene Befehle

    const string EnglishDeterminers = "the|a|this|that|my|your|our|every|each";
    /// <summary>Artikel & Co. je Geschlecht – nur der passende macht aus dem Befehl Inhalt: „eine neue Zeile“, aber nicht
    /// „Ich mache das neue Zeile“ oder „Ruf mich an neue Zeile“.</summary>
    const string Feminine = "die|eine|keine|meine|deine|seine|ihre|unsere|eure|diese|jede|welche|" + EnglishDeterminers;
    const string MasculineOrNeuter = "dem|des|(?:k|m|d|s)?ein(?:en|em|es)?|ihr(?:en|em|es)?|unser(?:en|em|es)?|dies(?:er|en|em|es)|jed(?:er|en|em|es)|im|zum|vom|am|beim|" + EnglishDeterminers;
    const string Masculine = "der|den|" + MasculineOrNeuter;
    const string Neuter = "das|ins|" + MasculineOrNeuter;

    /// <summary>Nach Artikel & Co. ist es Inhalt, kein Befehl: „die neue Zeile im Code“, „einen neuen Absatz im Vertrag“,
    /// „der Punkt ist“ – auch mit einem Wort dazwischen („eine ganz neue Zeile“).</summary>
    static string NotAfter(string determiners) =>
        @"(?<!(?<!\p{L})(?:" + determiners + @")[ \t]+(?:(?:ganz|völlig|komplett|einzige|erste|zweite|letzte|weitere|ersten|zweiten|letzten|einzigen|weiteren|very|first|last|whole)[ \t]+)?)";

    public static string ApplySpokenCommands(string text)
    {
        const string paragraph = @"(?:neuer|neuen|nächster|nächsten)\s+absatz|new\s+paragraph|next\s+paragraph";
        const string line = @"(?:neue|nächste)\s+zeile|new\s+line|next\s+line";
        const string lineBreak = @"zeilenumbruch|line\s+break";
        string Command(string words, string determiners) => @"[ \t]*(?:[,;:][ \t]*)?(?<![\p{L}])" + NotAfter(determiners) + "(?:" + words + @")(?![\p{L}])[.,;:!]?[ \t]*";
        var t = Text.Replace(text, Command(paragraph, Masculine), "\n\n");
        t = Text.Replace(t, Command(line, Feminine), "\n");
        return Text.Replace(t, Command(lineBreak, Masculine), "\n");
    }

    static readonly (string Word, string Sign, string Determiners)[] PunctuationWords =
    {
        ("fragezeichen", "?", Neuter), ("ausrufezeichen", "!", Neuter), ("doppelpunkt", ":", Masculine), ("semikolon", ";", Neuter), ("strichpunkt", ";", Masculine),
        ("komma", ",", Neuter), ("punkt", ".", Masculine + "|um"), ("bindestrich", "-", Masculine), ("gedankenstrich", " –", Masculine),
        ("klammer auf", " (", Feminine), ("klammer zu", ")", Feminine),
        ("question mark", "?", EnglishDeterminers), ("exclamation mark", "!", EnglishDeterminers + "|an"), ("exclamation point", "!", EnglishDeterminers + "|an"),
        ("full stop", ".", EnglishDeterminers), ("period", ".", EnglishDeterminers), ("comma", ",", EnglishDeterminers), ("colon", ":", EnglishDeterminers),
        ("semicolon", ";", EnglishDeterminers), ("open paren", " (", EnglishDeterminers + "|an"), ("close paren", ")", EnglishDeterminers), ("dash", " –", EnglishDeterminers),
    };

    /// <summary>Komma und Punkt in Zahlen und Internet-Adressen: „3 Komma 5“ → „3,5“, „www Punkt orf Punkt at“ → „www.orf.at“.</summary>
    static string JoinNumbersAndAddresses(string text)
    {
        var t = Text.Replace(text, @"(?<=\d)[ \t]+komma[ \t]+(?=\d)", ",");
        t = Text.Replace(t, @"(?<=(?<![\p{L}\p{N}])www)[ \t]+punkt[ \t]+(?=[\p{L}\p{N}])", ".");
        return Text.Replace(t, @"(?<=[\p{L}\p{N}])[ \t]+punkt[ \t]+(?=(?:com|de|at|ch|net|org|eu|io|info)(?![\p{L}\p{N}]))", ".");
    }

    /// <summary>„Hallo Komma wie geht's Fragezeichen“ → „Hallo, wie geht's?“ (nur wenn eingeschaltet).</summary>
    public static string ApplySpokenPunctuation(string text)
    {
        var t = JoinNumbersAndAddresses(text);
        foreach (var (word, sign, determiners) in PunctuationWords)
        {
            var w = string.Join(@"\s+", word.Split(' ').Select(Regex.Escape));
            // Hat die Erkennung das Zeichen selbst schon gesetzt („Fragezeichen?“), nicht verdoppeln
            // („Klammer zu.“ – der Punkt beendet den Satz und bleibt)
            var tail = "(?:" + (sign == ")" ? "" : "[,.]|") + Regex.Escape(sign.Trim()) + ")?" + (sign == "-" ? @"[ \t]*" : "");
            t = Text.Replace(t, @"[ \t]*[,.]?[ \t]*(?<![\p{L}])" + NotAfter(determiners) + w + @"(?![\p{L}])" + tail, Text.EscapeReplacement(sign));
        }
        return FixSpacing(t);
    }

    // ───────────────────────── Selbstkorrekturen

    /// <summary>Längere Marker zuerst, damit „sorry, ich meine“ nicht als „ich meine“ mit Rest „sorry“ gelesen wird.
    /// Bewusst ohne „korrigiere“: „Lies den Text, korrigiere Fehler“ ist eine Bitte, keine Selbstkorrektur.</summary>
    static readonly string[] CorrectionMarkers =
    {
        "sorry, ich meine", "nein, ich meine", "nein ich meine", "sorry, i meant", "nein, warte", "nein warte", "besser gesagt",
        "no, i mean", "oder besser", "ich meinte", "ich meine", "ich mein", "korrektur", "pardon",
        "no, wait", "no wait", "or rather", "correction", "i meant", "i mean",
    };

    /// <summary>Nur als eigener Einwurf zwischen Satzzeichen – „Vergiss das Meeting nicht“ und „Don't forget that“ sind Inhalt.</summary>
    static readonly Regex Scratch = Text.Re(@"(?:^|(?<=[.!?,;:…\n–-]))[ \t]*(streich das|vergiss das|lösch das|scratch that|forget that|delete that)(?=[ \t]*(?:[.,;:!?…\n–-]|$))");

    public static string ApplySelfCorrections(string text)
    {
        var t = text;
        for (int i = 0; i < 8; i++)
        {
            var next = CorrectOnce(t);
            if (next == null) break;
            t = next;
        }
        return FixSpacing(t);
    }

    static bool IsSentenceEnd(char c) => c is '.' or '!' or '?' or '\n';

    /// <summary>Abkürzungen, die nie am Satzende stehen („Dr. Müller“, „z. B. morgen“) – Text bis vor den Punkt.</summary>
    static readonly Regex AbbreviationBeforeDot = Text.Re(@"(?<![\p{L}\p{N}])(?:z|z\. ?b|d|d\. ?h|u|dr|prof|nr|ca|bzw|evtl|ggf|inkl|bspw|vgl|mr|mrs|st)$");

    /// <summary>Abkürzungen, die auch am Satzende stehen können: nur vor einer Zahl, einem kleinen Wort oder einer Einheit mitten im Satz
    /// („max. 5“, „Hauptstr. 5“, „3 Mio. Euro“ – aber „3 Mio. Das ist viel“).</summary>
    static readonly Regex WeakAbbreviationBeforeDot = Text.Re(@"(?:(?<![\p{L}\p{N}])(?:mio|mrd|max|min|tel|std|abs)|str)$");
    static readonly HashSet<string> Units = new() { "euro", "dollar", "franken", "pfund", "menschen", "einwohner", "tonnen", "kilometer" };

    static readonly HashSet<string> Months = new()
    {
        "januar", "jänner", "februar", "märz", "april", "mai", "juni", "juli", "august", "september", "oktober", "november", "dezember",
    };

    /// <summary>Punkt mitten im Satz: „15.30 Uhr“, „am 3. Mai“, „Dr. Müller“.</summary>
    static bool IsInnerDot(string s, int i)
    {
        if (s[i] != '.') return false;
        bool afterDigit = i > 0 && char.IsDigit(s[i - 1]);
        if (afterDigit && i + 1 < s.Length && char.IsDigit(s[i + 1])) return true;
        int a = i + 1;
        while (a < s.Length && Text.IsHSpace(s[a])) a++;
        int b = a;
        while (b < s.Length && char.IsLetter(s[b])) b++;
        if (afterDigit) return a < b && (char.IsLower(s[a]) || Months.Contains(s[a..b].ToLowerInvariant()));
        if (a >= s.Length) return false;
        if (AbbreviationBeforeDot.IsMatch(s[..i])) return true;
        return (char.IsDigit(s[a]) || char.IsLower(s[a]) || Units.Contains(s[a..b].ToLowerInvariant())) && WeakAbbreviationBeforeDot.IsMatch(s[..i]);
    }

    /// <summary>Wo die Korrektur endet – Punkt und Komma in Zahlen („4,50“) und Abkürzungen („ca. 6“) zählen nicht.</summary>
    static int CorrectionEnd(string s)
    {
        for (int i = 0; i < s.Length; i++)
        {
            bool inNumber = i > 0 && i + 1 < s.Length && char.IsDigit(s[i - 1]) && char.IsDigit(s[i + 1]);
            if (s[i] is ';' || s[i] == ',' && !inNumber || IsSentenceEnd(s[i]) && !IsInnerDot(s, i)) return i;
        }
        return s.Length;
    }

    static int LastSentenceEnd(string s)
    {
        for (int i = s.Length - 1; i >= 0; i--) if (IsSentenceEnd(s[i]) && !IsInnerDot(s, i)) return i;
        return -1;
    }

    static bool IsNumber(string word) => word.Any(char.IsDigit) || NumberWords.Contains(TrimPunctuation(word.ToLowerInvariant()));

    static string? CorrectOnce(string text)
    {
        // 1) „streich das“
        if (Scratch.Match(text) is { Success: true } scratch)
        {
            int lo = scratch.Groups[1].Index, hi = lo + scratch.Groups[1].Length;
            var before = Text.TrimH(text[..lo]);
            var after = new string(text[hi..].SkipWhile(c => ".,;:!?…–- ".Contains(c)).ToArray());
            bool endsSentence = before.Length == 0 || IsSentenceEnd(before[^1]);
            if (!endsSentence)
            {
                // mitten im Satz: alles ab Satzanfang fällt weg
                int cut = LastSentenceEnd(before);
                before = cut >= 0 ? before[..(cut + 1)] : "";
            }
            else
            {
                // eigener Satz: vorherigen Satz entfernen
                // („…“, „?!“ und Zeilenumbrüche gehören noch zu ihm)
                var b = before.TrimEnd().TrimEnd('.', '!', '?', '…');
                int cut = LastSentenceEnd(b);
                before = cut >= 0 ? b[..(cut + 1)] : "";
            }
            // Der gestrichene Satz stand in einer eigenen Zeile: keine Leerzeile zurücklassen
            if (before.Length == 0 || before[^1] == '\n') after = after.TrimStart();
            return Text.TrimH(before + " " + CapitalizeFirst(after));
        }
        // 2) „…, ich meine …“
        foreach (var marker in CorrectionMarkers)
        {
            var body = string.Join(@"\s+", marker.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(Regex.Escape));
            var match = Text.Re(@",\s*" + body + @"(?![\p{L}])\s*,?\s*").Match(text);
            if (!match.Success) continue;
            var left = text[..match.Index];
            var right = text[(match.Index + match.Length)..];
            var correction = Text.TrimH(right[..CorrectionEnd(right)]);
            var corrWords = correction.Split(' ', StringSplitOptions.RemoveEmptyEntries);
            if (corrWords.Length == 0) continue;
            var first = TrimPunctuation(corrWords[0].ToLowerInvariant());
            if (first.Length == 0) continue;
            int sentenceStart = LastSentenceEnd(left) + 1;
            var head = left[..sentenceStart];
            var sentence = left[sentenceStart..];
            var words = sentence.Split(' ', StringSplitOptions.RemoveEmptyEntries).ToList();
            if (words.Count == 0) continue;
            // Anker: gleiches Anfangswort in den letzten 6 Wörtern („um 3, ich meine um 4“)
            int? cutAt = null;
            for (int i = words.Count - 1; i >= Math.Max(0, words.Count - 6); i--)
            {
                if (TrimPunctuation(words[i].ToLowerInvariant()) == first) { cutAt = i; break; }
            }
            if (cutAt is int anchor && !Restates(words, anchor, corrWords, first)) cutAt = null;
            // Einzelnes Wort ersetzt das letzte, wenn es dessen Art hat
            else if (cutAt == null && corrWords.Length == 1 && words.Count >= 2 && SameKind(words[^1], corrWords[0])) cutAt = words.Count - 1;
            // Nicht sicher, was korrigiert wird: Text unverändert lassen
            if (cutAt is not int c) continue;
            words.RemoveRange(c, words.Count - c);
            var sep = head.Length == 0 || head.EndsWith('\n') ? "" : " ";
            var kept = Text.TrimH(head + sep + string.Join(' ', words));
            return Text.TrimH(kept.Length == 0 ? right : kept + " " + right);
        }
        return null;
    }

    static readonly HashSet<string> GermanArticlesAndPronouns = new()
    {
        "der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "eines", "dieser", "diese", "dieses", "diesen", "diesem",
        "ich", "du", "er", "sie", "es", "wir", "ihr", "man", "mich", "dich", "ihn", "uns", "euch", "mir", "dir", "ihm", "ihnen", "und", "aber", "ist", "sind", "war",
    };
    static readonly HashSet<string> EnglishArticlesAndPronouns = new() { "the", "a", "an", "my", "your", "our", "this", "that", "i", "you", "he", "she", "it", "we", "they", "and", "but", "is", "are", "was" };

    /// <summary>Sagt die Korrektur wirklich dasselbe Satzstück noch einmal? „das“, „ich“ & Co. kommen in jedem Satz vor: „Das Essen war gut,
    /// ich meine das Dessert war schlecht“ ist keine Korrektur. Im Zweifel bleibt der Text, wie er gesagt wurde.</summary>
    static bool Restates(List<string> words, int anchor, string[] correction, string first)
    {
        // Auch das nächste Wort gleich („wir treffen uns morgen, ich meine wir treffen uns übermorgen“): eindeutig
        if (correction.Length > 1 && anchor + 1 < words.Count && Bare(words[anchor + 1]) == Bare(correction[1])) return true;
        // Deutlich länger als das ersetzte Stück: eher ein neuer Gedanke
        if (correction.Length > words.Count - anchor + 3) return false;
        // Artikel + Hauptwort („das Rad, ich meine das Auto“) – deutsche Hauptwörter sind groß
        if (GermanArticlesAndPronouns.Contains(first)) return correction.Length is >= 2 and <= 4 && char.IsUpper(TrimPunctuation(correction[^1]).FirstOrDefault());
        return !EnglishArticlesAndPronouns.Contains(first) || correction.Length is 2 or 3;
    }

    static string Bare(string word) => TrimPunctuation(word.ToLowerInvariant());

    /// <summary>Wörter, die nichts ersetzen („Ich weiß nicht, ich meine ja …“) und nicht ersetzt werden.</summary>
    static readonly HashSet<string> NeverSwapped = new()
    {
        "nicht", "nichts", "kein", "keine", "keinen", "nie", "niemals", "ja", "nein", "doch", "halt", "eben", "okay", "ok", "klar", "also", "nur", "schon",
        "wirklich", "echt", "eigentlich", "aber", "und", "oder", "auch", "not", "never", "yes", "no", "yeah", "really", "well", "but", "and",
    };

    /// <summary>Kann das eine Wort das andere ersetzen? Zahl für Zahl („5 Stühle, ich meine 6“ ergäbe sonst „5 6“), großes Wort für großes,
    /// kleines für kleines („Paul gesehen, ich meine Peter“ ergäbe sonst „Paul Peter“).</summary>
    static bool SameKind(string old, string replacement)
    {
        string a = TrimPunctuation(old), b = TrimPunctuation(replacement);
        if (a.Length == 0 || b.Length == 0) return false;
        if (IsNumber(a) || IsNumber(b)) return IsNumber(a) && IsNumber(b);
        return char.IsUpper(a[0]) == char.IsUpper(b[0]) && !NeverSwapped.Contains(a.ToLowerInvariant()) && !NeverSwapped.Contains(b.ToLowerInvariant());
    }

    static string TrimPunctuation(string s)
    {
        int a = 0, b = s.Length;
        while (a < b && char.IsPunctuation(s[a])) a++;
        while (b > a && char.IsPunctuation(s[b - 1])) b--;
        return s[a..b];
    }

    // ───────────────────────── Aufzählungen

    static readonly string[][] Ordinals =
    {
        new[] { "erstens", "first", "firstly" }, new[] { "zweitens", "second", "secondly" }, new[] { "drittens", "third", "thirdly" },
        new[] { "viertens", "fourth", "fourthly" }, new[] { "fünftens", "fifth", "fifthly" }, new[] { "sechstens", "sixth" }, new[] { "siebtens", "seventh" },
    };

    static readonly HashSet<string> OrdinalDeterminers = new()
    {
        "the", "a", "an", "my", "your", "our", "his", "her", "their", "its", "this", "that", "every", "each", "one", "for", "at", "in", "on", "came", "comes", "come",
    };

    /// <summary>Das Wort direkt vor <paramref name="index"/> (klein), "" wenn dort keins steht.</summary>
    static string WordBefore(string text, int index)
    {
        int end = index;
        while (end > 0 && Text.IsHSpace(text[end - 1])) end--;
        int start = end;
        while (start > 0 && char.IsLetter(text[start - 1])) start--;
        return text[start..end].ToLowerInvariant();
    }

    static readonly HashSet<string> AmbiguousOrdinals = new() { "first", "second", "third", "fourth", "fifth", "sixth", "seventh" };

    /// <summary>„Ich brauche erstens Milch zweitens Brot drittens Eier“ → nummerierte Liste.</summary>
    public static string FormatLists(string text)
    {
        var all = string.Join("|", Ordinals.SelectMany(o => o));
        var matches = Text.Re(@"(?<![\p{L}])(" + all + @")(?:\s+of\s+all)?(?![\p{L}])[,:]?").Matches(text);
        if (matches.Count < 2) return text;
        var ranks = new List<int>();
        foreach (Match m in matches)
        {
            var w = m.Groups[1].Value.ToLowerInvariant();
            int rank = Array.FindIndex(Ordinals, o => o.Contains(w));
            if (rank < 0) return text;
            // „first“, „second“ … sind auch normale Wörter („the first time“, „I came first“): die Aufzählung muss am
            // Satz-/Teilsatzanfang beginnen, und kein Glied darf hinter einem Artikel stehen
            if (AmbiguousOrdinals.Contains(w))
            {
                int at = m.Groups[1].Index;
                if (ranks.Count == 0 ? !AtClauseStart(text, at) : OrdinalDeterminers.Contains(WordBefore(text, at))) return text;
            }
            ranks.Add(rank);
        }
        if (!ranks.SequenceEqual(Enumerable.Range(0, ranks.Count))) return text;
        var intro = Text.TrimH(text[..matches[0].Index]);
        while (intro.Length > 0 && ",;".Contains(intro[^1])) intro = intro[..^1];
        var items = new List<string>();
        for (int i = 0; i < matches.Count; i++)
        {
            int start = matches[i].Index + matches[i].Length;
            int end = i + 1 < matches.Count ? matches[i + 1].Index : text.Length;
            var item = text[start..end].Trim();
            while (item.Length > 0 && ",;.".Contains(item[^1])) item = item[..^1];
            item = Text.TrimH(item);
            foreach (var conj in new[] { " und", " and", " sowie", " oder", " or", " plus" })
                if (item.ToLowerInvariant().EndsWith(conj)) item = Text.TrimH(item[..^conj.Length]);
            while (item.Length > 0 && ",;.".Contains(item[^1])) item = item[..^1];
            if (item.Length == 0) return text;
            items.Add(CapitalizeFirst(item));
        }
        var list = string.Join("\n", items.Select((it, i) => $"{i + 1}. {it}"));
        if (intro.Length == 0) return list;
        if (intro[^1] == '\n') return intro + list;
        if (!":?!".Contains(intro[^1])) intro = intro.Trim('.') + ":";
        return intro + "\n" + list;
    }

    // ───────────────────────── Leerzeichen, Großschreibung, Satzende

    public static string CollapseSpaces(string s) => Text.Replace(s, @"[ \t ]{2,}", " ");

    public static string FixSpacing(string s)
    {
        var t = CollapseSpaces(s);
        t = Text.Replace(t, @"[ \t]+([,;:!?…)\]]|\.(?![\p{L}\p{N}]))", "$1");   // kein Leerzeichen vor Satzzeichen (aber „mit .NET“)
        t = Text.Replace(t, @"([(\[])[ \t]+", "$1");          // keins nach öffnender Klammer
        t = Text.Replace(t, @",\s*,", ",");                   // doppelte Kommas
        // Leerzeichen nach Komma/Semikolon und nach !/? vor neuem Satz – aber nicht mitten in einem Link
        t = Regex.Replace(t, @"\S*://\S*|[,;](?=\p{L})|[!?](?=\p{Lu})", m => m.Length > 1 ? m.Value : m.Value + " ");
        t = Text.Replace(t, @"[ \t]*\n[ \t]*", "\n");         // Zeilen sauber
        t = Text.Replace(t, @"\n{3,}", "\n\n");
        t = Text.Replace(t, @"^[ \t,;]+", "");                 // kein Komma am Anfang
        return Text.TrimH(t);
    }

    static readonly HashSet<string> Abbreviations = new()
    {
        "z", "b", "bzw", "usw", "ca", "d", "h", "u", "a", "evtl", "ggf", "inkl", "nr", "dr", "etc", "e.g", "i.e",
        "vs", "mr", "mrs", "ms", "st", "bspw", "vgl", "sog", "zb", "prof", "mio", "mrd", "jh", "abs", "s",
        "z.b", "d.h", "u.a", "o.ä", "z.t", "v.a", "i.d.r", "u.u", "s.o", "s.u", "exkl", "zzgl", "bzgl", "uvm", "usf", "tel", "str",
        "jan", "feb", "apr", "aug", "sept", "okt", "nov", "dez",
    };

    /// <summary>Großbuchstabe am Textanfang, nach Zeilenumbruch und nach .!? (außer Abkürzungen und Ordnungszahlen).</summary>
    public static string CapitalizeSentences(string s)
    {
        var chars = s.ToCharArray();
        bool capNext = true;
        for (int i = 0; i < chars.Length; i++)
        {
            char c = chars[i];
            if (capNext && char.IsLetter(c))
            {
                if (!KeepsLowerStart(s, i)) chars[i] = char.ToUpperInvariant(c);
                capNext = false;
            }
            else if (c == '\n')
            {
                capNext = true;
            }
            else if (c is '.' or '!' or '?')
            {
                bool nextIsSpace = i + 1 < chars.Length && (chars[i + 1] == ' ' || chars[i + 1] == '\n');
                if (nextIsSpace)
                {
                    if (c == '.')
                    {
                        int j = i - 1;
                        var token = new StringBuilder();
                        while (j >= 0 && (char.IsLetter(chars[j]) || char.IsDigit(chars[j]) || chars[j] == '.')) { token.Insert(0, chars[j]); j--; }
                        var t = token.ToString().ToLowerInvariant();
                        bool isAbbrev = Abbreviations.Contains(t) || (t.Length == 1 && char.IsLetter(t[0]));
                        bool isOrdinal = t.Length > 0 && t.All(char.IsDigit);
                        capNext = !(isAbbrev || isOrdinal);
                    }
                    else
                    {
                        capNext = true;
                    }
                }
            }
            else if (!char.IsWhiteSpace(c) && !"\"„“'(«»".Contains(c))
            {
                capNext = false;
            }
        }
        return new string(chars);
    }

    /// <summary>Wörter mit eigener Schreibweise: „iPhone“, „eBay“, „.env“, E-Mail-Adressen und Links.</summary>
    static bool KeepsLowerStart(string s, int i)
    {
        if (i > 0 && s[i - 1] == '.' && (i == 1 || char.IsWhiteSpace(s[i - 2]))) return true;
        int e = i;
        while (e < s.Length && char.IsLetter(s[e])) e++;
        if (char.IsLower(s[i]) && s[i..e].Any(char.IsUpper)) return true;
        while (e < s.Length && !char.IsWhiteSpace(s[e])) e++;
        var word = s[i..e];
        return word.Contains('@') || word.Contains("://") || word.StartsWith("www.");
    }

    public static string CapitalizeFirst(string s) =>
        s.Length == 0 || KeepsLowerStart(s, 0) ? s : char.ToUpperInvariant(s[0]) + s[1..];

    /// <summary>Satzende ergänzen, wenn es wie ein Satz aussieht (mind. 3 Wörter, endet mit Buchstabe/Zahl).</summary>
    public static string EnsureFinalPunctuation(string s)
    {
        var t = s.Trim();
        if (t.Length == 0 || !char.IsLetterOrDigit(t[^1])) return t;
        var lines = t.Split('\n', StringSplitOptions.RemoveEmptyEntries);
        var lastLine = lines.Length > 0 ? lines[^1] : t;
        if (Regex.IsMatch(lastLine, @"^\s*(\d+[.)]|[-•*])\s")) return t;
        return Text.Words(lastLine).Length >= 3 ? t + "." : t;
    }

    /// <summary>Lockerer Stil: Punkt am Ende einer kurzen Nachricht weg (Frage-/Ausrufezeichen bleiben).</summary>
    public static string DropFinalPeriod(string s)
    {
        var t = s.Trim();
        if (t.EndsWith('.') && !t.EndsWith("..") && !t.Contains('\n'))
        {
            int sentences = t.Split(new[] { '.', '!', '?' }, StringSplitOptions.RemoveEmptyEntries).Length;
            if (sentences <= 2) t = t[..^1];
        }
        return t;
    }
}
