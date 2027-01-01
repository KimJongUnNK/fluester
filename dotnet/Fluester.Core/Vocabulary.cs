using System.Text;
using System.Text.RegularExpressions;

namespace Fluester.Core;

/// <summary>Ein Wort im persönlichen Wörterbuch: richtige Schreibweise plus Varianten, wie die Erkennung es oft verhört.</summary>
public sealed class DictionaryEntry
{
    public Guid Id { get; set; } = Guid.NewGuid();
    /// <summary>So soll es geschrieben werden, z. B. „Voltage Events“.</summary>
    public string Term { get; set; } = "";
    /// <summary>So kommt es aus der Erkennung, z. B. „voltage event's“.</summary>
    public List<string> SoundsLike { get; set; } = new();

    public DictionaryEntry() { }
    public DictionaryEntry(string term, params string[] soundsLike) { Term = term; SoundsLike = soundsLike.ToList(); }
}

/// <summary>Textbaustein: gesprochenes Stichwort wird zu einem längeren Text.</summary>
public sealed class Snippet
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public string Trigger { get; set; } = "";
    public string Text { get; set; } = "";

    public Snippet() { }
    public Snippet(string trigger, string text) { Trigger = trigger; Text = text; }
}

public static class Vocabulary
{
    /// <summary>Wörter, die der Erkennung als Kontext mitgegeben werden (Namen, Fachbegriffe).</summary>
    public static List<string> Hints(IEnumerable<DictionaryEntry> entries, IEnumerable<Snippet>? snippets = null, int limit = 80)
    {
        var seen = new HashSet<string>();
        var output = new List<string>();
        foreach (var t in entries.Select(e => e.Term).Concat((snippets ?? Enumerable.Empty<Snippet>()).Select(s => s.Trigger)))
        {
            var s = (t ?? "").Trim();
            if (s.Length == 0 || !seen.Add(s.ToLowerInvariant())) continue;
            output.Add(s);
            if (output.Count >= limit) break;
        }
        return output;
    }

    /// <summary>Ersetzt Varianten und falsche Groß-/Kleinschreibung durch die Wörterbuch-Schreibweise. Längste Varianten zuerst.</summary>
    public static string ApplyDictionary(string text, IEnumerable<DictionaryEntry> entries)
    {
        var pairs = new List<(string From, string To)>();
        foreach (var e in entries)
        {
            var term = (e.Term ?? "").Trim();
            if (term.Length == 0) continue;
            pairs.Add((term, term));
            foreach (var v in e.SoundsLike ?? new())
            {
                var s = (v ?? "").Trim();
                if (s.Length > 0) pairs.Add((s, term));
            }
        }
        return ReplaceAll(text, pairs);
    }

    /// <summary>Für den Vergleich mit Stichworten: klein, ohne Satzzeichen, einfache Leerzeichen.</summary>
    public static string Normalize(string s)
    {
        var sb = new StringBuilder();
        bool lastSpace = true;
        foreach (var ch in s.ToLowerInvariant())
        {
            if (char.IsLetterOrDigit(ch)) { sb.Append(ch); lastSpace = false; }
            else if (!lastSpace) { sb.Append(' '); lastSpace = true; }
        }
        return Text.TrimH(sb.ToString());
    }

    /// <summary>Ganze Aussage ist ein Stichwort → nur der Baustein. Sonst Stichwort im Satz ersetzen.</summary>
    public static (string Text, bool MatchedWhole) ExpandSnippets(string text, IEnumerable<Snippet> snippets) => ExpandSnippets(text, snippets, null);

