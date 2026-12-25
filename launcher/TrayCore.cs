// The logo of OptiEleven as the memory gauge and the button of the window next to the clock. The ring fills from the bottom with the memory in
// use, and freeing it makes the 11 take off through the gap of the ring with everything that was floating inside. It comes back when it ends.
// Everything is drawn here from the time of the clock, so a frame depends only on the seconds given to Frame().
using System;
using System.Globalization;
using System.Windows;
using System.Windows.Media;

public class Core : FrameworkElement {
    const double U = 4.3, R = 22 * U, Open = 135;   // pixels per unit of docs/logo.svg (64 x 64), the ring, and half of its arc in degrees
    const double Crouch = 0.26, Fly = 2600, Down = 0.62;   // seconds before the take-off, pixels per second squared, seconds of the way back
    const int Dots = 46;
    public bool Still;      // the animations of Windows are off: only the numbers change
    public bool Hover;
    public string Note = "";
    public Color Accent, Bright, Ink, Ink2, Track, Hot;
    double level, shown = -1, now, launch = -1, land = -1, hover;
    readonly double[] seed = new double[Dots * 4];

    public Core() {
        var r = new Random(11);
        for (int i = 0; i < seed.Length; i++) seed[i] = r.NextDouble();
        Height = 288; ClipToBounds = false;
    }
    public bool Flying { get { return launch >= 0 && land < 0; } }
    public double Shown { get { return shown; } }
    public void SetLevel(double v) { level = Math.Max(0, Math.Min(1, v)); if (shown < 0 || Still) shown = level; }
    public void Launch() { if (!Still) { launch = now; land = -1; } }
    // it never lands before it has left
    public void Land() { if (launch >= 0 && land < 0) land = Math.Max(now, launch + 1.1); }

    // seconds since the window opened. True while something faster than breathing is moving
    public bool Frame(double t) {
        double d = Math.Max(0, Math.Min(0.1, t - now)); now = t;
        shown += (level - shown) * (1 - Math.Exp(-d * 5));
        if (Math.Abs(level - shown) < 0.0005) shown = level;
        hover += ((Hover ? 1 : 0) - hover) * (1 - Math.Exp(-d * 12));
        if (land >= 0 && now > land + 1.6) launch = land = -1;
        InvalidateVisual();
        return launch >= 0 || shown != level || (hover > 0.01 && hover < 0.99);
    }

