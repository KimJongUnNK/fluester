using Fluester.Core;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using static Fluester.Windows.Native;

namespace Fluester.Windows;

/// <summary>Was die Leiste gerade zeigt.</summary>
enum BarPhase { Hidden, Idle, Listening, Processing, Done, Error }

/// <summary>Die „Flow-Leiste“: schwarze Pille unten in der Bildschirmmitte mit Live-Wellenform.
/// Layered Window mit Alpha pro Pixel – weiche Kanten, nie Fokus. Beim Zuhören und Schreiben trägt sie
/// „Stopp“ und „Abbrechen“ zum Anklicken (falls die Taste mal nicht reagiert), sonst gehen Klicks durch.</summary>
sealed class FlowBar : System.Windows.Forms.Form
{
    /// <summary>■ geklickt: Aufnahme beenden und Text einfügen.</summary>
    public event Action? StopClicked;
    /// <summary>✕ geklickt: Aufnahme bzw. Verarbeitung verwerfen.</summary>
    public event Action? CancelClicked;

    BarPhase phase = BarPhase.Hidden;
    RectangleF stopRect, cancelRect;
    int hover;   // 0 = nichts, 1 = Stopp, 2 = Abbrechen
    bool clickable;
    string message = "";
    bool handsFree, command;
    readonly float[] levels = new float[30];
    int levelIndex;
    readonly LevelMeter meter = new();
    /// <summary>Zahl der Pegelbalken: der neueste Pegel in der Mitte, ältere wandern symmetrisch nach außen.</summary>
    const int Bars = 20;
    /// <summary>Angezeigte Balkenhöhen (0…1), gleiten mit ~60 Bildern/s zum Ziel – nichts springt.</summary>
    readonly float[] shown = new float[Bars];
    double lastFrame;
    /// <summary>Rand ums Glas für den weichen Schatten (Fensterkoordinaten = Glas + margin).</summary>
    float margin;
    double startedAt;
    readonly System.Windows.Forms.Timer anim = new() { Interval = 16 };
    readonly System.Windows.Forms.Timer hide = new();
    public bool ShowWhenIdle { get; set; }

    public FlowBar()
    {
        FormBorderStyle = System.Windows.Forms.FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = System.Windows.Forms.FormStartPosition.Manual;
        anim.Tick += (_, _) => Render();
        hide.Tick += (_, _) => { hide.Stop(); Idle(); };
    }

    protected override bool ShowWithoutActivation => true;

    /// <summary>Klickbar nur, solange es Knöpfe gibt – sonst gehen Klicks durch zur App darunter.</summary>
    void SetClickable(bool on)
    {
        if (!IsHandleCreated || on == clickable) return;
        clickable = on;
        long ex = GetWindowLongPtr(Handle, GWL_EXSTYLE).ToInt64();
        ex = on ? ex & ~WS_EX_TRANSPARENT : ex | WS_EX_TRANSPARENT;
        SetWindowLongPtr(Handle, GWL_EXSTYLE, new IntPtr(ex));
    }

    protected override void WndProc(ref System.Windows.Forms.Message m)
    {
        switch (m.Msg)
        {
            // Nicht an WinForms weiterreichen: Das fängt sonst die Maus ein und gibt sie erst beim Loslassen frei, das hier endet
            case WM_LBUTTONDOWN:
            case WM_LBUTTONDBLCLK:
                return;
            case WM_DISPLAYCHANGE:
            case WM_SETTINGCHANGE:
                // Auflösung, Bildschirm oder Taskleiste geändert: Im Ruhezustand zeichnet sonst nichts neu
                base.WndProc(ref m);
                if (phase != BarPhase.Hidden) BeginInvoke(() => { if (phase != BarPhase.Hidden) Render(); });
                return;
            case WM_MOUSEACTIVATE:
                // Klick darf den Fokus nicht aus der App nehmen, in die gleich eingefügt wird
                m.Result = (IntPtr)MA_NOACTIVATE;
                return;
            case WM_MOUSEMOVE:
            {
                var p = GlassPoint(m.LParam);
                bool over = stopRect.Contains(p) || cancelRect.Contains(p);
                System.Windows.Forms.Cursor.Current = over ? System.Windows.Forms.Cursors.Hand : System.Windows.Forms.Cursors.Default;
                break;
            }
            case WM_LBUTTONUP:
            {
                var p = GlassPoint(m.LParam);
                if (stopRect.Contains(p)) StopClicked?.Invoke();
                else if (cancelRect.Contains(p)) CancelClicked?.Invoke();
                return;
            }
        }
        base.WndProc(ref m);
    }

