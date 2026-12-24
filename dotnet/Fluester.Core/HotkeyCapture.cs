namespace Fluester.Core;

/// <summary>Prüft eine im Einstellungsfenster gedrückte Taste für „Eigene Taste …“: feste Wahl, eigene Taste oder Ablehnung.
/// Abgelehnt werden Esc (bricht ab), Umschalt (Command Mode) und Tasten, die Text tippen – die wären danach zum Schreiben weg.</summary>
public static class HotkeyCapture
{
    public readonly record struct Verdict(HotkeyChoice Choice, string? Error)
    {
        public bool Ok => Error == null;
    }

    public const string TypingKey = "Diese Taste tippt Text – nimm eine ohne Zeichen (z. B. F1–F24, Pause, Einfg, Strg/Alt links, Ziffernblock).";
    public const string ShiftKey = "Umschalt ist für den Command Mode reserviert – nimm eine andere Taste.";

    /// <summary>Windows: virtueller Tastencode aus dem Tastatur-Hook (seitenspezifisch, z. B. 0xA3 = Strg rechts).</summary>
    public static Verdict Windows(uint vk) => vk switch
    {
        0x1B => new(HotkeyChoice.Custom, "Abgebrochen"),
        0x10 or 0xA0 or 0xA1 => new(HotkeyChoice.Custom, ShiftKey),
        0xA3 => new(HotkeyChoice.RightCtrl, null),
        0xA5 => new(HotkeyChoice.RightAlt, null),
        0x14 => new(HotkeyChoice.CapsLock, null),
        0x77 => new(HotkeyChoice.F8, null),
        0x08 or 0x09 or 0x0D or 0x20 or (>= 0x30 and <= 0x39) or (>= 0x41 and <= 0x5A)
            or (>= 0xBA and <= 0xC0) or (>= 0xDB and <= 0xDF) or 0xE2 => new(HotkeyChoice.Custom, TypingKey),
        0 or > 0xFE => new(HotkeyChoice.Custom, "Unbekannte Taste"),
        _ => new(HotkeyChoice.Custom, null),
    };

    /// <summary>Linux: evdev-Tastencode (/usr/include/linux/input-event-codes.h).</summary>
    public static Verdict Linux(int code) => code switch
    {
        1 => new(HotkeyChoice.Custom, "Abgebrochen"),
        42 or 54 => new(HotkeyChoice.Custom, ShiftKey),
        97 => new(HotkeyChoice.RightCtrl, null),
        100 => new(HotkeyChoice.RightAlt, null),
        58 => new(HotkeyChoice.CapsLock, null),
        66 => new(HotkeyChoice.F8, null),
        (>= 2 and <= 28) or (>= 30 and <= 41) or (>= 43 and <= 53) or 57 or 86 => new(HotkeyChoice.Custom, TypingKey),
        <= 0 or > 0x2FF => new(HotkeyChoice.Custom, "Unbekannte Taste"),
        _ => new(HotkeyChoice.Custom, null),
    };

    /// <summary>Linux: lesbarer Name aus dem GDK-Tastennamen („Control_L“ → „Strg links“, „F13“ bleibt „F13“).</summary>
    public static string LinuxKeyName(string? keyval, int code)
    {
        var n = keyval ?? "";
        return n switch
        {
            "" or "VoidSymbol" => $"Taste {code}",
            "Control_L" => "Strg links", "Control_R" => "Strg rechts", "Alt_L" => "Alt links", "Alt_R" or "ISO_Level3_Shift" => "Alt rechts / AltGr",
            "Super_L" => "Super links", "Super_R" => "Super rechts", "Meta_L" => "Meta links", "Meta_R" => "Meta rechts",
            "Menu" => "Menü-Taste", "Insert" => "Einfg", "Delete" => "Entf", "Home" => "Pos1", "End" => "Ende",
            "Prior" or "Page_Up" => "Bild auf", "Next" or "Page_Down" => "Bild ab", "Scroll_Lock" => "Rollen", "Print" => "Druck",
            "Num_Lock" => "Num", "Caps_Lock" => "Feststelltaste ⇪",
            _ when n.StartsWith("KP_") => "Ziffernblock " + n[3..],
            _ when n.StartsWith("XF86") => n[4..],
            _ => n.Replace('_', ' '),
        };
    }

    /// <summary>Linux: lesbarer Name für einen evdev-Code (der Dienst liest Tasten direkt vom Gerät, ohne GDK-Namen).</summary>
    public static string LinuxEvdevName(int code) => code switch
    {
        1 => "Esc",
        14 => "Rücktaste", 15 => "Tab", 28 => "Enter", 57 => "Leertaste",
        29 => "Strg links", 97 => "Strg rechts", 56 => "Alt links", 100 => "Alt rechts / AltGr",
        125 => "Super links", 126 => "Super rechts", 127 => "Menü-Taste", 139 => "Menü-Taste",
        42 => "Umschalt links", 54 => "Umschalt rechts", 58 => "Feststelltaste ⇪",
        >= 59 and <= 68 => "F" + (code - 58),
        87 => "F11", 88 => "F12",
        >= 183 and <= 194 => "F" + (code - 170),
        69 => "Num", 70 => "Rollen", 99 => "Druck", 119 => "Pause", 110 => "Einfg", 111 => "Entf",
        102 => "Pos1", 107 => "Ende", 104 => "Bild auf", 109 => "Bild ab",
        103 => "Pfeil hoch", 108 => "Pfeil runter", 105 => "Pfeil links", 106 => "Pfeil rechts",
        71 => "Ziffernblock 7", 72 => "Ziffernblock 8", 73 => "Ziffernblock 9", 74 => "Ziffernblock -",
        75 => "Ziffernblock 4", 76 => "Ziffernblock 5", 77 => "Ziffernblock 6", 78 => "Ziffernblock +",
        79 => "Ziffernblock 1", 80 => "Ziffernblock 2", 81 => "Ziffernblock 3", 82 => "Ziffernblock 0",
        83 => "Ziffernblock ,", 96 => "Ziffernblock Enter", 98 => "Ziffernblock /", 55 => "Ziffernblock *",
        113 => "Stumm", 114 => "Leiser", 115 => "Lauter", 164 => "Wiedergabe/Pause", 163 => "Nächster Titel", 165 => "Vorheriger Titel",
        0x110 => "Maustaste links", 0x111 => "Maustaste rechts", 0x112 => "Mittlere Maustaste",
        0x113 => "Maustaste seitlich", 0x114 => "Maustaste extra", 0x115 => "Maustaste vor", 0x116 => "Maustaste zurück",
        _ => $"Taste {code}",
    };

    /// <summary>Name der Wahl im JSON der Einstellungen („rightCtrl“, „custom“ …).</summary>
    public static string JsonName(HotkeyChoice c) => System.Text.Json.JsonNamingPolicy.CamelCase.ConvertName(c.ToString());

    /// <summary>Ergebnis übernehmen: feste Wahl, wenn die Taste eine ist, sonst eigene Taste mit Code und Name.</summary>
    public static void Apply(Settings s, Verdict v, int code, string name)
    {
        if (!v.Ok) return;
        s.Hotkey = v.Choice;
        if (v.Choice != HotkeyChoice.Custom) return;
        s.CustomHotkeyCode = code;
        s.CustomHotkeyName = string.IsNullOrWhiteSpace(name) ? $"Taste {code}" : name.Trim();
    }
}
