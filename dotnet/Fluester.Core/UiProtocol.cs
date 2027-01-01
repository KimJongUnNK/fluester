using System.IO.Pipes;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Fluester.Core;

// Kanal zwischen der Oberfläche (fluester-ui, Rust) und der Diktier-App – Protokoll: rust/IPC.md.
// Eine Verbindung = eine Anfrage: eine Zeile JSON hin, eine Zeile JSON zurück.

public sealed record UiStatus(string State, string HotkeyLabel, string Microphone, IReadOnlyList<string> Problems, string Engine)
{
    /// <summary>Diese Seite soll das offene Fenster zeigen (Tray-Menü › „Ganzen Verlauf zeigen“) – steht nur in einer Antwort.</summary>
    public string? Page { get; init; }
}
public sealed record UiMic(string Id, string Name, bool IsDefault, bool Bluetooth);
public sealed record UiMicTest(double Peak, double Rms);
/// <summary>Aufgenommene Taste: Code wie <c>customHotkeyCode</c>, Name zum Anzeigen, und welche Wahl das ist
/// („custom“ oder eine feste wie „rightCtrl“, wenn die Taste eine der vorgegebenen ist).</summary>
public sealed record UiKey(int Code, string Name, string Hotkey);
public sealed record UiCleanup(string Text, bool UsedAi, string? Warning);
public sealed record UiPermission(string Id, string Name, bool Ok, string Help, bool CanOpen);
public sealed record UiUpdate(string Current, string Latest, bool Available, string Notes);

/// <summary>Was die Oberfläche von der App will. Windows und Linux setzen das um; Fehler für den Nutzer als
/// <see cref="FluesterException"/> (deutscher Text), alles andere wird zu „Fehler: …“.</summary>
public interface IUiHost
{
    string AppVersion { get; }
    /// <summary>„windows“, „linux“ oder „mac“.</summary>
    string Os { get; }
    Task<UiStatus> StatusAsync(CancellationToken ct);
    Task ReloadSettingsAsync(CancellationToken ct);
    Task<IReadOnlyList<UiMic>> MicrophonesAsync(CancellationToken ct);
    Task<UiMicTest> MicTestAsync(string id, double seconds, CancellationToken ct);
    Task<UiKey> CaptureKeyAsync(int timeoutMs, CancellationToken ct);
    Task<UiCleanup> TryCleanupAsync(string text, CancellationToken ct);
    Task<IReadOnlyList<UiPermission>> PermissionsAsync(CancellationToken ct);
    Task OpenPermissionAsync(string id, CancellationToken ct);
    Task<string> GetSecretAsync(string provider, CancellationToken ct);
    Task SetSecretAsync(string provider, string key, CancellationToken ct);
    Task UnloadModelAsync(CancellationToken ct);
    Task<UiUpdate> CheckUpdateAsync(CancellationToken ct);
    Task InstallUpdateAsync(CancellationToken ct);
    Task OnboardingDoneAsync(CancellationToken ct);
}

public static class UiProtocol
{
    public const int Version = 1;
    /// <summary>Längste Anfrage (Zeile) – reicht für lange Texte bei „Ausprobieren“.</summary>
    public const int MaxRequestBytes = 64 * 1024;

    /// <summary>Name der Named Pipe unter Windows (nur der aktuelle Nutzer kommt ran).</summary>
    public static string PipeName(string user) => "fluester-ui-" + user;

    /// <summary>Wie lange eine Anfrage höchstens laufen darf, bevor die App aufgibt (Client wartet je Befehl unterschiedlich lang).</summary>
    public static TimeSpan Timeout(string cmd) => cmd switch
    {
        "capture-key" => TimeSpan.FromSeconds(15),
        "try-cleanup" => TimeSpan.FromSeconds(60),
        // Lädt ~75 MB: Langsames Internet darf dauern, ein Stillstand bricht den Download selbst ab
        "install-update" => TimeSpan.FromMinutes(60),
        "check-update" => TimeSpan.FromSeconds(12), // länger als die Anfrage selbst (10 s), sonst fehlt deren Meldung
        "mic-test" => TimeSpan.FromSeconds(14),
        "open-permission" => TimeSpan.FromMinutes(10), // Passwortabfrage (Linux) darf dauern
        _ => TimeSpan.FromSeconds(8),
    };

    static string Error(string message) => new JsonObject { ["ok"] = false, ["error"] = message }.ToJsonString();

    static JsonObject Ok() => new() { ["ok"] = true };

