using System.Text.Json;
using Fluester.Core;

namespace Fluester.Engine;

/// <summary>Wo Flüster seine Dateien ablegt.
/// Windows: %APPDATA%\Fluester (Einstellungen, Verlauf) und %LOCALAPPDATA%\Fluester\models.
/// Linux: ~/.config/fluester und ~/.local/share/fluester/models (XDG). FLUESTER_HOME überschreibt beides (Tests).</summary>
public static class Paths
{
    static string Ensure(string dir) { Directory.CreateDirectory(dir); return dir; }

    static string? Override => Environment.GetEnvironmentVariable("FLUESTER_HOME") is { Length: > 0 } h ? h : null;

    public static string Config => Ensure(Override ?? (OperatingSystem.IsWindows()
        ? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Fluester")
        : Path.Combine(Environment.GetEnvironmentVariable("XDG_CONFIG_HOME") is { Length: > 0 } x ? x
            : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".config"), "fluester")));

    public static string Data => Ensure(Override ?? (OperatingSystem.IsWindows()
        ? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Fluester")
        : Path.Combine(Environment.GetEnvironmentVariable("XDG_DATA_HOME") is { Length: > 0 } x ? x
            : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".local", "share"), "fluester")));

    public static string Models => Ensure(Path.Combine(Data, "models"));
    public static string SettingsFile => Path.Combine(Config, "settings.json");
    public static string HistoryFile => Path.Combine(Data, "history.json");
    public static string LogFile => Path.Combine(Data, "fluester.log");
}

/// <summary>Kaputte Dateien beiseitelegen, bevor sie mit Standardwerten überschrieben werden – sonst wären Wörterbuch,
/// Textbausteine, Verlauf oder Schlüssel beim nächsten Speichern still weg.</summary>
public static class Broken
{
    /// <summary>Kopie „datei.kaputt-JJJJMMTT-hhmmss“ anlegen. Liefert den Pfad oder null.</summary>
    public static string? Keep(string file, string why)
    {
        try
        {
            if (!File.Exists(file)) return null;
            var copy = $"{file}.kaputt-{DateTime.Now:yyyyMMdd-HHmmss}";
            File.Copy(file, copy, overwrite: true);
            Log.Write($"{Path.GetFileName(file)} nicht lesbar ({why}) – gesichert als {Path.GetFileName(copy)}, weiter mit Standardwerten");
            return copy;
        }
        catch (Exception e)
        {
            Log.Write($"{Path.GetFileName(file)} nicht lesbar ({why}), Sichern fehlgeschlagen: {e.Message}");
            return null;
        }
    }
}

/// <summary>Einfaches Protokoll (für Fehlersuche, max. ~1 MB).</summary>
public static class Log
{
    static readonly object Gate = new();

    public static void Write(string message)
    {
        try
        {
            lock (Gate)
            {
                var f = Paths.LogFile;
                if (File.Exists(f) && new FileInfo(f).Length > 1_000_000) File.Delete(f);
                File.AppendAllText(f, $"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {message}{Environment.NewLine}");
            }
        }
        catch { /* Protokoll darf nie stören */ }
    }
}

/// <summary>Einstellungen laden/speichern. Schreibt atomar (erst Temp-Datei, dann umbenennen).</summary>
public sealed class SettingsStore
{
    readonly string file;
    readonly object gate = new();
    Settings current;

    public event Action<Settings>? Changed;

    public SettingsStore(string? file = null)
    {
        this.file = file ?? Paths.SettingsFile;
        current = Load(this.file);
        try { lastText = File.Exists(this.file) ? File.ReadAllText(this.file) : null; } catch { lastText = null; }
    }

    /// <summary>Datei lesen. Kaputt oder nicht lesbar: Standardwerte, die alte Datei wird vorher gesichert.</summary>
    static Settings Load(string file)
    {
        if (!File.Exists(file)) return new Settings();
        string json;
        try { json = File.ReadAllText(file); }
        catch (Exception e) { Broken.Keep(file, e.Message); return new Settings(); }
        if (Settings.TryFromJson(json, out var s)) return s;
        Broken.Keep(file, "kein gültiges JSON");
        return s;
    }

