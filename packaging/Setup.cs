using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

[assembly: AssemblyTitle("NEXORA Setup")]
[assembly: AssemblyProduct("NEXORA")]
[assembly: AssemblyVersion("1.0.5.0")]
[assembly: AssemblyFileVersion("1.0.5.0")]

internal sealed class Setup : Form {
    readonly Label status = new Label();
    readonly CheckBox desktop = new CheckBox();
    readonly Button action = new Button();
    readonly bool updating = File.Exists(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), @"Programs\NEXORA\NEXORA.exe"));
    bool installing;
    bool finished;

    Setup() {
        Text = "NEXORA Setup 1.0.5";
        ClientSize = new Size(420, 148);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        StartPosition = FormStartPosition.CenterScreen;
        MaximizeBox = false;
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        status.SetBounds(20, 20, 378, 42);
        status.Text = updating ? "Update NEXORA to 1.0.5 and keep your library, settings and play history." : "Install NEXORA 1.0.5 for your Windows account.";
        action.SetBounds(292, 95, 108, 32);
        action.Text = updating ? "Update" : "Install";
        action.Click += Next;
        desktop.SetBounds(20, 64, 280, 24);
        desktop.Text = "Add to desktop";
        desktop.Checked = Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\NEXORA\Installer", "DesktopShortcut", null) != null;
        Controls.Add(desktop);
        Controls.Add(status);
        Controls.Add(action);
        AcceptButton = action;
        FormClosing += delegate(object sender, FormClosingEventArgs e) {
            if (installing && e.CloseReason == CloseReason.UserClosing) {
                e.Cancel = true;
                status.Text = "Windows Installer is working. You can cancel in its progress window.";
            }
        };
    }
    async void Next(object sender, EventArgs e) {
        if (finished) { Close(); return; }
        if (installing) return;
        if (updating && Process.GetProcessesByName("NEXORA").Length > 0) {
            status.Text = "Close NEXORA, then click Update to continue.";
            return;
        }
        bool addDesktop = desktop.Checked;
        desktop.Enabled = false;
        installing = true;
        action.Enabled = false;
        status.Text = "Installing NEXORA. Follow the Windows Installer progress window.";
        try {
            int code = await Task.Run(() => Install(addDesktop));
            if (code == 0 || code == 3010) {
                finished = true;
                try {
                    string source = Path.GetDirectoryName(Application.ExecutablePath);
                    if (File.Exists(Path.Combine(source,"latest.json")))
                        Microsoft.Win32.Registry.SetValue(@"HKEY_CURRENT_USER\Software\NEXORA\Installer","ReleaseFolder",source);
                } catch (UnauthorizedAccessException) {} catch (IOException) {}
                status.Text = code == 0 ? "NEXORA is installed. Open it from the Start menu." : "Restart Windows to finish installing NEXORA.";
            } else {
                status.Text = code == 1602 ? "Installation canceled." : "Windows Installer could not finish (error " + code + ").";
            }
        } catch (Exception error) { status.Text = error.Message; }
        finally {
            installing = false;
            action.Enabled = true;
            desktop.Enabled = !finished;
            action.Text = finished ? "Finish" : "Retry";
            action.Focus();
        }
    }
    static int Install(bool addDesktop) {
        var folder = Path.Combine(Path.GetTempPath(), "NexoraSetup-" + Guid.NewGuid().ToString("N"));
        var package = Path.Combine(folder, "NEXORA.msi");
        Directory.CreateDirectory(folder);
        try {
            using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream("NEXORA.msi"))
            using (var file = new FileStream(package, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                input.CopyTo(file);
            }
            var options = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"msiexec.exe"),
                "/i \"" + package + "\" /qb /norestart " + (addDesktop ? "ADDLOCAL=Main,DesktopIcon" : "ADDLOCAL=Main REMOVE=DesktopIcon")) { UseShellExecute = false };
            using (var installer = Process.Start(options)) {
                installer.WaitForExit();
                return installer.ExitCode;
            }
        } finally {
            try { File.Delete(package); Directory.Delete(folder); }
            catch (IOException) {} catch (UnauthorizedAccessException) {}
        }
    }
    [STAThread] static void Main() {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Setup());
    }
}

