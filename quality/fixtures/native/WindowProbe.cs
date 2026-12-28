using System;
using System.Drawing;
using System.Threading;
using System.Windows.Forms;

sealed class WindowProbe : Form {
    protected override bool ShowWithoutActivation { get { return true; } }

    static Color Marker(string kind) {
        if (kind == "sibling-main") return Color.Firebrick;
        if (kind == "sibling-modal") return Color.Navy;
        return kind == "modal" ? Color.DarkOrchid : Color.Teal;
    }

    WindowProbe(string kind, string initial) {
        Text = "Sdable window probe";
        BackColor = Marker(initial == "fixture" ? kind : "sibling-" + kind);
        ShowInTaskbar = false;
        var edit = new TextBox { Name = "ProbeField", Text = initial, Dock = DockStyle.Top };
        var button = new Button { Text = "Confirm", Dock = DockStyle.Bottom };
        button.Click += delegate { Console.WriteLine("confirmed"); };
        edit.TextChanged += delegate {
            if (edit.Text == "sdable-hold" && initial == "fixture") {
                // Deliberately block a real UIA call after delivery, before acknowledgement.
                System.IO.File.WriteAllText(System.IO.Path.Combine(AppDomain.CurrentDomain.BaseDirectory, kind + ".pending"), "");
                Thread.Sleep(5000);
                return;
            }
            Console.WriteLine(edit.Text == "sdable-probe" ? "matched" : "changed");
        };
        Controls.Add(edit);
        Controls.Add(button);
        Shown += delegate { Console.WriteLine(kind + " " + Handle.ToInt64()); };
    }

    [STAThread]
    static void Main(string[] args) {
        if (args.Length == 2) {
            using (var image = new Bitmap(args[1])) {
                foreach (int x in new int[] { 3, 5, 7 })
                    foreach (int y in new int[] { 4, 5, 6 })
                        if (image.GetPixel(image.Width * x / 10, image.Height * y / 10).ToArgb() != Marker(args[0]).ToArgb())
                            Environment.Exit(2);
            }
            return;
        }
        var main = new WindowProbe("main", args[0]);
        main.Shown += delegate {
            new Thread(() => {
                while (Console.ReadLine() == "modal") {
                    main.BeginInvoke(new Action(() => {
                        using (var dialog = new WindowProbe("modal", args[0])) dialog.ShowDialog(main);
                    }));
                }
                Environment.Exit(0);
            }) { IsBackground = true }.Start();
        };
        using (var timeout = new System.Threading.Timer(_ => Environment.Exit(1), null, 60000, Timeout.Infinite))
            Application.Run(main);
    }
}