    /// <param name="inserted">Gesetzt: Im Satz kommt statt des Bausteins ein Platzhalter-Zeichen in den Text, und hier steht, wofür. So ändern die
    /// Textregeln nichts an Links, Code und Einrückungen – <see cref="FillIn"/> setzt den Inhalt am Ende ein.</param>
    public static (string Text, bool MatchedWhole) ExpandSnippets(string text, IEnumerable<Snippet> snippets, Dictionary<char, string>? inserted)
    {
        var valid = snippets.Where(s => Normalize(s.Trigger).Length > 0).ToList();
        if (valid.Count == 0) return (text, false);
        var norm = Normalize(text);
        var stripped = norm;
        foreach (var f in new[] { "snippet ", "baustein ", "füge ", "einfügen ", "insert ", "paste " })
            if (stripped.StartsWith(f)) stripped = stripped[f.Length..];
        foreach (var suffix in new[] { " ein", " einfügen", " please", " bitte" })
            if (stripped.EndsWith(suffix)) stripped = stripped[..^suffix.Length];
        var whole = valid.FirstOrDefault(s => Normalize(s.Trigger) == norm || Normalize(s.Trigger) == stripped);
        if (whole != null) return (whole.Text, true);
        // Buchstaben einer Schrift, die hier niemand diktiert – für die Regeln ein normales Wort
        const char firstPlaceholder = '\uA015', lastPlaceholder = '\uA48C';
        bool usable = inserted != null && !text.Any(c => c is >= firstPlaceholder and <= lastPlaceholder);
        return (ReplaceAll(text, valid.Select(s => (s.Trigger, s.Text)), hyphenated: false, to =>
        {
            if (!usable || inserted!.Count > lastPlaceholder - firstPlaceholder) return to;
            char c = (char)(firstPlaceholder + inserted.Count);
            inserted[c] = to;
            return c.ToString();
        }), false);
    }

    /// <summary>Platzhalter aus <see cref="ExpandSnippets(string, IEnumerable{Snippet}, Dictionary{char, string}?)"/> durch den Baustein ersetzen.</summary>
    public static string FillIn(string text, Dictionary<char, string> inserted)
    {
        if (inserted.Count == 0) return text;
        // Den Schlusspunkt haben die Regeln ergänzt; endet der Baustein schon mit einem Zeichen („Liebe Grüße!“, ein Link mit „/“), wäre er zu viel
        if (text.Length >= 2 && text[^1] == '.' && inserted.TryGetValue(text[^2], out var last) && last.Length > 0 && !char.IsLetterOrDigit(last[^1]))
            text = text[..^1];
        var sb = new StringBuilder();
        foreach (var c in text) if (inserted.TryGetValue(c, out var s)) sb.Append(s); else sb.Append(c);
        return sb.ToString();
    }

    /// <summary>Alle Ersetzungen in einem Durchgang, längste zuerst – nacheinander würde schon Eingesetztes noch einmal
    /// ersetzt (Stichwort „Mail“ im Text des Bausteins „Signatur“).</summary>
    /// <param name="hyphenated">false: nicht in zusammengesetzten Wörtern („Mail“ in „E-Mail“).</param>
    static string ReplaceAll(string text, IEnumerable<(string From, string To)> pairs, bool hyphenated = true, Func<string, string>? put = null)
    {
        string before = @"(?<![\p{L}\p{N}]" + (hyphenated ? "" : @"|[\p{L}\p{N}]-") + ")", behind = @"(?![\p{L}\p{N}]" + (hyphenated ? "" : @"|-[\p{L}\p{N}]") + ")";
        // Gleich lang: echte Korrektur vor „nur Groß-/Kleinschreibung richten“
        var list = pairs.Where(p => Text.Words(p.From).Length > 0).OrderByDescending(p => p.From.Length).ThenBy(p => p.From == p.To).ToList();
        if (list.Count == 0) return text;
        var alternatives = list.Select(p => "(" + string.Join(@"\s+", Text.Words(p.From).Select(Regex.Escape)) + ")");
        return Text.Re(before + "(?:" + string.Join("|", alternatives) + ")" + behind).Replace(text, m =>
        {
            int i = 0;
            while (!m.Groups[i + 1].Success) i++;
            return put?.Invoke(list[i].To) ?? list[i].To;
        });
    }

    /// <summary>Ersetzt <paramref name="find"/> als ganzes Wort bzw. ganze Wortfolge (Groß/klein egal).</summary>
    public static string ReplaceWholeWords(string text, string find, string replacement)
    {
        var words = Text.Words(find).Select(Regex.Escape).ToArray();
        if (words.Length == 0) return text;
        var pattern = @"(?<![\p{L}\p{N}])" + string.Join(@"\s+", words) + @"(?![\p{L}\p{N}])";
        return Text.Replace(text, pattern, Text.EscapeReplacement(replacement));
    }
}
