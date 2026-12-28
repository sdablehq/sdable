using System;
using System.Threading;
using System.Windows.Forms;

sealed class WindowProbe : Form {
    protected override bool ShowWithoutActivation { get { return true; } }

    WindowProbe(string kind) {
        Text = "Sdable window probe";
        ShowInTaskbar = false;
        var edit = new TextBox { Name = "ProbeField", Text = "fixture", Dock = DockStyle.Top };
        var button = new Button { Text = "Confirm", Dock = DockStyle.Bottom };
        button.Click += delegate { Console.WriteLine("confirmed"); };
        edit.TextChanged += delegate { Console.WriteLine(edit.Text == "sdable-probe" ? "matched" : "changed"); };
        Controls.Add(edit);
        Controls.Add(button);
        Shown += delegate { Console.WriteLine(kind + " " + Handle.ToInt64()); };
    }

    [STAThread]
    static void Main() {
        var main = new WindowProbe("main");
        main.Shown += delegate {
            new Thread(() => {
                while (Console.ReadLine() == "modal") {
                    main.BeginInvoke(new Action(() => {
                        using (var dialog = new WindowProbe("modal")) dialog.ShowDialog(main);
                    }));
                }
                Environment.Exit(0);
            }) { IsBackground = true }.Start();
        };
        using (var timeout = new System.Threading.Timer(_ => Environment.Exit(1), null, 60000, Timeout.Infinite))
            Application.Run(main);
    }
}
