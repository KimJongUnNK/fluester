using System.Runtime.InteropServices;
using System.Text;

namespace Fluester.Windows;

/// <summary>Win32-Aufrufe: Tastatur-Hook, Eingaben senden, Fenster, Layered Windows.</summary>
static partial class Native
{
    // ───────────── Tastatur-Hook

    public const int WH_KEYBOARD_LL = 13;
    public const int WM_KEYDOWN = 0x0100, WM_KEYUP = 0x0101, WM_SYSKEYDOWN = 0x0104, WM_SYSKEYUP = 0x0105;
    public const int LLKHF_INJECTED = 0x10;
    public const int LLKHF_EXTENDED = 0x01;
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetKeyNameTextW(int lParam, System.Text.StringBuilder buffer, int size);

    [StructLayout(LayoutKind.Sequential)]
    public struct KBDLLHOOKSTRUCT
    {
        public uint vkCode, scanCode, flags, time;
        public IntPtr dwExtraInfo;
    }

    public delegate IntPtr LowLevelKeyboardProc(int nCode, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SetWindowsHookEx(int idHook, LowLevelKeyboardProc lpfn, IntPtr hMod, uint dwThreadId);

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool UnhookWindowsHookEx(IntPtr hhk);

    [DllImport("user32.dll")]
    public static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr GetModuleHandle(string? lpModuleName);

    [DllImport("user32.dll")]
    public static extern short GetAsyncKeyState(int vKey);

    // ───────────── Eingaben senden

    public const uint INPUT_KEYBOARD = 1;
    public const uint KEYEVENTF_KEYUP = 0x0002, KEYEVENTF_UNICODE = 0x0004, KEYEVENTF_EXTENDEDKEY = 0x0001;
    /// <summary>Markiert eigene Eingaben, damit der Hook sie ignoriert.</summary>
    public static readonly IntPtr FluesterTag = new(0x464C5354); // "FLST"

    [StructLayout(LayoutKind.Sequential)]
    public struct INPUT
    {
        public uint type;
        public InputUnion U;
    }

    [StructLayout(LayoutKind.Explicit)]
    public struct InputUnion
    {
        [FieldOffset(0)] public MOUSEINPUT mi;
        [FieldOffset(0)] public KEYBDINPUT ki;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MOUSEINPUT
    {
        public int dx, dy;
        public uint mouseData, dwFlags, time;
        public IntPtr dwExtraInfo;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct KEYBDINPUT
    {
        public ushort wVk, wScan;
        public uint dwFlags, time;
        public IntPtr dwExtraInfo;
    }

    [DllImport("user32.dll", SetLastError = true)]
    public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);

    public static INPUT Key(ushort vk, bool up, bool extended = false) => new()
    {
        type = INPUT_KEYBOARD,
        U = new InputUnion { ki = new KEYBDINPUT { wVk = vk, dwFlags = (up ? KEYEVENTF_KEYUP : 0) | (extended ? KEYEVENTF_EXTENDEDKEY : 0), dwExtraInfo = FluesterTag } },
    };

    public static INPUT Unicode(char c, bool up) => new()
    {
        type = INPUT_KEYBOARD,
        U = new InputUnion { ki = new KEYBDINPUT { wScan = c, dwFlags = KEYEVENTF_UNICODE | (up ? KEYEVENTF_KEYUP : 0), dwExtraInfo = FluesterTag } },
    };

    public static uint Send(params INPUT[] inputs) => SendInput((uint)inputs.Length, inputs, Marshal.SizeOf<INPUT>());

    public const ushort VK_BACK = 0x08, VK_RETURN = 0x0D, VK_SHIFT = 0x10, VK_CONTROL = 0x11, VK_MENU = 0x12, VK_CAPITAL = 0x14,
        VK_ESCAPE = 0x1B, VK_LWIN = 0x5B, VK_RWIN = 0x5C, VK_LSHIFT = 0xA0, VK_RSHIFT = 0xA1, VK_LCONTROL = 0xA2, VK_RCONTROL = 0xA3,
        VK_LMENU = 0xA4, VK_RMENU = 0xA5, VK_F8 = 0x77, VK_C = 0x43, VK_V = 0x56,
        /// <summary>Unbelegte Taste: verhindert, dass nach Strg+Win das Startmenü aufgeht.</summary>
        VK_MASK = 0xE8;

    // ───────────── Fenster

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    /// <summary>Jeder Prozess darf als Nächstes ein Fenster nach vorn holen.</summary>
    public const int ASFW_ANY = -1;
    [DllImport("user32.dll")]
    public static extern bool AllowSetForegroundWindow(int processId);

    [StructLayout(LayoutKind.Sequential)]
    public struct GUITHREADINFO
    {
        public int cbSize;
        public uint flags;
        public IntPtr hwndActive, hwndFocus, hwndCapture, hwndMenuOwner, hwndMoveSize, hwndCaret;
        public RECT rcCaret;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool GetGUIThreadInfo(uint idThread, ref GUITHREADINFO info);

    [DllImport("user32.dll")]
    public static extern uint GetClipboardSequenceNumber();

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr hWnd, StringBuilder name, int count);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool IsWindow(IntPtr hWnd);

    [DllImport("kernel32.dll")]
    static extern IntPtr OpenProcess(uint access, [MarshalAs(UnmanagedType.Bool)] bool inherit, uint processId);

    [DllImport("kernel32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    static extern bool CloseHandle(IntPtr handle);

    [DllImport("advapi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);

    [DllImport("advapi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    static extern bool GetTokenInformation(IntPtr token, int infoClass, out int value, int size, out int needed);

    /// <summary>Läuft das Programm hinter dem Fenster als Administrator? Nicht feststellbar = nein.</summary>
    public static bool IsElevated(IntPtr hwnd)
    {
        GetWindowThreadProcessId(hwnd, out var pid);
        IntPtr process = OpenProcess(0x1000, false, pid);   // PROCESS_QUERY_LIMITED_INFORMATION
        if (process == IntPtr.Zero) return false;
        try
        {
            if (!OpenProcessToken(process, 0x0008, out var token)) return false;   // TOKEN_QUERY
            try { return GetTokenInformation(token, 20, out int elevated, sizeof(int), out _) && elevated != 0; }   // TokenElevation
            finally { CloseHandle(token); }
        }
        finally { CloseHandle(process); }
    }

    public static string ClassName(IntPtr hwnd)
    {
        var sb = new StringBuilder(256);
        GetClassName(hwnd, sb, sb.Capacity);
        return sb.ToString();
    }

    public static string WindowTitle(IntPtr hwnd)
    {
        var sb = new StringBuilder(512);
        GetWindowText(hwnd, sb, sb.Capacity);
        return sb.ToString();
    }

    // ───────────── Layered Window (Flow-Leiste mit weichen Kanten)

    public const int WS_EX_LAYERED = 0x80000, WS_EX_TRANSPARENT = 0x20, WS_EX_TOOLWINDOW = 0x80, WS_EX_TOPMOST = 0x8, WS_EX_NOACTIVATE = 0x08000000;
    public const int ULW_ALPHA = 2;
    public const int GWL_EXSTYLE = -20;
    public const int WM_MOUSEACTIVATE = 0x21, MA_NOACTIVATE = 3, WM_LBUTTONDOWN = 0x0201, WM_LBUTTONUP = 0x0202, WM_LBUTTONDBLCLK = 0x0203, WM_DISPLAYCHANGE = 0x7E, WM_SETTINGCHANGE = 0x1A, WM_SETCURSOR = 0x20, WM_MOUSEMOVE = 0x0200, WM_MOUSELEAVE = 0x02A3;

    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")]
    public static extern IntPtr GetWindowLongPtr(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW")]
    public static extern IntPtr SetWindowLongPtr(IntPtr hWnd, int nIndex, IntPtr value);
    public const byte AC_SRC_OVER = 0, AC_SRC_ALPHA = 1;

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X, Y; public POINT(int x, int y) { X = x; Y = y; } }

    [StructLayout(LayoutKind.Sequential)]
    public struct SIZE { public int cx, cy; public SIZE(int w, int h) { cx = w; cy = h; } }

    [StructLayout(LayoutKind.Sequential, Pack = 1)]
    public struct BLENDFUNCTION { public byte BlendOp, BlendFlags, SourceConstantAlpha, AlphaFormat; }

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool UpdateLayeredWindow(IntPtr hwnd, IntPtr hdcDst, ref POINT pptDst, ref SIZE psize, IntPtr hdcSrc, ref POINT pprSrc,
        int crKey, ref BLENDFUNCTION pblend, int dwFlags);

    [DllImport("user32.dll")]
    public static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll")]
    public static extern IntPtr CreateCompatibleDC(IntPtr hDC);

    [DllImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool DeleteDC(IntPtr hdc);

    [DllImport("gdi32.dll")]
    public static extern IntPtr SelectObject(IntPtr hDC, IntPtr hObject);

    [DllImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool DeleteObject(IntPtr hObject);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool DestroyIcon(IntPtr hIcon);

    // ───────────── Dunkle Titelleiste (Windows 10 2004+/11)

    [DllImport("dwmapi.dll")]
    public static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);

    public static void UseDarkTitleBar(IntPtr hwnd, bool dark)
    {
        int v = dark ? 1 : 0;
        DwmSetWindowAttribute(hwnd, 20, ref v, sizeof(int));   // DWMWA_USE_IMMERSIVE_DARK_MODE
        int backdrop = 2;                                       // DWMSBT_MAINWINDOW (Mica), ab Windows 11
        DwmSetWindowAttribute(hwnd, 38, ref backdrop, sizeof(int));
    }

    /// <summary>Runde Ecken und Randfarbe für Popup-Fenster (Menüs), ab Windows 11; ältere Systeme ignorieren das.</summary>
    public static void RoundCorners(IntPtr hwnd, System.Drawing.Color border)
    {
        if (hwnd == IntPtr.Zero) return;
        int round = 3;                                          // DWMWCP_ROUNDSMALL – wie Windows-11-Kontextmenüs
        DwmSetWindowAttribute(hwnd, 33, ref round, sizeof(int)); // DWMWA_WINDOW_CORNER_PREFERENCE
        int color = border.R | border.G << 8 | border.B << 16;  // COLORREF 0x00BBGGRR
        DwmSetWindowAttribute(hwnd, 34, ref color, sizeof(int)); // DWMWA_BORDER_COLOR
    }
}

/// <summary>Fragt Windows selbst, ob Desktop-Apps das Mikrofon benutzen dürfen (WinRT DeviceAccessInformation, ohne die
/// 25 MB großen WinRT-Bibliotheken). Die Registry (ConsentStore) taugt dafür nicht: neuere Windows-Versionen pflegen sie
/// nicht mehr, dort kann „Deny“ stehen, obwohl in den Einstellungen alles an ist.</summary>
static unsafe class MicrophoneAccess
{
    [DllImport("combase.dll")]
    static extern int WindowsCreateString([MarshalAs(UnmanagedType.LPWStr)] string s, int length, out IntPtr hstring);

    [DllImport("combase.dll")]
    static extern int WindowsDeleteString(IntPtr hstring);

    [DllImport("combase.dll")]
    static extern int RoGetActivationFactory(IntPtr classId, in Guid iid, out IntPtr factory);

    static readonly Guid Statics = new("574BD3D3-5F30-45CD-8A94-724FE5973084"); // IDeviceAccessInformationStatics

    /// <summary>true nur, wenn Windows den Zugriff ausdrücklich verweigert. Unbekannt oder Fehler = keine Sperre behaupten.</summary>
    public static bool Denied() => Status() is 2 or 3; // DeniedByUser, DeniedBySystem

    /// <summary>0 = unbekannt, 1 = erlaubt, 2 = vom Nutzer, 3 = vom System verweigert, −1 = nicht abfragbar.</summary>
    public static int Status()
    {
        const string name = "Windows.Devices.Enumeration.DeviceAccessInformation";
        const int audioCapture = 1;
        IntPtr cls = 0, factory = 0, info = 0;
        try
        {
            if (WindowsCreateString(name, name.Length, out cls) < 0 || RoGetActivationFactory(cls, Statics, out factory) < 0) return -1;
            // Plätze 0–5: IUnknown und IInspectable. Danach CreateFromId, CreateFromDeviceClassId, CreateFromDeviceClass …
            var create = (delegate* unmanaged[Stdcall]<IntPtr, int, IntPtr*, int>)(*(void***)factory)[8];
            if (create(factory, audioCapture, &info) < 0 || info == 0) return -1;
            // … bzw. add_AccessChanged, remove_AccessChanged, get_CurrentStatus
            var current = (delegate* unmanaged[Stdcall]<IntPtr, int*, int>)(*(void***)info)[8];
            int status;
            return current(info, &status) < 0 ? -1 : status;
        }
        catch (Exception e) when (e is DllNotFoundException or EntryPointNotFoundException)
        {
            return -1;
        }
        finally
        {
            if (info != 0) Marshal.Release(info);
            if (factory != 0) Marshal.Release(factory);
            if (cls != 0) WindowsDeleteString(cls);
        }
    }
}