    static double Clamp(double v) { return v < 0 ? 0 : v > 1 ? 1 : v; }
    static double Smooth(double v) { v = Clamp(v); return v * v * (3 - 2 * v); }
    static Color Mix(Color a, Color b, double k) { return Color.FromRgb((byte)(a.R + (b.R - a.R) * k), (byte)(a.G + (b.G - a.G) * k), (byte)(a.B + (b.B - a.B) * k)); }
    static Brush Fill(Color c, double alpha) { var b = new SolidColorBrush(Color.FromArgb((byte)(255 * Clamp(alpha)), c.R, c.G, c.B)); b.Freeze(); return b; }
    static Pen Line(Brush b, double width) { var p = new Pen(b, width) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round, LineJoin = PenLineJoin.Round }; p.Freeze(); return p; }

    double cx, cy;
    // degrees from the bottom of the ring: positive up the right side, negative up the left one
    Point At(double deg, double r) { double a = deg * Math.PI / 180; return new Point(cx + r * Math.Sin(a), cy + r * Math.Cos(a)); }
    void Arc(DrawingContext dc, Pen pen, double from, double to) {
        var g = new StreamGeometry();
        using (var c = g.Open()) { c.BeginFigure(At(from, R), false, false); c.ArcTo(At(to, R), new Size(R, R), 0, Math.Abs(to - from) > 180, to > from ? SweepDirection.Counterclockwise : SweepDirection.Clockwise, true, false); }
        g.Freeze(); dc.DrawGeometry(null, pen, g);
    }
    // where a dot is on its way out, from the inside of the ring to one of the two bars and up
    Point Way(int i, double q) {
        double a = (seed[i * 4] - 0.5) * 250, side = seed[i * 4 + 1] < 0.5 ? -6.5 : 6.5;
        Point s = At(a, R * (0.45 + 0.42 * seed[i * 4 + 2])), m = new Point(cx + side * U * 0.8, cy + 9 * U), e = new Point(cx + side * U + (seed[i * 4 + 3] - 0.5) * 9, -30);
        q = Math.Pow(q, 1.9); double p = 1 - q;
        return new Point(p * p * s.X + 2 * p * q * m.X + q * q * e.X, p * p * s.Y + 2 * p * q * m.Y + q * q * e.Y);
    }

    protected override void OnRender(DrawingContext dc) {
        cx = ActualWidth / 2; cy = 34 * U + 22;
        double up = launch < 0 ? -1 : now - launch, back = land < 0 || now < land ? -1 : now - land;
        double flight = launch < 0 ? 0 : Smooth((up - 0.12) / 0.3) * (back < 0 ? 1 : 1 - Smooth(back / 0.35));   // how much it is flying: 0 at rest, 1 on its way
        double breath = Still ? 0 : Math.Sin(now * 1.5);
        Color main = Mix(Accent, Hot, Smooth((shown - 0.82) / 0.1));

        dc.DrawRectangle(Brushes.Transparent, null, new Rect(0, 0, ActualWidth, ActualHeight));   // all of it can be clicked
        var glow = new RadialGradientBrush(Color.FromArgb((byte)(255 * (0.20 + 0.03 * breath + 0.10 * hover + 0.16 * flight)), main.R, main.G, main.B), Color.FromArgb(0, main.R, main.G, main.B)); glow.Freeze();
        dc.DrawEllipse(glow, null, new Point(cx, cy), R * 1.72, R * 1.72);

        // the ring and the memory in use
        Arc(dc, Line(Fill(Track, 1), 4.4 * U), -Open, Open);
        double h = Math.Max(1, shown * Open);
        var g = new LinearGradientBrush(Mix(main, Bright, 0.55), main, 90) { MappingMode = BrushMappingMode.Absolute, StartPoint = new Point(0, cy - R), EndPoint = new Point(0, cy + R) }; g.Freeze();
        Arc(dc, Line(g, 4.4 * U), -h, h);
        // while it works, light runs up both sides to the gap
        if (flight > 0) for (int w = 0; w < 2; w++) {
            double head = ((up * 0.9 + w * 0.5) % 1) * (Open + 34);
            for (int s = 0; s < 9; s++) {
                double a = head - s * 4, b = a - 4; if (a > Open || b < 0) continue;
                var p = new Pen(Fill(Bright, flight * 0.75 * (1 - s / 9.0)), 4.4 * U * (1 - s * 0.05)) { StartLineCap = PenLineCap.Flat, EndLineCap = s == 0 ? PenLineCap.Round : PenLineCap.Flat }; p.Freeze(); Arc(dc, p, b, a); Arc(dc, p, -b, -a);
            }
        }
        // when it lands, the ring rings
        if (back > 0.4) { double k = Clamp((back - 0.4) / 0.8); if (k < 1) dc.DrawEllipse(null, Line(Fill(Bright, 0.55 * (1 - k)), 2.5 * (1 - k) + 0.5), new Point(cx, cy), R + 12 + 46 * (1 - (1 - k) * (1 - k)), R + 12 + 46 * (1 - (1 - k) * (1 - k))); }

        // what fills the memory: it floats, as much of it as memory in use, and leaves with the 11
        for (int i = 0; i < Dots; i++) {
            double size = 1.1 + 1.7 * seed[i * 4 + 3];
            if (flight < 1) {
                double turn = seed[i * 4] * 360 + (Still ? 0 : now * (4 + 9 * seed[i * 4 + 1])), far = R * (0.30 + 0.52 * seed[i * 4 + 2]);
                double here = Clamp(shown * Dots - i) * (1 - flight) * (0.22 + 0.2 * seed[i * 4 + 1]);
                if (here > 0.01) dc.DrawEllipse(Fill(Bright, here), null, At(turn, far), size, size);
            }
            if (flight > 0) {
                double q = (up * (0.85 + 0.5 * seed[i * 4 + 3]) + seed[i * 4 + 1] * 3.7) % 1, a = flight * Math.Min(1, q * 5) * 0.85;
                dc.DrawLine(Line(Fill(i % 3 == 0 ? Ink : Bright, a), size * 1.5), Way(i, q), Way(i, Math.Max(0, q - 0.05)));
            }
        }

        // the 11
        for (int i = 0; i < 2; i++) {
            double x = cx + (i == 0 ? -4.5 : 8.5) * U, dy = (breath * 0.35 - 0.7 * hover) * U, stretch = 1, trail = 0, seen = 1;
            if (back >= 0) {   // from above, a little too far, and up to its place
                double k = Clamp((back - i * 0.07) / Down) - 1; dy = (cy + 40) * k * k * (1.8 * k + 0.8); stretch = 1 + 0.5 * Clamp(-k); trail = 90 * Clamp(-k * 1.4) * (k < -0.02 ? 1 : 0);
                if (back - i * 0.07 < 0) seen = 0;
            }
            else if (up >= 0) {
                double t = up - Crouch - i * 0.08;
                if (t < 0) { double k = Smooth(up / Crouch); dy = 0.9 * U * k; stretch = 1 - 0.13 * k; }
                else {
                    dy = 0.9 * U - Fly * t * t / 2; double v = Fly * t; stretch = 1 + Math.Min(1.1, v / 1100); trail = Math.Min(190, v * 0.17);
                    if (dy < -(cy + 60)) seen = 0;
                    // the light it leaves where it has passed
                    double left = 1 - Clamp((t - 0.25) / 0.5);
                    if (left > 0) { var b = new LinearGradientBrush(Color.FromArgb(0, Bright.R, Bright.G, Bright.B), Color.FromArgb((byte)(120 * left * Clamp(t / 0.12)), Bright.R, Bright.G, Bright.B), 90); b.Freeze(); dc.DrawRoundedRectangle(b, null, new Rect(x - 1.9 * U, -30, 3.8 * U, Math.Max(1, cy + 30 + 2 * U)), 8, 8); }
                }
            }
            if (seen == 0) continue;
            double foot = cy - 3 * U + dy, top = foot - 22.5 * U * stretch;   // it stretches up, never over the number
            if (trail > 1) {
                bool rising = back < 0; double y = rising ? foot : top - trail;
                var b = new LinearGradientBrush(Color.FromArgb((byte)(rising ? 210 : 0), Bright.R, Bright.G, Bright.B), Color.FromArgb((byte)(rising ? 0 : 170), Bright.R, Bright.G, Bright.B), 90); b.Freeze();
                dc.DrawRoundedRectangle(b, null, new Rect(x - 2.2 * U, y, 4.4 * U, trail), 9, 9);
            }
            var one = new StreamGeometry();
            using (var c = one.Open()) { c.BeginFigure(new Point(x - 4 * U, top + 4 * U), false, false); c.LineTo(new Point(x, top), true, true); c.LineTo(new Point(x, foot), true, true); }
            one.Freeze();
            dc.DrawGeometry(null, Line(Fill(Ink, 1), 4.6 * U), one);
        }

        Say(dc, Math.Round(shown * 100).ToString("0") + " %", 34, FontWeights.SemiBold, Ink, cy + 1.4 * U);
        Say(dc, Note, 12, FontWeights.Normal, Ink2, cy + 11.2 * U);
    }
    void Say(DrawingContext dc, string text, double size, FontWeight weight, Color color, double y) {
        var f = new FormattedText(text, CultureInfo.CurrentUICulture, FlowDirection.LeftToRight, new Typeface(new FontFamily("Segoe UI Variable Display, Segoe UI"), FontStyles.Normal, weight, FontStretches.Normal), size, Fill(color, 1), VisualTreeHelper.GetDpi(this).PixelsPerDip);
        dc.DrawText(f, new Point(cx - f.Width / 2, y));
    }
}
