using System.Drawing;
using System.Windows.Forms;
using Microsoft.Win32;

namespace Fluester.Windows.Ui;

/// <summary>Farben und Schriften passend zum Windows-Design (hell/dunkel), angelehnt an Windows 11.</summary>
static class Theme
{
    public static bool Dark
    {
        get
        {
            try
            {
                using var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
                return k?.GetValue("AppsUseLightTheme") is int v && v == 0;
            }
            catch { return false; }
        }
    }

    public static Color Window => Dark ? Color.FromArgb(32, 32, 32) : Color.FromArgb(243, 243, 243);
    public static Color Card => Dark ? Color.FromArgb(43, 43, 43) : Color.White;
    public static Color Sidebar => Dark ? Color.FromArgb(28, 28, 28) : Color.FromArgb(235, 235, 238);
    public static Color Text => Dark ? Color.FromArgb(240, 240, 240) : Color.FromArgb(26, 26, 26);
    public static Color Secondary => Dark ? Color.FromArgb(170, 170, 170) : Color.FromArgb(96, 96, 96);
    public static Color Border => Dark ? Color.FromArgb(60, 60, 60) : Color.FromArgb(222, 222, 222);
    public static Color Accent => Color.FromArgb(91, 61, 214);       // Violett aus dem App-Symbol
    public static Color AccentHover => Color.FromArgb(111, 84, 230);
    public static Color Selected => Dark ? Color.FromArgb(55, 55, 60) : Color.FromArgb(221, 221, 228);
    public static Color Good => Color.FromArgb(52, 199, 89);
    public static Color Warn => Color.FromArgb(255, 159, 10);

    static string? family;
    public static string Family
    {
        get
        {
            if (family != null) return family;
            using var fonts = new System.Drawing.Text.InstalledFontCollection();
            return family = fonts.Families.Any(f => f.Name == "Segoe UI Variable Text") ? "Segoe UI Variable Text" : "Segoe UI";
        }
    }

    public static Font Body => new(Family, 10f);
    public static Font Small => new(Family, 9f);
    public static Font Bold => new(Family, 10f, FontStyle.Bold);
    public static Font Title => new(Family.Replace(" Text", " Display"), 20f, FontStyle.Bold);
    public static Font Heading => new(Family, 12.5f, FontStyle.Bold);

    /// <summary>Formular einfärben, dunkle Titelleiste setzen.</summary>
    public static void Apply(Form f)
    {
        f.BackColor = Window;
        f.ForeColor = Text;
        f.Font = Body;
        f.HandleCreated += (_, _) => Native.UseDarkTitleBar(f.Handle, Dark);
    }

    public static Button PrimaryButton(string text)
    {
        var b = new Button
        {
            Text = text, AutoSize = true, FlatStyle = FlatStyle.Flat, BackColor = Accent, ForeColor = Color.White,
            Font = Bold, Padding = new Padding(14, 5, 14, 5), Cursor = Cursors.Hand,
        };
        b.FlatAppearance.BorderSize = 0;
        b.FlatAppearance.MouseOverBackColor = AccentHover;
        return b;
    }

    public static Button SecondaryButton(string text)
    {
        var b = new Button
        {
            Text = text, AutoSize = true, FlatStyle = FlatStyle.Flat, BackColor = Card, ForeColor = Text,
            Padding = new Padding(10, 3, 10, 3), Cursor = Cursors.Hand,
        };
        b.FlatAppearance.BorderColor = Border;
        b.FlatAppearance.MouseOverBackColor = Selected;
        return b;
    }

    /// <summary>Dunkles Kontextmenü (Tray).</summary>
    public sealed class MenuRenderer : ToolStripProfessionalRenderer
    {
        // Farben beim Erzeugen festhalten: Theme.Dark wird bei jedem Öffnen neu gelesen und ein neuer Renderer gesetzt
        readonly Color card = Card, text = Text, secondary = Secondary, border = Border, hover;

        public MenuRenderer() : base(new MenuColors())
        {
            RoundedEdges = false;
            hover = Dark ? Color.FromArgb(61, 61, 61) : Color.FromArgb(235, 235, 235);
        }

        protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e)
        {
            using var b = new SolidBrush(card);
            e.Graphics.FillRectangle(b, e.AffectedBounds);
        }