    /// <summary>Jemand schließt das (unsichtbare) Fenster, z. B. „taskkill“: Flüster ordentlich beenden. Ohne Leiste schlüge sonst
    /// jedes weitere Diktat fehl.</summary>
    protected override void OnFormClosing(System.Windows.Forms.FormClosingEventArgs e)
    {
        if (e.CloseReason is not (System.Windows.Forms.CloseReason.WindowsShutDown or System.Windows.Forms.CloseReason.ApplicationExitCall))
        {
            e.Cancel = true;
            BeginInvoke(() => TrayApp.Instance?.Quit("Fenster von außen geschlossen"));
        }
        base.OnFormClosing(e);
    }

    /// <summary>Mausposition relativ zum Glas (das Fenster hat rundherum einen Schattenrand).</summary>
    PointF GlassPoint(IntPtr lParam)
    {
        long v = lParam.ToInt64();
        return new PointF((short)(v & 0xFFFF) - margin, (short)((v >> 16) & 0xFFFF) - margin);
    }

    protected override System.Windows.Forms.CreateParams CreateParams
    {
        get
        {
            var cp = base.CreateParams;
            cp.ExStyle |= WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            return cp;
        }
    }

    public BarPhase Phase => phase;

    public void Listening(bool handsFree, bool command)
    {
        this.handsFree = handsFree;
        this.command = command;
        if (phase != BarPhase.Listening)
        {
            Array.Clear(levels);
            Array.Clear(shown);
            meter.Reset();
            startedAt = KeyboardHook.Clock.Elapsed.TotalSeconds;
        }
        Set(BarPhase.Listening, "");
    }

    public void PushLevel(float level)
    {
        level = meter.Next(level);
        levels[levelIndex] = level;
        levelIndex = (levelIndex + 1) % levels.Length;
    }

    public void Processing(bool command) { this.command = command; Set(BarPhase.Processing, command ? "Denkt nach …" : "Schreibt …"); }

    public void Done(string text, double autoHide = 1.0) { Set(BarPhase.Done, text); AutoHide(autoHide); }

    public void Error(string text, double autoHide = 3.5) { Set(BarPhase.Error, text); AutoHide(autoHide); }

    public void Idle() => Set(ShowWhenIdle ? BarPhase.Idle : BarPhase.Hidden, "");

    void AutoHide(double seconds)
    {
        hide.Stop();
        hide.Interval = (int)(seconds * 1000);
        hide.Start();
    }

    void Set(BarPhase p, string text)
    {
        if (p is BarPhase.Listening or BarPhase.Processing) hide.Stop();
        phase = p;
        message = text;
        if (p == BarPhase.Hidden)
        {
            anim.Stop();
            if (Visible) Hide();
            return;
        }
        if (!IsHandleCreated) CreateHandle();
        Render();
        SetClickable(p is BarPhase.Listening or BarPhase.Processing);
        if (!Visible) Show();
        if (p is BarPhase.Listening or BarPhase.Processing) anim.Start(); else anim.Stop();
    }

    float Dpi => DeviceDpi / 96f;

    /// <summary>Auf einem Bildschirm mit anderer Skalierung gelandet: Größe und Lage bestimmt <see cref="Render"/>, nicht das
    /// Formular. Neu zeichnen, denn im Ruhezustand läuft keine Animation, die das nachholt.</summary>
    protected override void OnDpiChanged(System.Windows.Forms.DpiChangedEventArgs e)
    {
        e.Cancel = true;
        base.OnDpiChanged(e);
        BeginInvoke(() => { if (phase != BarPhase.Hidden) Render(); });
    }