    static string Str(JsonObject req, string key, string fallback = "") =>
        req[key] is JsonValue v && v.TryGetValue<string>(out var s) ? s : fallback;

    static double Num(JsonObject req, string key, double fallback) =>
        req[key] is JsonValue v && v.TryGetValue<double>(out var d) && double.IsFinite(d) ? d : fallback;

    static JsonArray Strings(IEnumerable<string> items) => new(items.Select(s => (JsonNode?)JsonValue.Create(s)).ToArray());

    /// <summary>Eine Anfrage beantworten. Wirft nie – jede Antwort ist eine Zeile JSON (ohne Zeilenumbruch).</summary>
    public static async Task<string> HandleAsync(string line, IUiHost host, CancellationToken ct = default)
    {
        JsonObject req;
        string cmd;
        try
        {
            req = JsonNode.Parse(line) as JsonObject ?? throw new JsonException();
            cmd = Str(req, "cmd");
        }
        // Doppelte Felder und kaputte Unicode-Zeichen fallen erst beim Zugriff auf
        catch (Exception e) when (e is JsonException or ArgumentException or InvalidOperationException)
        {
            return Error("Ungültige Anfrage");
        }
        using var timeout = CancellationTokenSource.CreateLinkedTokenSource(ct);
        timeout.CancelAfter(Timeout(cmd));
        try
        {
            var r = await RunAsync(cmd, req, host, timeout.Token);
            return r == null ? Error("unbekannter Befehl") : r.ToJsonString();
        }
        catch (FluesterException e)
        {
            return Error(e.Message);
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested)
        {
            return Error("Zeitüberschreitung – Flüster ist gerade beschäftigt");
        }
        catch (Exception e)
        {
            return Error("Fehler: " + e.Message);
        }
    }

    static async Task<JsonObject?> RunAsync(string cmd, JsonObject req, IUiHost host, CancellationToken ct)
    {
        var o = Ok();
        switch (cmd)
        {
            case "hello":
                o["app"] = host.AppVersion;
                o["os"] = host.Os;
                o["protocol"] = Version;
                return o;
            case "status":
                var st = await host.StatusAsync(ct);
                o["state"] = st.State;
                o["hotkeyLabel"] = st.HotkeyLabel;
                o["microphone"] = st.Microphone;
                o["problems"] = Strings(st.Problems);
                o["engine"] = st.Engine;
                if (st.Page != null) o["page"] = st.Page;
                return o;
            case "reload-settings":
                await host.ReloadSettingsAsync(ct);
                return o;
            case "mics":
                var mics = await host.MicrophonesAsync(ct);
                o["mics"] = new JsonArray(mics.Where(m => m.Id.Length > 0).Select(m => (JsonNode?)new JsonObject
                {
                    ["id"] = m.Id, ["name"] = m.Name, ["isDefault"] = m.IsDefault, ["bluetooth"] = m.Bluetooth,
                }).ToArray());
                return o;
            case "mic-test":
                var test = await host.MicTestAsync(Str(req, "id"), Math.Clamp(Num(req, "seconds", 3), 0.5, 10), ct);
                o["peak"] = Math.Round(Math.Clamp(test.Peak, 0, 1), 3);
                o["rms"] = Math.Round(Math.Clamp(test.Rms, 0, 1), 4);
                return o;
            case "capture-key":
                var key = await host.CaptureKeyAsync((int)Math.Clamp(Num(req, "timeoutMs", 10000), 1000, 14000), ct);
                o["code"] = key.Code;
                o["name"] = key.Name;
                o["hotkey"] = key.Hotkey;
                return o;
            case "try-cleanup":
                var text = Str(req, "text");
                if (string.IsNullOrWhiteSpace(text)) throw new FluesterException("Kein Text zum Ausprobieren");
                var clean = await host.TryCleanupAsync(text, ct);
                o["text"] = clean.Text;
                o["usedAi"] = clean.UsedAi;
                if (clean.Warning != null) o["warning"] = clean.Warning;
                return o;
            case "permissions":
                var items = await host.PermissionsAsync(ct);
                o["items"] = new JsonArray(items.Select(p => (JsonNode?)new JsonObject
                {
                    ["id"] = p.Id, ["name"] = p.Name, ["ok"] = p.Ok, ["help"] = p.Help, ["canOpen"] = p.CanOpen,
                }).ToArray());
                return o;
            case "open-permission":
                await host.OpenPermissionAsync(Str(req, "id"), ct);
                return o;
            case "secret-get":
                o["key"] = await host.GetSecretAsync(Provider(req), ct) ?? "";
                return o;
            case "secret-set":
                await host.SetSecretAsync(Provider(req), Str(req, "key").Trim(), ct);
                return o;
            case "unload-model":
                await host.UnloadModelAsync(ct);
                return o;
            case "check-update":
                var u = await host.CheckUpdateAsync(ct);
                o["current"] = u.Current;
                o["latest"] = u.Latest;
                o["available"] = u.Available;
                o["notes"] = u.Notes;
                return o;
            case "install-update":
                await host.InstallUpdateAsync(ct);
                return o;
            case "onboarding-done":
                await host.OnboardingDoneAsync(ct);
                return o;
            default:
                return null;
        }
    }