        // Rand zeichnet Windows 11 selbst (DWM, rund); auf Windows 10 eine feine Linie
        protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e)
        {
            if (Environment.OSVersion.Version.Build >= 22000) return;
            using var p = new Pen(border);
            var r = e.AffectedBounds;
            e.Graphics.DrawRectangle(p, r.X, r.Y, r.Width - 1, r.Height - 1);
        }

        protected override void OnRenderImageMargin(ToolStripRenderEventArgs e)
        {
            using var b = new SolidBrush(card);
            e.Graphics.FillRectangle(b, e.AffectedBounds);
        }

        protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
        {
            if (!e.Item.Selected || !e.Item.Enabled) return;
            var r = new Rectangle(4, 1, e.Item.Width - 8, e.Item.Height - 2);
            e.Graphics.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            using var path = Rounded(r, 4);
            using var b = new SolidBrush(hover);
            e.Graphics.FillPath(b, path);
        }

        protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e)
        {
            int y = e.Item.Height / 2;
            using var p = new Pen(border);
            e.Graphics.DrawLine(p, 1, y, e.Item.Width - 2, y);
        }

        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
        {
            // Überschriften/Infozeilen (ToolStripLabel) behalten ihre Farbe, sonst Text bzw. grau wenn deaktiviert
            e.TextColor = e.Item is ToolStripLabel ? e.Item.ForeColor : e.Item.Enabled ? text : secondary;
            e.TextFormat |= TextFormatFlags.EndEllipsis;
            base.OnRenderItemText(e);
        }

        protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e)
        {
            e.ArrowColor = secondary;
            base.OnRenderArrow(e);
        }

        /// <summary>Häkchen selbst zeichnen – ohne Kästchen, wie unter Windows 11.</summary>
        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
        {
            var r = e.ImageRectangle;
            float cx = r.X + r.Width / 2f, cy = r.Y + r.Height / 2f, u = Math.Max(r.Width, 12) / 16f;
            e.Graphics.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            using var p = new Pen(text, 1.6f * u) { StartCap = System.Drawing.Drawing2D.LineCap.Round, EndCap = System.Drawing.Drawing2D.LineCap.Round };
            e.Graphics.DrawLines(p, new[] { new PointF(cx - 4.5f * u, cy), new PointF(cx - 1.5f * u, cy + 3f * u), new PointF(cx + 4.5f * u, cy - 3.5f * u) });
        }

        static System.Drawing.Drawing2D.GraphicsPath Rounded(Rectangle r, int radius)
        {
            int d = radius * 2;
            var path = new System.Drawing.Drawing2D.GraphicsPath();
            path.AddArc(r.X, r.Y, d, d, 180, 90);
            path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
            path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
            path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        sealed class MenuColors : ProfessionalColorTable
        {
            public override Color ToolStripDropDownBackground => Card;
            public override Color ImageMarginGradientBegin => Card;
            public override Color ImageMarginGradientMiddle => Card;
            public override Color ImageMarginGradientEnd => Card;
            public override Color MenuBorder => Border;
            public override Color MenuItemBorder => Color.Transparent;
            public override Color MenuItemSelected => Selected;
            public override Color MenuItemSelectedGradientBegin => Selected;
            public override Color MenuItemSelectedGradientEnd => Selected;
            public override Color SeparatorDark => Border;
            public override Color SeparatorLight => Border;
            public override Color CheckBackground => Card;
            public override Color CheckSelectedBackground => Card;
            public override Color CheckPressedBackground => Card;
        }
    }

    /// <summary>Kontextmenü im Windows-11-Stil einrichten: Renderer (hell/dunkel neu gelesen), Schrift, Abstände,
    /// runde Ecken – auch für alle Untermenüs. Nach dem Befüllen aufrufen.</summary>
    public static void StyleMenu(ToolStripDropDownMenu menu)
    {
        var renderer = new MenuRenderer();
        var font = Body;
        Style(menu, renderer, font);
    }

    static void Style(ToolStripDropDownMenu dd, ToolStripRenderer renderer, Font font)
    {
        dd.Renderer = renderer;
        dd.Font = font;
        dd.BackColor = Card;
        dd.Padding = new Padding(0, 4, 0, 4);
        bool checks = false;
        foreach (ToolStripItem item in dd.Items)
        {
            if (item is ToolStripMenuItem { Checked: true } or ToolStripMenuItem { CheckOnClick: true }) checks = true;
            if (item is ToolStripSeparator sep) { sep.Margin = new Padding(0, 3, 0, 3); continue; }
            item.Padding = item is ToolStripLabel ? new Padding(6, 4, 8, 2) : new Padding(4, 6, 8, 6);
            if (item is ToolStripMenuItem mi && mi.HasDropDownItems && mi.DropDown is ToolStripDropDownMenu sub)
                Style(sub, renderer, font);
        }
        // Kein grauer Bildrand-Streifen; Platz fürs Häkchen nur, wo es Häkchen gibt
        dd.ShowImageMargin = false;
        dd.ShowCheckMargin = checks;
        if (!dd.IsHandleCreated) dd.HandleCreated += (_, _) => Native.RoundCorners(dd.Handle, Border);
        else Native.RoundCorners(dd.Handle, Border);
        // Fenster von Untermenüs entstehen erst beim Aufklappen
        dd.Opened -= RoundOnOpen;
        dd.Opened += RoundOnOpen;
    }

    static void RoundOnOpen(object? sender, EventArgs e)
    {
        if (sender is ToolStripDropDown d && d.IsHandleCreated) Native.RoundCorners(d.Handle, Border);
    }
}