    /// <summary>Datei neu einlesen (z. B. nach Bearbeitung von Hand). Ist sie gerade kaputt (halb gespeichert, Tippfehler),
    /// bleibt es bei den aktuellen Einstellungen statt bei Standardwerten.</summary>
    public void Reload()
    {
        Settings snapshot;
        lock (gate)
        {
            if (!File.Exists(file)) current = new Settings();
            else
            {
                string json;
                try { json = File.ReadAllText(file); }
                catch (Exception e) { Log.Write("Einstellungen neu lesen: " + e.Message); return; }
                if (!Settings.TryFromJson(json, out var s)) { Log.Write("Einstellungen neu lesen: kein gültiges JSON – behalte die bisherigen"); return; }
                current = s;
                lastText = json;
            }
            snapshot = current.Clone();
        }
        Changed?.Invoke(snapshot);
    }

    /// <summary>Nur neu einlesen, wenn sich der Inhalt der Datei geändert hat (eigene Schreibvorgänge und doppelte
    /// Benachrichtigungen des Dateisystems lösen so nichts aus). true = übernommen.</summary>
    public bool ReloadIfChanged()
    {
        string? text;
        try { text = File.Exists(file) ? File.ReadAllText(file) : null; }
        catch (Exception e) { Log.Write("Einstellungen neu lesen: " + e.Message); return false; }
        Settings snapshot;
        lock (gate)
        {
            if (text == lastText) return false;
            if (text == null) current = new Settings();
            else if (Settings.TryFromJson(text, out var s)) current = s;
            else { Log.Write("Einstellungen neu lesen: kein gültiges JSON – behalte die bisherigen"); return false; }
            lastText = text;
            snapshot = current.Clone();
        }
        Changed?.Invoke(snapshot);
        return true;
    }

    /// <summary>Zuletzt gelesener bzw. geschriebener Dateiinhalt (für <see cref="ReloadIfChanged"/>).</summary>
    string? lastText;

    public string FilePath => file;

    /// <summary>Eine Kopie der aktuellen Einstellungen (Änderungen über <see cref="Update"/>).</summary>
    public Settings Current { get { lock (gate) return current.Clone(); } }

    public void Update(Action<Settings> change)
    {
        Settings snapshot;
        lock (gate)
        {
            // Hat jemand anderes (Oberfläche, Editor) die Datei gerade geändert und das ist noch nicht übernommen:
            // erst das einlesen, sonst würde diese Änderung die fremde überschreiben
            try
            {
                var onDisk = File.Exists(file) ? File.ReadAllText(file) : null;
                if (onDisk != null && onDisk != lastText)
                {
                    if (Settings.TryFromJson(onDisk, out var fresh)) { current = fresh; lastText = onDisk; }
                    // Von Hand bearbeitet mit Tippfehler: gleich wird überschrieben, also vorher sichern
                    else Broken.Keep(file, "kein gültiges JSON");
                }
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            var copy = current.Clone();
            change(copy);
            current = copy;
            snapshot = copy.Clone();
            var tmp = file + ".tmp";
            var json = current.ToJson();
            File.WriteAllText(tmp, json);
            File.Move(tmp, file, overwrite: true);
            lastText = json;
        }
        Changed?.Invoke(snapshot);
    }
}

/// <summary>Beobachtet settings.json und übernimmt Änderungen von außen (Oberfläche fluester-ui, Editor, CLI) sofort.
/// Dateisystem-Ereignisse plus Abfrage der Änderungszeit alle 1 s als Netz (FileSystemWatcher verpasst auf manchen
/// Dateisystemen Ereignisse). Mehrere Ereignisse kurz hintereinander werden zu einem Neueinlesen zusammengefasst.</summary>
public sealed class SettingsFileWatcher : IDisposable
{
    readonly SettingsStore store;
    readonly Action<Action> post;
    readonly Action? afterReload;
    readonly FileSystemWatcher? fsw;
    readonly Timer debounce, poll;
    DateTime lastWrite;
    int disposed;

