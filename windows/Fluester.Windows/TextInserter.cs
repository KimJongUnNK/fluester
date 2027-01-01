using System.Diagnostics;
using static Fluester.Windows.Native;

namespace Fluester.Windows;

/// <summary>Programm/Fenster im Vordergrund – dorthin geht der Text.</summary>
sealed record ForegroundInfo(IntPtr Window, IntPtr Focus, string ProcessName, string Title)
{
    public static ForegroundInfo Current() => Of(GetForegroundWindow());

    /// <summary>Taskleiste, Infobereich, Startmenü – dorthin wird nie eingefügt.</summary>
    public static bool IsShell(IntPtr hwnd) => ClassName(hwnd) is "Shell_TrayWnd" or "Shell_SecondaryTrayWnd" or "NotifyIconOverflowWindow"
        or "TopLevelWindowForOverflowXamlIsland" or "Windows.UI.Core.CoreWindow" or "Progman" or "WorkerW";

    public static ForegroundInfo Of(IntPtr hwnd)
    {
        if (hwnd == IntPtr.Zero || !IsWindow(hwnd)) return new ForegroundInfo(IntPtr.Zero, IntPtr.Zero, "", "");
        uint tid = GetWindowThreadProcessId(hwnd, out var pid);
        var info = new GUITHREADINFO { cbSize = System.Runtime.InteropServices.Marshal.SizeOf<GUITHREADINFO>() };
        GetGUIThreadInfo(tid, ref info);
        string name = "";
        try { name = Process.GetProcessById((int)pid).ProcessName; } catch { }
        return new ForegroundInfo(hwnd, info.hwndFocus, name, WindowTitle(hwnd));
    }

    public bool IsSelf => ProcessName.Equals(Process.GetCurrentProcess().ProcessName, StringComparison.OrdinalIgnoreCase);

    /// <summary>Hier kommt eingefügter Text nicht an: Taskleiste oder Desktop (außer beim Umbenennen), und Admin-Fenster –
    /// Eingaben normaler Programme dorthin verwirft Windows ohne Fehlermeldung.</summary>
    public bool TakesNoText =>
        (ClassName(Window) is "Shell_TrayWnd" or "Shell_SecondaryTrayWnd" or "Progman" or "WorkerW" && ClassName(Focus) != "Edit")
        || (!Environment.IsPrivilegedProcess && IsElevated(Window));

    /// <summary>Lesbarer Name für Verlauf und Prompt („Outlook“, „WhatsApp“).</summary>
    public string DisplayName
    {
        get
        {
            try
            {
                GetWindowThreadProcessId(Window, out var pid);
                var desc = Process.GetProcessById((int)pid).MainModule?.FileVersionInfo.FileDescription;
                if (!string.IsNullOrWhiteSpace(desc)) return desc!;
            }
            catch { /* geschützte Prozesse */ }
            return ProcessName;
        }
    }
}

/// <summary>Text einfügen: über die Zwischenablage (Strg+V, danach alter Inhalt zurück) oder als Tastatureingabe.</summary>
static class TextInserter
{
    static IntPtr lastWindow;
    static double lastInsert = double.NegativeInfinity;
    static bool lastEndedWithSpace;

    /// <summary>Bildschirm gesperrt: Dort kommt nichts an, der Text bleibt in der Zwischenablage.</summary>
    public static bool SessionLocked { get; set; }

    // Nach dem Einfügen: Sicherung, die gleich zurückkommt, und woran der eigene Text zu erkennen ist
    static System.Windows.Forms.Timer? restore;
    static ClipboardBackup? pending;
    static string pasted = "";
    static uint pastedSeq;

    /// <summary>false = kein Ziel im Vordergrund; der Text liegt dann in der Zwischenablage.</summary>
    public static bool Insert(string text, Fluester.Core.InsertMethod method, bool smartSpacing, ForegroundInfo target, bool allowSelf = false)
    {
        // Ziel inzwischen geschlossen oder Windows verweigert den Wechsel: nicht in das Fenster einfügen, das gerade vorn ist
        if (SessionLocked || target.Window == IntPtr.Zero || (target.IsSelf && !allowSelf) || target.TakesNoText || !BringToFront(target.Window))
        {
            LeaveInClipboard(text);
            return false;
        }
        // Gleiches Fenster, kurz nach dem letzten Diktat: Leerzeichen davor, damit Sätze nicht kleben
        if (smartSpacing && target.Window == lastWindow && Now - lastInsert < 120 && !lastEndedWithSpace && !TypedSeparatorSince(lastInsert)
            && text.Length > 0 && !char.IsWhiteSpace(text[0]) && !".,;:!?)".Contains(text[0]))
            text = " " + text;
        ReleaseModifiers();
        if (method == Fluester.Core.InsertMethod.Type) TypeText(text); else Paste(text);
        lastWindow = target.Window;
        lastInsert = Now;
        lastEndedWithSpace = text.Length > 0 && char.IsWhiteSpace(text[^1]);
        return true;
    }

    static double Now => KeyboardHook.Clock.Elapsed.TotalSeconds;