    void Render()
    {
        if (!IsHandleCreated) return;
        float s = Dpi;
        using var font = new Font(FontName, 13f * s, FontStyle.Regular, GraphicsUnit.Pixel);
        int h = (int)(40 * s);
        int w = phase switch
        {
            BarPhase.Idle => (int)(56 * s),
            BarPhase.Listening => (int)(276 * s),
            BarPhase.Processing => Math.Min((int)(560 * s), (int)(58 * s + MeasureText(message, font) + 34 * s)),
            _ => Math.Min((int)(560 * s), (int)(58 * s + MeasureText(message, font))),
        };
        int idleH = (int)(10 * s);
        if (phase == BarPhase.Idle) h = idleH;

        // Balken weich zum Ziel gleiten lassen (Zeitkonstante ~60 ms)
        var history = new float[levels.Length];
        for (int i = 0; i < history.Length; i++) history[i] = levels[(levelIndex + i) % levels.Length];
        var target = new float[Bars];
        BarTargets(history, target);
        double now = KeyboardHook.Clock.Elapsed.TotalSeconds, dt = Math.Clamp(now - lastFrame, 0, 0.1);
        lastFrame = now;
        float k = (float)(1 - Math.Exp(-dt * 16));
        for (int i = 0; i < Bars; i++) shown[i] += (target[i] - shown[i]) * k;

        // Knöpfe rechts (Glas-Koordinaten): beim Zuhören ■ und ✕, beim Schreiben nur ✕
        float bd = 24 * s, by = (h - bd) / 2f;
        cancelRect = phase is BarPhase.Listening or BarPhase.Processing ? new RectangleF(w - bd - 8 * s, by, bd, bd) : RectangleF.Empty;
        stopRect = phase == BarPhase.Listening ? new RectangleF(cancelRect.X - bd - 6 * s, by, bd, bd) : RectangleF.Empty;

        int m = (int)(14 * s);
        margin = m;
        var area = System.Windows.Forms.Screen.FromPoint(System.Windows.Forms.Cursor.Position).WorkingArea;
        int x = area.Left + (area.Width - w) / 2;
        int y = area.Bottom - h - (int)(22 * s);
        // Hervorhebung aus der Mausposition – so verschwindet sie auch, wenn die Maus die Leiste verlässt
        var mouse = System.Windows.Forms.Cursor.Position;
        var local = new PointF(mouse.X - x, mouse.Y - y);
        hover = stopRect.Contains(local) ? 1 : cancelRect.Contains(local) ? 2 : 0;

        using var bmp = new Bitmap(w + 2 * m, h + 2 * m, PixelFormat.Format32bppArgb);
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            g.Clear(Color.Transparent);
            // Weicher Schatten: viele leicht größere, fast durchsichtige Pillen, etwas nach unten versetzt
            if (phase != BarPhase.Idle)
            {
                for (int i = m; i >= 1; i--)
                {
                    float f = 1 - (float)i / (m + 1);
                    using var sh = Pill(new RectangleF(m - i, m - i + 3 * s, w + 2 * i, h + 2 * i));
                    using var sb = new SolidBrush(Color.FromArgb((int)(14 * f * f), 0, 0, 0));
                    g.FillPath(sb, sh);
                }
            }
            g.TranslateTransform(m, m);
            using var pill = Pill(new RectangleF(0.5f, 0.5f, w - 1, h - 1));
            // Dunkles Glas mit feinem hellem Rand (weiß 10 %)
            int alpha = phase == BarPhase.Idle ? 150 : 238;
            using (var bg = new LinearGradientBrush(new RectangleF(0, 0, w, h + 1), Color.FromArgb(alpha, 30, 30, 36), Color.FromArgb(alpha, 14, 14, 18), 90f))
                g.FillPath(bg, pill);
            using (var pen = new Pen(Color.FromArgb(phase == BarPhase.Idle ? 36 : 26, 255, 255, 255), 1f))
                g.DrawPath(pen, pill);
            if (phase != BarPhase.Idle) DrawContent(g, w, h, s, font);
        }
        Blit(bmp, x - m, y - m);
    }

    /// <summary>Ziele der Balken aus dem Pegelverlauf (älteste … neueste): der neueste Pegel in der Mitte,
    /// ältere wandern symmetrisch nach außen – ruhig wie eine Welle, statt eines Laufbands.</summary>
    internal static void BarTargets(float[] history, float[] dst)
    {
        if (history.Length == 0) { Array.Clear(dst); return; }
        double mid = (dst.Length - 1) / 2.0;
        for (int i = 0; i < dst.Length; i++)
        {
            int age = Math.Min((int)Math.Abs(i - mid), history.Length - 1);
            // Mit dem Nachbarn mischen – weicher Verlauf statt Zacken
            float a = history[history.Length - 1 - age];
            float b = history[history.Length - 1 - Math.Min(age + 1, history.Length - 1)];
            dst[i] = Math.Clamp(0.65f * a + 0.35f * b, 0f, 1f);
        }
    }

    void DrawContent(Graphics g, int w, int h, float s, Font font)
    {
        float cy = h / 2f;
        float left = 16 * s;
        var accent = command ? Color.FromArgb(184, 153, 255) : Color.FromArgb(255, 69, 58);
        double t = KeyboardHook.Clock.Elapsed.TotalSeconds;
        switch (phase)
        {
            case BarPhase.Listening:
            {
                // Aufnahme-Punkt (rot, im Command Mode violett) mit sanft auslaufendem Ring – die einzige Akzentfarbe
                float dotCx = left + 4 * s;
                double ph = t * 0.8 % 1.0;
                float ring = (float)(4 * s + ph * 5 * s);
                using (var rb = new SolidBrush(Color.FromArgb((int)((1 - ph) * 72), accent)))
                    g.FillEllipse(rb, dotCx - ring, cy - ring, ring * 2, ring * 2);
                using (var b = new SolidBrush(accent)) g.FillEllipse(b, dotCx - 4 * s, cy - 4 * s, 8 * s, 8 * s);

                // Dauer rechts vor den Knöpfen; Platz fürs Schloss ist immer reserviert (nichts verrutscht)
                double secs = t - startedAt;
                string label = $"{(int)secs / 60}:{(int)secs % 60:00}";
                float lw = MeasureText(label, font);
                float lx = stopRect.X - lw - 10 * s;

                // Wellenform: breite, runde Balken, Mitte höher gewichtet; in der Stille eine ruhig atmende Linie
                float bw = 3 * s, gap = 2.5f * s, minH = 3 * s, maxH = h - 16 * s;
                float waveW = Bars * bw + (Bars - 1) * gap;
                float regionL = left + 16 * s, regionR = lx - 26 * s;
                float bx = regionL + Math.Max(0, (regionR - regionL - waveW) / 2);
                double mid = (Bars - 1) / 2.0;
                var tint = command ? Color.FromArgb(230, 200, 180, 255) : Color.FromArgb(230, 255, 255, 255);
                using (var bar = new SolidBrush(tint))
                {
                    for (int i = 0; i < Bars; i++)
                    {
                        double d = Math.Abs(i - mid) / mid;
                        double env = 0.45 + 0.55 * Math.Cos(d * Math.PI / 2);
                        double v = Math.Clamp(shown[i], 0, 1);
                        double breath = 1.2 * s * (0.5 + 0.5 * Math.Sin(t * 2.4 - d * 3)) * (1 - v);
                        float bh = (float)(minH + breath + v * env * (maxH - minH));
                        using var path = Pill(new RectangleF(bx + i * (bw + gap), cy - bh / 2, bw, bh));
                        g.FillPath(bar, path);
                    }
                }
                // Segoe UI hat gleich breite Ziffern – die Zeit springt nicht
                DrawText(g, label, font, lx, cy, Color.FromArgb(153, 255, 255, 255));
                if (handsFree) DrawLock(g, lx - 13 * s, cy, s, Color.FromArgb(153, 255, 255, 255));
                DrawButtons(g, s);
                break;
            }
            case BarPhase.Processing:
            {
                for (int i = 0; i < 3; i++)
                {
                    double a = Math.Max(0, Math.Sin(t * 6 - i * 0.8));
                    // Weiß beim Schreiben (Rot heißt „nimmt auf“), violett im Command Mode
                    var c = command ? Color.FromArgb((int)((0.5 + 0.5 * a) * 255), accent) : Color.FromArgb((int)((0.45 + 0.5 * a) * 255), 255, 255, 255);
                    using var b = new SolidBrush(c);
                    float r = 2.6f * s, cx = left + 3 * s + i * 8.5f * s, y0 = cy - 2 * s * (float)a;
                    g.FillEllipse(b, cx - r, y0 - r, 2 * r, 2 * r);
                }
                DrawText(g, message, font, left + 32 * s, cy, Color.FromArgb(235, 255, 255, 255));
                DrawButtons(g, s);
                break;
            }
            case BarPhase.Done:
            case BarPhase.Error:
            {
                bool ok = phase == BarPhase.Done;
                var c = ok ? Color.FromArgb(48, 209, 88) : Color.FromArgb(255, 166, 10);
                using (var b = new SolidBrush(c)) g.FillEllipse(b, left, cy - 8 * s, 16 * s, 16 * s);
                using (var pen = new Pen(ok ? Color.White : Color.FromArgb(26, 20, 5), 1.9f * s) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round })
                {
                    if (ok)
                        g.DrawLines(pen, new[] { new PointF(left + 4.6f * s, cy + 0.2f * s), new PointF(left + 7.2f * s, cy + 2.8f * s), new PointF(left + 11.6f * s, cy - 2.8f * s) });
                    else
                    {
                        g.DrawLine(pen, left + 8 * s, cy - 4.2f * s, left + 8 * s, cy + 0.8f * s);
                        g.DrawLine(pen, left + 8 * s, cy + 3.8f * s, left + 8 * s, cy + 3.9f * s);
                    }
                }
                DrawText(g, message, font, left + 26 * s, cy, Color.FromArgb(235, 255, 255, 255), w - 50 * s);
                break;
            }
        }
    }

    /// <summary>Kleines Schloss (freihändig): Bügel + Körper, links bei x, mittig zu cy.</summary>
    static void DrawLock(Graphics g, float x, float cy, float s, Color c)
    {
        using (var pen = new Pen(c, 1.4f * s))
            g.DrawArc(pen, x + 1.6f * s, cy - 3.6f * s, 4.8f * s, 4.8f * s, 180, 180);
        using var body = new GraphicsPath();
        float bx = x + 0.6f * s, by = cy - 1.2f * s, bw = 6.8f * s, bh = 5.4f * s, d = 2.4f * s;
        body.AddArc(bx, by, d, d, 180, 90);
        body.AddArc(bx + bw - d, by, d, d, 270, 90);
        body.AddArc(bx + bw - d, by + bh - d, d, d, 0, 90);
        body.AddArc(bx, by + bh - d, d, d, 90, 90);
        body.CloseFigure();
        using var b = new SolidBrush(c);
        g.FillPath(b, body);
    }

    /// <summary>■ (Stopp) und ✕ (Abbrechen) als dezente runde Knöpfe (weiß 12 %, unter der Maus heller).</summary>
    void DrawButtons(Graphics g, float s)
    {
        if (!stopRect.IsEmpty)
        {
            using (var b = new SolidBrush(Color.FromArgb(hover == 1 ? 56 : 31, 255, 255, 255))) g.FillEllipse(b, stopRect);
            float q = 8 * s;
            using var sq = new GraphicsPath();
            var r = new RectangleF(stopRect.X + (stopRect.Width - q) / 2, stopRect.Y + (stopRect.Height - q) / 2, q, q);
            float rad = 1.8f * s;
            sq.AddArc(r.X, r.Y, rad * 2, rad * 2, 180, 90);
            sq.AddArc(r.Right - rad * 2, r.Y, rad * 2, rad * 2, 270, 90);
            sq.AddArc(r.Right - rad * 2, r.Bottom - rad * 2, rad * 2, rad * 2, 0, 90);
            sq.AddArc(r.X, r.Bottom - rad * 2, rad * 2, rad * 2, 90, 90);
            sq.CloseFigure();
            using var white = new SolidBrush(Color.FromArgb(242, 255, 255, 255));
            g.FillPath(white, sq);
        }
        if (!cancelRect.IsEmpty)
        {
            using (var b = new SolidBrush(Color.FromArgb(hover == 2 ? 56 : 31, 255, 255, 255))) g.FillEllipse(b, cancelRect);
            float cx = cancelRect.X + cancelRect.Width / 2, cy = cancelRect.Y + cancelRect.Height / 2, a = 3.6f * s;
            using var pen = new Pen(Color.FromArgb(217, 255, 255, 255), 1.7f * s) { StartCap = LineCap.Round, EndCap = LineCap.Round };
            g.DrawLine(pen, cx - a, cy - a, cx + a, cy + a);
            g.DrawLine(pen, cx - a, cy + a, cx + a, cy - a);
        }
    }

    static void DrawText(Graphics g, string text, Font font, float x, float cy, Color color, float maxWidth = float.MaxValue)
    {
        using var b = new SolidBrush(color);
        var size = g.MeasureString(text, font, PointF.Empty, StringFormat.GenericTypographic);
        if (size.Width > maxWidth)
        {
            // Lange Fehlertexte (z. B. vom Server) mit „…“ kürzen, sonst laufen sie über den Rand der Leiste hinaus
            // (Flags ersetzen: mit LineLimit aus GenericTypographic zeichnet GDI+ in genau passender Höhe gar nichts)
            using var fmt = new StringFormat(StringFormat.GenericTypographic) { Trimming = StringTrimming.EllipsisCharacter, FormatFlags = StringFormatFlags.NoWrap };
            g.DrawString(text, font, b, new RectangleF(x, cy - size.Height / 2, maxWidth, size.Height), fmt);
            return;
        }
        g.DrawString(text, font, b, x, cy - size.Height / 2, StringFormat.GenericTypographic);
    }

    static float MeasureText(string text, Font font)
    {
        using var bmp = new Bitmap(1, 1);
        using var g = Graphics.FromImage(bmp);
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        return g.MeasureString(text, font, PointF.Empty, StringFormat.GenericTypographic).Width;
    }

    static string? fontName;
    static string FontName
    {
        get
        {
            if (fontName != null) return fontName;
            using var fonts = new InstalledFontCollection();
            return fontName = fonts.Families.Any(f => f.Name == "Segoe UI Variable Text") ? "Segoe UI Variable Text" : "Segoe UI";
        }
    }

    static GraphicsPath Pill(RectangleF r)
    {
        var p = new GraphicsPath();
        float d = Math.Min(r.Width, r.Height);
        if (d <= 0) { p.AddRectangle(r); return p; }
        p.AddArc(r.X, r.Y, d, d, 90, 180);
        p.AddArc(r.Right - d, r.Y, d, d, 270, 180);
        p.CloseFigure();
        return p;
    }

    void Blit(Bitmap bmp, int x, int y)
    {
        IntPtr screen = GetDC(IntPtr.Zero);
        IntPtr mem = CreateCompatibleDC(screen);
        IntPtr hbmp = bmp.GetHbitmap(Color.FromArgb(0));
        IntPtr old = SelectObject(mem, hbmp);
        try
        {
            var size = new SIZE(bmp.Width, bmp.Height);
            var src = new POINT(0, 0);
            var dst = new POINT(x, y);
            var blend = new BLENDFUNCTION { BlendOp = AC_SRC_OVER, SourceConstantAlpha = 255, AlphaFormat = AC_SRC_ALPHA };
            UpdateLayeredWindow(Handle, screen, ref dst, ref size, mem, ref src, 0, ref blend, ULW_ALPHA);
        }
        finally
        {
            SelectObject(mem, old);
            DeleteObject(hbmp);
            DeleteDC(mem);
            ReleaseDC(IntPtr.Zero, screen);
        }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing) { anim.Dispose(); hide.Dispose(); }
        base.Dispose(disposing);
    }
}