    /// <param name="post">Führt das Neueinlesen auf dem richtigen Thread aus (UI-Thread bzw. Warteschlange des Dienstes).</param>
    /// <param name="afterReload">Nach einer echten Änderung (z. B. Modell vorladen).</param>
    public SettingsFileWatcher(SettingsStore store, Action<Action> post, Action? afterReload = null)
    {
        this.store = store;
        this.post = post;
        this.afterReload = afterReload;
        debounce = new Timer(_ => Fire(), null, Timeout.Infinite, Timeout.Infinite);
        lastWrite = WriteTime();
        poll = new Timer(_ => { var t = WriteTime(); if (t != lastWrite) { lastWrite = t; Schedule(); } }, null, 1000, 1000);
        var dir = Path.GetDirectoryName(Path.GetFullPath(store.FilePath))!;
        var name = Path.GetFileName(store.FilePath);
        try
        {
            // Alle Arten zu speichern: direkt (Editor), neu angelegt, oder per Umbenennen (atomares Speichern)
            fsw = new FileSystemWatcher(dir) { NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.FileName | NotifyFilters.Size };
            void On(string? n) { if (string.Equals(n, name, StringComparison.OrdinalIgnoreCase)) Schedule(); }
            fsw.Changed += (_, e) => On(e.Name);
            fsw.Created += (_, e) => On(e.Name);
            fsw.Renamed += (_, e) => On(e.Name);
            fsw.EnableRaisingEvents = true;
        }
        catch (Exception e) { Log.Write("Einstellungen beobachten: " + e.Message); }
    }

    DateTime WriteTime()
    {
        try { return File.Exists(store.FilePath) ? File.GetLastWriteTimeUtc(store.FilePath) : default; }
        catch { return default; }
    }

    void Schedule()
    {
        if (Volatile.Read(ref disposed) != 0) return;
        try { debounce.Change(150, Timeout.Infinite); } catch (ObjectDisposedException) { }
    }

    void Fire()
    {
        if (Volatile.Read(ref disposed) != 0) return;
        lastWrite = WriteTime();
        post(() =>
        {
            try { if (store.ReloadIfChanged()) afterReload?.Invoke(); }
            catch (Exception e) { Log.Write("Einstellungen übernehmen: " + e.Message); }
        });
    }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref disposed, 1) != 0) return;
        fsw?.Dispose();
        debounce.Dispose();
        poll.Dispose();
    }
}

/// <summary>Verlauf der Diktate (lokal, max. 2000 Einträge).</summary>
public sealed class HistoryStore
{
    readonly string file;
    readonly object gate = new();
    List<HistoryItem> items = new();
    /// <summary>Stand der Datei beim letzten Lesen/Schreiben. Die Oberfläche löscht Einträge direkt in der Datei.</summary>
    (DateTime Time, long Size)? stamp;
    /// <summary>false: Datei beim Start gesperrt – <see cref="items"/> enthält nur neue, noch nicht gespeicherte Einträge.</summary>
    bool loaded;
    static readonly JsonSerializerOptions Json = new() { PropertyNamingPolicy = JsonNamingPolicy.CamelCase };

    public event Action? Changed;

    public HistoryStore(string? file = null)
    {
        this.file = file ?? Paths.HistoryFile;
        Refresh();
        if (!loaded) Log.Write("Verlauf gerade gesperrt – wird später gelesen");
    }

    (DateTime, long)? Stamp() => new FileInfo(file) is { Exists: true } f ? (f.LastWriteTimeUtc, f.Length) : null;

    /// <summary>Datei neu lesen, wenn sie sich geändert hat – sonst brächte das nächste Speichern Einträge zurück,
    /// die in der Oberfläche gelöscht wurden.</summary>
    void Refresh()
    {
        try
        {
            var now = Stamp();
            if (loaded && now == stamp) return;
            var read = now == null ? new() : JsonSerializer.Deserialize<List<HistoryItem>>(File.ReadAllText(file), Json) ?? new();
            read.RemoveAll(i => i == null);
            items = loaded ? read : items.Concat(read).ToList();
            stamp = now;
            loaded = true;
        }
        // Kurz gesperrt (Virenscanner, Sicherung): beim nächsten Mal wieder versuchen, nicht mit leerem Verlauf überschreiben
        catch (IOException) { }
        catch (Exception e) when (e is JsonException or UnauthorizedAccessException)
        {
            Broken.Keep(file, e.Message);
            stamp = Stamp();
            loaded = true;
        }
    }

    /// <summary>Neueste zuerst.</summary>
    public IReadOnlyList<HistoryItem> Items { get { lock (gate) { Refresh(); return items.ToList(); } } }

    public HistoryItem? Last { get { lock (gate) { Refresh(); return items.FirstOrDefault(i => !i.IsCommand) ?? items.FirstOrDefault(); } } }