    /// <summary>Anbieter-ID prüfen – landet als Schlüssel in Dateien und im Schlüsselspeicher.</summary>
    static string Provider(JsonObject req)
    {
        var p = Str(req, "provider").Trim();
        if (p.Length is 0 or > 64 || !p.All(c => char.IsAsciiLetterOrDigit(c) || c is '-' or '_' or '.'))
            throw new FluesterException("Ungültiger Anbieter");
        return p;
    }

    /// <summary>Eine Zeile (bis <c>\n</c> oder Verbindungsende) lesen, höchstens <see cref="MaxRequestBytes"/>.
    /// null = zu lang oder leer. Auch Zuviel wird zu Ende gelesen – sonst warten beide Seiten aufeinander.</summary>
    public static async Task<string?> ReadLineAsync(Stream stream, CancellationToken ct)
    {
        var buf = new byte[4096];
        using var all = new MemoryStream();
        while (true)
        {
            int n = await stream.ReadAsync(buf, ct);
            if (n == 0) break;
            int nl = Array.IndexOf(buf, (byte)'\n', 0, n);
            if (all.Length <= MaxRequestBytes) all.Write(buf, 0, nl >= 0 ? nl : n);
            if (nl >= 0) break;
        }
        if (all.Length == 0 || all.Length > MaxRequestBytes) return null;
        return Encoding.UTF8.GetString(all.GetBuffer(), 0, (int)all.Length).TrimEnd('\r');
    }

    /// <summary>Eine Verbindung bedienen: Anfrage lesen (höchstens 10 s), beantworten, Antwort + <c>\n</c> schreiben.</summary>
    public static async Task ServeAsync(Stream stream, IUiHost host, CancellationToken ct = default)
    {
        string reply;
        string? line;
        using (var read = CancellationTokenSource.CreateLinkedTokenSource(ct))
        {
            read.CancelAfter(TimeSpan.FromSeconds(10));
            try { line = await ReadLineAsync(stream, read.Token); }
            catch (OperationCanceledException) when (!ct.IsCancellationRequested) { return; }
        }
        reply = line == null ? Error("Anfrage leer oder zu lang") : await HandleAsync(line, host, ct);
        var bytes = Encoding.UTF8.GetBytes(reply + "\n");
        await stream.WriteAsync(bytes, ct);
        await stream.FlushAsync(ct);
        // Named Pipe unter Windows: erst schließen, wenn der Client alles gelesen hat
        if (stream is PipeStream pipe && OperatingSystem.IsWindows())
            try { pipe.WaitForPipeDrain(); } catch (IOException) { }
    }

    /// <summary>Sieht nach einem Bluetooth-Mikrofon aus (für den Hinweis auf schlechtere Tonqualität beim Aufnehmen).</summary>
    public static bool LooksBluetooth(string id, string name)
    {
        var s = (id + " " + name).ToLowerInvariant();
        return s.Contains("bluez") || s.Contains("bluetooth") || s.Contains("bthenum") || s.Contains("hands-free")
            || s.Contains("handsfree") || s.Contains("freisprech") || s.Contains("airpods") || s.Contains("headset_head_unit")
            || s.Contains("handsfree_head_unit");
    }

    /// <summary>Pegel einer Probeaufnahme: Spitze und Effektivwert (0…1).</summary>
    public static UiMicTest Measure(ReadOnlySpan<float> samples)
    {
        if (samples.IsEmpty) return new(0, 0);
        double peak = 0, sum = 0;
        foreach (var s in samples)
        {
            double a = Math.Abs(s);
            if (a > peak) peak = a;
            sum += (double)s * s;
        }
        return new(Math.Min(1, peak), Math.Min(1, Math.Sqrt(sum / samples.Length)));
    }
}
