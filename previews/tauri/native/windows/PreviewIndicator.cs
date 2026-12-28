using System;
using System.Diagnostics;
using System.IO;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

sealed class PreviewIndicator : Form {
    public sealed class Frame {
        public int version { get; set; }
        public Target target { get; set; }
        public string changeName { get; set; }
        public int[] watchPids { get; set; }
    }
    public sealed class Target {
        public uint pid { get; set; }
        public uint windowId { get; set; }
    }
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out RectangleBounds bounds);
    [StructLayout(LayoutKind.Sequential)]
    struct RectangleBounds { public int left, top, right, bottom; }

    readonly Frame frame;
    readonly IntPtr window;
    readonly Process[] owners;
    protected override bool ShowWithoutActivation { get { return true; } }

    PreviewIndicator(Frame first) {
        frame = first;
        window = new IntPtr((long)first.target.windowId);
        owners = Array.ConvertAll(first.watchPids, Process.GetProcessById);
        Text = "Sdable";
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.Manual;
        TopMost = true;
        ClientSize = new Size(360, 44);
        BackColor = Color.FromArgb(40, 33, 23);
        var label = new Label { Text = "Sdable \u00b7 Agent control   " + first.changeName,
            UseMnemonic = false, AutoEllipsis = true, ForeColor = Color.White,
            TextAlign = ContentAlignment.MiddleLeft, Dock = DockStyle.Fill, Padding = new Padding(12,0,0,0) };
        var stop = new Button { Text = "Stop", Dock = DockStyle.Right, Width = 76,
            FlatStyle = FlatStyle.Flat, BackColor = Color.FromArgb(255,193,96) };
        stop.Click += delegate { Close(); };
        Controls.Add(label);
        Controls.Add(stop);
        var timer = new System.Windows.Forms.Timer { Interval = 200 };
        timer.Tick += delegate { if (!Valid()) Close(); };
        FormClosed += delegate { timer.Dispose(); foreach (var owner in owners) owner.Dispose(); };
        if (!Valid()) throw new InvalidOperationException();
        Shown += delegate {
            BeginInvoke(new Action(delegate {
                Acknowledge(first);
                new Thread(ReadFrames) { IsBackground = true }.Start();
                timer.Start();
            }));
        };
    }

    bool Valid() {
        uint pid;
        RectangleBounds rect;
        if (GetWindowThreadProcessId(window, out pid) == 0 || pid != frame.target.pid ||
            !IsWindowVisible(window) || !IsWindowEnabled(window) || IsIconic(window) ||
            !GetWindowRect(window, out rect) || Array.Exists(owners, p => p.HasExited)) return false;
        var area = Screen.FromHandle(window).WorkingArea;
        var x = Math.Max(area.Left, Math.Min(area.Right - Width, rect.right - Width));
        var y = rect.top - Height >= area.Top ? rect.top - Height : Math.Min(rect.bottom, area.Bottom - Height);
        Location = new Point(x, Math.Max(area.Top, y));
        return true;
    }

    void Acknowledge(Frame next) {
        if (!Visible || !IsWindowVisible(Handle) || !Valid() || next.version != 1 ||
            next.target.windowId != frame.target.windowId || next.target.pid != frame.target.pid ||
            next.changeName != frame.changeName) { Close(); return; }
        Refresh();
        Output.WriteLine("{\"version\":1,\"ready\":true,\"windowId\":" + frame.target.windowId + "}");
        Output.Flush();
    }

    static readonly StreamReader Input = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false));
    static readonly StreamWriter Output = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false));
    static Frame ReadFrame() {
        var line = Input.ReadLine();
        return line == null ? null : new JavaScriptSerializer().Deserialize<Frame>(line);
    }
    void ReadFrames() {
        try {
            for (;;) {
                var next = ReadFrame();
                if (next == null) break;
                Invoke(new Action(() => Acknowledge(next)));
            }
        } catch (Exception) { Environment.Exit(1); }
        Environment.Exit(0);
    }
    [STAThread] static int Main() {
        try {
            Application.EnableVisualStyles();
            var first = ReadFrame();
            if (first == null || first.version != 1 || first.watchPids.Length != 2) return 1;
            Application.Run(new PreviewIndicator(first));
            return 0;
        } catch (Exception error) { Console.Error.WriteLine(error); return 1; }
    }
}