    public StatsSummary Summary => Stats.Summary(Items);

    public void Add(HistoryItem item)
    {
        lock (gate)
        {
            Refresh();
            items.Insert(0, item);
            if (items.Count > 2000) items.RemoveRange(2000, items.Count - 2000);
            Save();
        }
        Changed?.Invoke();
    }

    public void Remove(Guid id)
    {
        lock (gate) { Refresh(); items.RemoveAll(i => i.Id == id); Save(); }
        Changed?.Invoke();
    }

    public void Clear()
    {
        lock (gate) { items.Clear(); loaded = true; Save(); }
        Changed?.Invoke();
    }

    void Save()
    {
        if (!loaded) return;
        var tmp = file + ".tmp";
        File.WriteAllText(tmp, JsonSerializer.Serialize(items, Json));
        File.Move(tmp, file, overwrite: true);
        stamp = Stamp();
    }
}

/// <summary>API-Schlüssel je Anbieter. Windows: DPAPI-verschlüsselt; Linux: Datei nur für den Nutzer lesbar.
/// Umgebungsvariablen (FLUESTER_KEY_GROQ, FLUESTER_KEY_OPENAI …) haben Vorrang.</summary>
public interface ISecretStore
{
    string? Get(string providerId);
    void Set(string providerId, string? key);
}

public static class Secrets
{
    public static string? FromEnvironment(string providerId) =>
        Environment.GetEnvironmentVariable("FLUESTER_KEY_" + providerId.ToUpperInvariant()) is { Length: > 0 } k ? k
        : providerId == "groq" ? NonEmpty(Environment.GetEnvironmentVariable("GROQ_API_KEY"))
        : providerId == "openai" ? NonEmpty(Environment.GetEnvironmentVariable("OPENAI_API_KEY"))
        : null;

    static string? NonEmpty(string? s) => string.IsNullOrWhiteSpace(s) ? null : s;
}

/// <summary>Schlüssel als JSON-Datei mit Rechten 600 (Linux) – Basis, die Windows mit DPAPI überschreibt.</summary>
public class FileSecretStore : ISecretStore
{
    protected readonly string File;
    readonly object gate = new();

    public FileSecretStore(string? file = null) => File = file ?? Path.Combine(Paths.Config, "keys.json");

    protected virtual byte[] Protect(byte[] data) => data;
    protected virtual byte[] Unprotect(byte[] data) => data;

    Dictionary<string, string> Load() => Load(out _);

    Dictionary<string, string> Load(out bool broken)
    {
        broken = false;
        try
        {
            if (!System.IO.File.Exists(File)) return new();
            var raw = Unprotect(System.IO.File.ReadAllBytes(File));
            return JsonSerializer.Deserialize<Dictionary<string, string>>(raw) ?? new();
        }
        catch
        {
            broken = true;
            return new();
        }
    }

    public string? Get(string providerId)
    {
        var env = Secrets.FromEnvironment(providerId);
        if (env != null) return env;
        lock (gate) return Load().TryGetValue(providerId, out var k) && k.Length > 0 ? k : null;
    }

    public void Set(string providerId, string? key)
    {
        lock (gate)
        {
            var all = Load(out bool broken);
            // Nicht lesbar (z. B. anderes Windows-Konto): die übrigen Schlüssel nicht still überschreiben
            if (broken) Broken.Keep(File, "Schlüsseldatei nicht lesbar");
            if (string.IsNullOrWhiteSpace(key)) all.Remove(providerId); else all[providerId] = key.Trim();
            var bytes = Protect(JsonSerializer.SerializeToUtf8Bytes(all));
            var tmp = File + ".tmp";
            if (OperatingSystem.IsWindows()) System.IO.File.WriteAllBytes(tmp, bytes);
            else
            {
                // Von Anfang an nur für den Nutzer lesbar – nicht erst anlegen und danach die Rechte ändern
                System.IO.File.Delete(tmp);
                using (var fs = new FileStream(tmp, new FileStreamOptions
                       {
                           Mode = FileMode.CreateNew, Access = FileAccess.Write,
                           UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite,
                       }))
                    fs.Write(bytes);
                System.IO.File.SetUnixFileMode(tmp, UnixFileMode.UserRead | UnixFileMode.UserWrite);
            }
            System.IO.File.Move(tmp, File, overwrite: true);
        }
    }
}