    /// <summary>Zuletzt von Hand Enter, Tab oder Leertaste gedrückt (Nachricht abgeschickt, neue Zeile): kein Leerzeichen davor.</summary>
    static bool TypedSeparatorSince(double t) => KeyboardHook.LastTypedAt > t && KeyboardHook.LastTypedKey is VK_RETURN or 0x09 or 0x20;

    static bool BringToFront(IntPtr window)
    {
        if (GetForegroundWindow() == window) return true;
        SetForegroundWindow(window);
        for (int i = 0; i < 10 && GetForegroundWindow() != window; i++) Thread.Sleep(20);
        return GetForegroundWindow() == window;
    }

    /// <summary>Kein Ziel: Der Text bleibt liegen. Eine noch ausstehende Rückgabe vom letzten Einfügen darf ihn nicht überschreiben.</summary>
    static void LeaveInClipboard(string text)
    {
        restore?.Dispose();
        restore = null;
        pending = null;
        SetClipboardText(text);
    }

    /// <summary>Gedrückte Strg/Umschalt/Alt/Win lösen, sonst wird aus Strg+V z. B. Strg+Umschalt+V.</summary>
    static void ReleaseModifiers()
    {
        var keys = new[] { VK_LCONTROL, VK_RCONTROL, VK_LSHIFT, VK_RSHIFT, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN };
        var held = keys.Where(k => (GetAsyncKeyState(k) & 0x8000) != 0).ToArray();
        // Win/Alt allein losgelassen öffnet Startmenü bzw. Menüleiste – unbelegte Taste dazwischen
        if (held.Any(k => k is VK_LMENU or VK_RMENU or VK_LWIN or VK_RWIN)) Send(Key(VK_MASK, false), Key(VK_MASK, true));
        if (held.Length > 0) Send(held.Select(k => Key(k, true)).ToArray());
    }

    /// <summary>Steht noch der zuletzt eingefügte Text in der Zwischenablage (und nichts, was der Nutzer inzwischen kopiert hat)?</summary>
    static bool StillOurs => GetClipboardSequenceNumber() == pastedSeq || TryGetClipboardText() == pasted;

    /// <summary>Zwischenablage sichern. Liegt dort noch der eigene Text vom letzten Einfügen, gilt dessen Sicherung weiter –
    /// sonst käme am Ende das Diktat zurück statt des ursprünglichen Inhalts.</summary>
    static ClipboardBackup TakeBackup()
    {
        if (restore == null) return ClipboardBackup.Take();
        restore.Dispose();
        restore = null;
        return StillOurs && pending != null ? pending : ClipboardBackup.Take();
    }

    /// <summary>Zeilenumbrüche wie unter Windows üblich – klassische Textfelder zeigen ein einzelnes \n nicht an.</summary>
    static string WindowsLines(string text) => text.Replace("\r\n", "\n").Replace("\n", "\r\n");

    static void Paste(string text)
    {
        var backup = TakeBackup();
        if (!SetClipboardText(text, temporary: true))
        {
            // Zwischenablage gerade von einer anderen App gesperrt: Strg+V würde den alten Inhalt einfügen
            // (womöglich ein kopiertes Passwort) – stattdessen tippen
            Fluester.Engine.Log.Write("Zwischenablage gesperrt – tippe den Text stattdessen");
            TypeText(text);
            return;
        }
        pending = backup;
        pasted = WindowsLines(text);
        pastedSeq = GetClipboardSequenceNumber();
        Send(Key(VK_CONTROL, false), Key(VK_V, false), Key(VK_V, true), Key(VK_CONTROL, true));
        // Alte Zwischenablage zurück, wenn die App eingefügt hat
        restore = new System.Windows.Forms.Timer { Interval = 600 };
        restore.Tick += (_, _) =>
        {
            restore?.Dispose();
            restore = null;
            if (StillOurs) pending?.Restore();
            pending = null;
        };
        restore.Start();
    }

    static void TypeText(string text)
    {
        var inputs = new List<INPUT>();
        foreach (var c in text.Replace("\r\n", "\n"))
        {
            if (c == '\n')
            {
                // Umschalt+Enter: neue Zeile statt „Senden“ in Chat-Apps
                inputs.Add(Key(VK_SHIFT, false)); inputs.Add(Key(VK_RETURN, false));
                inputs.Add(Key(VK_RETURN, true)); inputs.Add(Key(VK_SHIFT, true));
            }
            else
            {
                inputs.Add(Unicode(c, false));
                inputs.Add(Unicode(c, true));
            }
        }
        foreach (var chunk in inputs.Chunk(200))
        {
            Send(chunk);
            Thread.Sleep(5);
        }
    }

    /// <summary>Markierten Text holen (Command Mode): Strg+C senden, warten bis sich die Zwischenablage ändert.</summary>
    public static string? CopySelection(ForegroundInfo target)
    {
        if (SessionLocked || target.Window == IntPtr.Zero || target.IsSelf || target.TakesNoText || !BringToFront(target.Window)) return null;
        bool changed = restore != null;   // Rückgabe vom letzten Einfügen steht noch aus – dann hier erledigen
        var backup = TakeBackup();
        uint seq = GetClipboardSequenceNumber();
        ReleaseModifiers();
        Send(Key(VK_CONTROL, false), Key(VK_C, false), Key(VK_C, true), Key(VK_CONTROL, true));
        string? text = null;
        for (int i = 0; i < 25; i++)
        {
            Thread.Sleep(20);
            System.Windows.Forms.Application.DoEvents();
            if (GetClipboardSequenceNumber() != seq)
            {
                changed = true;
                Thread.Sleep(30);
                text = TryGetClipboardText();
                break;
            }
        }
        // Nichts markiert = nichts verändert: Finger weg, die Sicherung kennt nicht alle Formate (Excel, Grafikprogramme)
        if (changed) backup.Restore();
        return string.IsNullOrWhiteSpace(text) ? null : text;
    }

    /// <summary>false, wenn die Zwischenablage auch nach mehreren Versuchen gesperrt war.</summary>
    /// <param name="temporary">Nur zum Einfügen, gleich kommt der alte Inhalt zurück: nicht in den Zwischenablage-Verlauf (Win+V)
    /// und nicht auf andere Geräte.</param>
    public static bool SetClipboardText(string text, bool temporary = false)
    {
        if (text.Length == 0) return true;
        var data = new System.Windows.Forms.DataObject();
        data.SetText(WindowsLines(text), System.Windows.Forms.TextDataFormat.UnicodeText);
        if (temporary) foreach (var f in ClipboardBackup.NoHistory) data.SetData(f, new MemoryStream(new byte[4]));
        for (int i = 0; i < 20; i++)
        {
            try { System.Windows.Forms.Clipboard.SetDataObject(data, true, 0, 0); return true; }
            catch (System.Runtime.InteropServices.ExternalException) { Thread.Sleep(50); }
        }
        Fluester.Engine.Log.Write("Zwischenablage gesperrt – Text konnte nicht abgelegt werden");
        return false;
    }

    static string? TryGetClipboardText()
    {
        try { return System.Windows.Forms.Clipboard.ContainsText() ? System.Windows.Forms.Clipboard.GetText() : null; }
        catch (System.Runtime.InteropServices.ExternalException) { return null; }
    }
}

/// <summary>Sichert die gängigen Formate der Zwischenablage (Text, RTF, HTML, Bild, Dateien) und stellt sie wieder her.</summary>
sealed class ClipboardBackup
{
    const string DropEffect = "Preferred DropEffect";
    /// <summary>Wert 0 = nicht in den Zwischenablage-Verlauf bzw. nicht in die Cloud.</summary>
    public static readonly string[] NoHistory = { "CanIncludeInClipboardHistory", "CanUploadToCloudClipboard" };
    /// <summary>Damit kennzeichnen Passwort-Manager vertrauliche Inhalte – beim Zurücklegen erhalten, sonst landet das Passwort
    /// doch im Verlauf.</summary>
    static readonly string[] Markers = [.. NoHistory, "ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"];
    readonly System.Windows.Forms.DataObject? data;

    ClipboardBackup(System.Windows.Forms.DataObject? d) => data = d;

    public static ClipboardBackup Take()
    {
        try
        {
            var src = System.Windows.Forms.Clipboard.GetDataObject();
            if (src == null) return new ClipboardBackup(null);
            var copy = new System.Windows.Forms.DataObject();
            bool any = false;
            foreach (var f in new[] { System.Windows.Forms.DataFormats.UnicodeText, System.Windows.Forms.DataFormats.Rtf, System.Windows.Forms.DataFormats.Html })
            {
                if (src.GetDataPresent(f) && src.GetData(f) is string s) { copy.SetData(f, s); any = true; }
            }
            if (src.GetDataPresent(System.Windows.Forms.DataFormats.FileDrop) && src.GetData(System.Windows.Forms.DataFormats.FileDrop) is string[] files)
            {
                copy.SetData(System.Windows.Forms.DataFormats.FileDrop, files); any = true;
                // „Ausschneiden“ im Explorer merken – sonst würde aus dem Verschieben ein Kopieren
                if (src.GetDataPresent(DropEffect) && src.GetData(DropEffect) is MemoryStream effect) copy.SetData(DropEffect, effect);
            }
            if (System.Windows.Forms.Clipboard.ContainsImage() && System.Windows.Forms.Clipboard.GetImage() is { } img)
            {
                copy.SetImage(img); any = true;
            }
            if (any)
                foreach (var f in Markers)
                    if (src.GetDataPresent(f)) copy.SetData(f, src.GetData(f) is MemoryStream m && m.Length > 0 ? m : new MemoryStream(new byte[4]));
            return new ClipboardBackup(any ? copy : null);
        }
        catch
        {
            return new ClipboardBackup(null);
        }
    }

    public void Restore()
    {
        try
        {
            if (data != null) System.Windows.Forms.Clipboard.SetDataObject(data, true);
            else System.Windows.Forms.Clipboard.Clear();
        }
        catch { /* Zwischenablage gerade blockiert – nicht schlimm */ }
    }
}
