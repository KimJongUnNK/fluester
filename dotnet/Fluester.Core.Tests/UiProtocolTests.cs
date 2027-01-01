using System.IO.Pipes;
using System.Text;
using System.Text.Json;
using Fluester.Engine;

namespace Fluester.Core.Tests;

/// <summary>Kanal zur Oberfläche (rust/IPC.md): Format, Fehler, Rahmen über eine echte Pipe.</summary>
public class UiProtocolTests
{
    sealed class FakeHost : IUiHost
    {
        public string AppVersion => "1.6.0";
        public string Os => "linux";
        public string? LastSecretProvider, LastSecretKey, OpenedPermission;
        public bool Reloaded, Unloaded, OnboardingFinished, UpdateInstalled;
        public double MicTestSeconds;
        public int CaptureTimeout;

        public Task<UiStatus> StatusAsync(CancellationToken ct) =>
            Task.FromResult(new UiStatus("idle", "Strg rechts", "Yeti", new[] { "Problem A" }, "Whisper lokal"));
        public Task ReloadSettingsAsync(CancellationToken ct) { Reloaded = true; return Task.CompletedTask; }
        public Task<IReadOnlyList<UiMic>> MicrophonesAsync(CancellationToken ct) =>
            Task.FromResult<IReadOnlyList<UiMic>>(new[] { new UiMic("", "Systemstandard", true, false), new UiMic("alsa_input.usb", "Yeti", true, false), new UiMic("bluez_input.x", "AirPods", false, true) });
        public Task<UiMicTest> MicTestAsync(string id, double seconds, CancellationToken ct) { MicTestSeconds = seconds; return Task.FromResult(new UiMicTest(0.5, 0.12346)); }
        public Task<UiKey> CaptureKeyAsync(int timeoutMs, CancellationToken ct)
        {
            CaptureTimeout = timeoutMs;
            return timeoutMs < 5000 ? throw new FluesterException("Keine Taste gedrückt") : Task.FromResult(new UiKey(183, "F13", "custom"));
        }
        public Task<UiCleanup> TryCleanupAsync(string text, CancellationToken ct) =>
            text == "kaputt" ? throw new InvalidOperationException("Absturz") : Task.FromResult(new UiCleanup(text.Trim() + ".", false, "KI nicht erreichbar"));
        public Task<IReadOnlyList<UiPermission>> PermissionsAsync(CancellationToken ct) =>
            Task.FromResult<IReadOnlyList<UiPermission>>(new[] { new UiPermission("keyboard", "Taste", false, "Hilfe", true) });
        public Task OpenPermissionAsync(string id, CancellationToken ct) { OpenedPermission = id; return Task.CompletedTask; }
        public Task<string> GetSecretAsync(string provider, CancellationToken ct) => Task.FromResult(provider == "groq" ? "gsk_123" : "");
        public Task SetSecretAsync(string provider, string key, CancellationToken ct) { LastSecretProvider = provider; LastSecretKey = key; return Task.CompletedTask; }
        public Task UnloadModelAsync(CancellationToken ct) { Unloaded = true; return Task.CompletedTask; }
        public Task<UiUpdate> CheckUpdateAsync(CancellationToken ct) => Task.FromResult(new UiUpdate("1.6.0", "1.7.0", true, "Neu"));
        public Task InstallUpdateAsync(CancellationToken ct) { UpdateInstalled = true; return Task.CompletedTask; }
        public Task OnboardingDoneAsync(CancellationToken ct) { OnboardingFinished = true; return Task.CompletedTask; }
    }

    static async Task<JsonElement> Ask(IUiHost host, string line)
    {
        var reply = await UiProtocol.HandleAsync(line, host);
        Assert.DoesNotContain('\n', reply);
        return JsonDocument.Parse(reply).RootElement;
    }

    [Fact]
    public async Task HelloAndStatus()
    {
        var host = new FakeHost();
        var hello = await Ask(host, """{"cmd":"hello","client":"fluester-ui","version":"0.1.0"}""");
        Assert.True(hello.GetProperty("ok").GetBoolean());
        Assert.Equal("1.6.0", hello.GetProperty("app").GetString());
        Assert.Equal("linux", hello.GetProperty("os").GetString());
        Assert.Equal(1, hello.GetProperty("protocol").GetInt32());

        var st = await Ask(host, """{"cmd":"status"}""");
        Assert.Equal("idle", st.GetProperty("state").GetString());
        Assert.Equal("Strg rechts", st.GetProperty("hotkeyLabel").GetString());
        Assert.Equal("Yeti", st.GetProperty("microphone").GetString());
        Assert.Equal("Problem A", st.GetProperty("problems")[0].GetString());
        Assert.Equal("Whisper lokal", st.GetProperty("engine").GetString());
    }

    [Fact]
    public async Task ErrorsAreFriendlyJson()
    {
        var host = new FakeHost();
        var unknown = await Ask(host, """{"cmd":"zaubern"}""");
        Assert.False(unknown.GetProperty("ok").GetBoolean());
        Assert.Equal("unbekannter Befehl", unknown.GetProperty("error").GetString());

        Assert.Equal("Ungültige Anfrage", (await Ask(host, "kein json")).GetProperty("error").GetString());
        Assert.Equal("Ungültige Anfrage", (await Ask(host, "[1,2]")).GetProperty("error").GetString());
        Assert.Equal("unbekannter Befehl", (await Ask(host, """{"cmd":5}""")).GetProperty("error").GetString());

        // FluesterException → Text wie er ist, alles andere mit „Fehler:“
        var key = await Ask(host, """{"cmd":"capture-key","timeoutMs":2000}""");
        Assert.Equal("Keine Taste gedrückt", key.GetProperty("error").GetString());
        var crash = await Ask(host, """{"cmd":"try-cleanup","text":"kaputt"}""");
        Assert.Equal("Fehler: Absturz", crash.GetProperty("error").GetString());
        Assert.False((await Ask(host, """{"cmd":"try-cleanup","text":"  "}""")).GetProperty("ok").GetBoolean());
    }

    [Theory]
    [InlineData("""{"cmd":"status","cmd":"hello"}""")]
    [InlineData("""{"cmd":"\ud800"}""")]
    public async Task MalformedJsonNeverThrows(string line) =>
        Assert.False(JsonDocument.Parse(await UiProtocol.HandleAsync(line, new FakeHost())).RootElement.GetProperty("ok").GetBoolean());

    [Fact]
    public async Task CommandsPassArguments()
    {
        var host = new FakeHost();
        var mics = await Ask(host, """{"cmd":"mics"}""");
        // Systemstandard (id "") wird nicht mitgeliefert
        Assert.Equal(2, mics.GetProperty("mics").GetArrayLength());
        Assert.Equal("alsa_input.usb", mics.GetProperty("mics")[0].GetProperty("id").GetString());
        Assert.True(mics.GetProperty("mics")[0].GetProperty("isDefault").GetBoolean());
        Assert.True(mics.GetProperty("mics")[1].GetProperty("bluetooth").GetBoolean());

        var test = await Ask(host, """{"cmd":"mic-test","id":"x","seconds":60}""");
        Assert.Equal(10, host.MicTestSeconds);
        Assert.Equal(0.5, test.GetProperty("peak").GetDouble());
        Assert.Equal(0.1235, test.GetProperty("rms").GetDouble());
        await Ask(host, """{"cmd":"mic-test"}""");
        Assert.Equal(3, host.MicTestSeconds);

        var key = await Ask(host, """{"cmd":"capture-key","timeoutMs":99999}""");
        Assert.Equal(14000, host.CaptureTimeout);
        Assert.Equal(183, key.GetProperty("code").GetInt32());
        Assert.Equal("F13", key.GetProperty("name").GetString());
        Assert.Equal("custom", key.GetProperty("hotkey").GetString());

        var clean = await Ask(host, """{"cmd":"try-cleanup","text":"hallo welt"}""");
        Assert.Equal("hallo welt.", clean.GetProperty("text").GetString());
        Assert.False(clean.GetProperty("usedAi").GetBoolean());
        Assert.Equal("KI nicht erreichbar", clean.GetProperty("warning").GetString());

        var perms = await Ask(host, """{"cmd":"permissions"}""");
        Assert.Equal("keyboard", perms.GetProperty("items")[0].GetProperty("id").GetString());
        Assert.True(perms.GetProperty("items")[0].GetProperty("canOpen").GetBoolean());
        await Ask(host, """{"cmd":"open-permission","id":"keyboard"}""");
        Assert.Equal("keyboard", host.OpenedPermission);

        Assert.Equal("gsk_123", (await Ask(host, """{"cmd":"secret-get","provider":"groq"}""")).GetProperty("key").GetString());
        Assert.True((await Ask(host, """{"cmd":"secret-set","provider":"openai","key":"  sk-1 "}""")).GetProperty("ok").GetBoolean());
        Assert.Equal(("openai", "sk-1"), (host.LastSecretProvider, host.LastSecretKey));
        // Anbieter-ID landet in Dateien – nichts Seltsames durchlassen
        Assert.Equal("Ungültiger Anbieter", (await Ask(host, """{"cmd":"secret-get","provider":"../x"}""")).GetProperty("error").GetString());
        Assert.Equal("Ungültiger Anbieter", (await Ask(host, """{"cmd":"secret-set","provider":""}""")).GetProperty("error").GetString());

        var upd = await Ask(host, """{"cmd":"check-update"}""");
        Assert.True(upd.GetProperty("available").GetBoolean());
        Assert.Equal("1.7.0", upd.GetProperty("latest").GetString());

        foreach (var c in new[] { "reload-settings", "unload-model", "install-update", "onboarding-done" })
            Assert.True((await Ask(host, $$"""{"cmd":"{{c}}"}""")).GetProperty("ok").GetBoolean());
        Assert.True(host.Reloaded && host.Unloaded && host.UpdateInstalled && host.OnboardingFinished);
    }

    [Fact]
    public async Task ReadsOneLineAndRejectsHugeRequests()
    {
        var two = new MemoryStream(Encoding.UTF8.GetBytes("{\"cmd\":\"hello\"}\r\n{\"cmd\":\"x\"}\n"));
        Assert.Equal("{\"cmd\":\"hello\"}", await UiProtocol.ReadLineAsync(two, default));
        // Ohne Zeilenumbruch: bis zum Ende
        Assert.Equal("abc", await UiProtocol.ReadLineAsync(new MemoryStream("abc"u8.ToArray()), default));
        Assert.Null(await UiProtocol.ReadLineAsync(new MemoryStream(), default));
        var huge = new MemoryStream(Encoding.UTF8.GetBytes(new string('a', UiProtocol.MaxRequestBytes + 10) + "\n"));
        Assert.Null(await UiProtocol.ReadLineAsync(huge, default));
        // Alles abgeholt – sonst schreibt der Client noch, während der Server schon auf dessen Lesen wartet
        Assert.Equal(huge.Length, huge.Position);
        // Umlaute über Puffergrenzen hinweg
        var text = new string('x', 4095) + "ä\n";
        Assert.Equal(text.TrimEnd('\n'), await UiProtocol.ReadLineAsync(new MemoryStream(Encoding.UTF8.GetBytes(text)), default));
    }

    [Fact]
    public async Task HugeRequestOverARealPipeIsAnsweredInsteadOfHanging()
    {
        var name = "fluester-test-" + Guid.NewGuid().ToString("N")[..8];
        await using var server = new System.IO.Pipes.NamedPipeServerStream(name, System.IO.Pipes.PipeDirection.InOut, 1, System.IO.Pipes.PipeTransmissionMode.Byte, System.IO.Pipes.PipeOptions.Asynchronous);
        var serving = Task.Run(async () => { await server.WaitForConnectionAsync(); await UiProtocol.ServeAsync(server, new FakeHost()); server.Disconnect(); });
        await using var client = new System.IO.Pipes.NamedPipeClientStream(".", name, System.IO.Pipes.PipeDirection.InOut, System.IO.Pipes.PipeOptions.Asynchronous);
        await client.ConnectAsync(5000);
        await client.WriteAsync(Encoding.UTF8.GetBytes("{\"cmd\":\"try-cleanup\",\"text\":\"" + new string('a', 300_000) + "\"}\n")).AsTask().WaitAsync(TimeSpan.FromSeconds(5));
        var reply = await new StreamReader(client).ReadLineAsync().WaitAsync(TimeSpan.FromSeconds(5));
        Assert.Contains("zu lang", reply);
        await serving.WaitAsync(TimeSpan.FromSeconds(5));
    }

    [Fact]
    public void TheAppWaitsLongerThanTheWorkTakes()
    {
        Assert.True(UiProtocol.Timeout("install-update") >= TimeSpan.FromMinutes(30), "75 MB mit langsamem Internet");
        Assert.True(UiProtocol.Timeout("check-update") > TimeSpan.FromSeconds(10), "Anfrage an GitHub");
    }

    [Fact]
    public async Task ServesOverARealPipe()
    {
        var name = "fluester-test-" + Guid.NewGuid().ToString("N")[..8];
        var host = new FakeHost();
        await using var server = new NamedPipeServerStream(name, PipeDirection.InOut, 1, PipeTransmissionMode.Byte,
            PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
        var serving = Task.Run(async () =>
        {
            await server.WaitForConnectionAsync();
            await UiProtocol.ServeAsync(server, host);
        });
        await using var client = new NamedPipeClientStream(".", name, PipeDirection.InOut, PipeOptions.Asynchronous | PipeOptions.CurrentUserOnly);
        await client.ConnectAsync(5000);
        var req = Encoding.UTF8.GetBytes("""{"cmd":"secret-get","provider":"groq"}""" + "\n");
        await client.WriteAsync(req);
        await client.FlushAsync();
        var reply = await UiProtocol.ReadLineAsync(client, default);
        await serving;
        Assert.Equal("""{"ok":true,"key":"gsk_123"}""", reply);
    }

    [Fact]
    public void Helpers()
    {
        Assert.True(UiProtocol.LooksBluetooth("bluez_input.AA_BB.handsfree_head_unit", "AirPods"));
        Assert.True(UiProtocol.LooksBluetooth("{0.0.1}.{x}", "Headset (Bose QC35 Hands-Free AG Audio)"));
        Assert.False(UiProtocol.LooksBluetooth("alsa_input.usb-Blue_Yeti", "Yeti Stereo Microphone"));
        var m = UiProtocol.Measure(new float[] { 0.5f, -0.5f, 0.5f, -0.5f });
        Assert.Equal(0.5, m.Peak, 3);
        Assert.Equal(0.5, m.Rms, 3);
        Assert.Equal(new UiMicTest(0, 0), UiProtocol.Measure(ReadOnlySpan<float>.Empty));
        Assert.Equal("fluester-ui-emil", UiProtocol.PipeName("emil"));
        Assert.Equal("rightCtrl", HotkeyCapture.JsonName(HotkeyChoice.RightCtrl));
        Assert.Equal("custom", HotkeyCapture.JsonName(HotkeyChoice.Custom));
        Assert.Equal("F13", HotkeyCapture.LinuxEvdevName(183));
        Assert.Equal("F24", HotkeyCapture.LinuxEvdevName(194));
        Assert.Equal("F1", HotkeyCapture.LinuxEvdevName(59));
        Assert.Equal("Pause", HotkeyCapture.LinuxEvdevName(119));
        Assert.Equal("Taste 700", HotkeyCapture.LinuxEvdevName(700));
    }

    [Fact]
    public async Task TryCleanupUsesTheRealPipelineWithRules()
    {
        var dir = Directory.CreateTempSubdirectory("fluester-ui-");
        try
        {
            var store = new SettingsStore(Path.Combine(dir.FullName, "settings.json"));
            store.Update(s => { s.Cleanup = CleanupChoice.Rules; s.Snippets = new() { new Snippet("meine Adresse", "Musterweg 1") }; });
            var host = new BaseOnly(store);
            var r = await host.TryCleanupAsync("äh also ich komme morgen", default);
            Assert.False(r.UsedAi);
            Assert.DoesNotContain("äh", r.Text);
            Assert.Equal("Musterweg 1", (await host.TryCleanupAsync("meine Adresse", default)).Text);
        }
        finally { dir.Delete(true); }
    }

    sealed class BaseOnly(SettingsStore store) : UiHostBase(store, new FileSecretStore(Path.Combine(Path.GetTempPath(), "fluester-test-keys-" + Guid.NewGuid() + ".json")))
    {
        public override string AppVersion => "1.0.0";
        public override string Os => "linux";
        public override Task<UiStatus> StatusAsync(CancellationToken ct) => throw new NotSupportedException();
        public override Task<IReadOnlyList<UiMic>> MicrophonesAsync(CancellationToken ct) => throw new NotSupportedException();
        public override Task<UiMicTest> MicTestAsync(string id, double seconds, CancellationToken ct) => throw new NotSupportedException();
        public override Task<UiKey> CaptureKeyAsync(int timeoutMs, CancellationToken ct) => throw new NotSupportedException();
        public override Task<IReadOnlyList<UiPermission>> PermissionsAsync(CancellationToken ct) => throw new NotSupportedException();
        public override Task OpenPermissionAsync(string id, CancellationToken ct) => throw new NotSupportedException();
        public override Task InstallUpdateAsync(CancellationToken ct) => throw new NotSupportedException();
        public override Task OnboardingDoneAsync(CancellationToken ct) => throw new NotSupportedException();
    }
}

/// <summary>settings.json wird von Oberfläche und App gemeinsam benutzt.</summary>
public class SharedSettingsFileTests
{
    [Fact]
    public void UnknownFieldsSurviveSaving()
    {
        var json = """{"hotkey":"f8","keepMicOpenSeconds":120,"uiOnly":{"a":[1,2]},"dictionary":[]}""";
        Assert.True(Settings.TryFromJson(json, out var s));
        Assert.Equal(HotkeyChoice.F8, s.Hotkey);
        var back = JsonDocument.Parse(s.Clone().ToJson()).RootElement;
        Assert.Equal(120, back.GetProperty("keepMicOpenSeconds").GetInt32());
        Assert.Equal(2, back.GetProperty("uiOnly").GetProperty("a")[1].GetInt32());
        Assert.Equal("f8", back.GetProperty("hotkey").GetString());
    }

    [Fact]
    public void ReloadOnlyOnRealChangesAndUpdateKeepsForeignEdits()
    {
        var dir = Directory.CreateTempSubdirectory("fluester-settings-");
        try
        {
            var file = Path.Combine(dir.FullName, "settings.json");
            var store = new SettingsStore(file);
            int changed = 0;
            store.Changed += _ => changed++;
            store.Update(s => s.Sounds = false);
            Assert.Equal(1, changed);
            // Eigener Schreibvorgang: nichts neu einzulesen
            Assert.False(store.ReloadIfChanged());
            Assert.Equal(1, changed);

            // Die Oberfläche ändert die Datei (mit einem Feld, das die App nicht kennt)
            var node = System.Text.Json.Nodes.JsonNode.Parse(File.ReadAllText(file))!.AsObject();
            node["hotkey"] = "capsLock";
            node["uiWindow"] = "groß";
            File.WriteAllText(file, node.ToJsonString());
            Assert.True(store.ReloadIfChanged());
            Assert.Equal(2, changed);
            Assert.Equal(HotkeyChoice.CapsLock, store.Current.Hotkey);
            Assert.False(store.ReloadIfChanged());

            // Noch eine fremde Änderung, die die App nicht mitbekommen hat – dann speichert die App selbst etwas
            node["smartSpacing"] = false;
            File.WriteAllText(file, node.ToJsonString());
            store.Update(s => s.MicrophoneName = "Yeti");
            var saved = JsonDocument.Parse(File.ReadAllText(file)).RootElement;
            Assert.False(saved.GetProperty("smartSpacing").GetBoolean());
            Assert.Equal("Yeti", saved.GetProperty("microphoneName").GetString());
            Assert.Equal("capsLock", saved.GetProperty("hotkey").GetString());
            Assert.Equal("groß", saved.GetProperty("uiWindow").GetString());
            Assert.False(saved.GetProperty("sounds").GetBoolean());

            // Kaputt geschrieben (halb gespeichert): bisherige Einstellungen bleiben
            File.WriteAllText(file, "{ halb");
            Assert.False(store.ReloadIfChanged());
            Assert.Equal("Yeti", store.Current.MicrophoneName);
        }
        finally { dir.Delete(true); }
    }

    [Fact]
    public async Task WatcherPicksUpExternalWrites()
    {
        var dir = Directory.CreateTempSubdirectory("fluester-watch-");
        try
        {
            var file = Path.Combine(dir.FullName, "settings.json");
            var store = new SettingsStore(file);
            store.Update(_ => { });
            var got = new TaskCompletionSource<Settings>(TaskCreationOptions.RunContinuationsAsynchronously);
            int after = 0;
            store.Changed += s => got.TrySetResult(s);
            using var w = new SettingsFileWatcher(store, a => a(), () => Interlocked.Increment(ref after));
            // Wie fluester-ui: Temp-Datei, dann umbenennen
            var node = System.Text.Json.Nodes.JsonNode.Parse(File.ReadAllText(file))!.AsObject();
            node["hotkey"] = "rightAlt";
            File.WriteAllText(file + ".ui-tmp", node.ToJsonString());
            File.Move(file + ".ui-tmp", file, overwrite: true);
            var done = await Task.WhenAny(got.Task, Task.Delay(5000));
            Assert.Same(got.Task, done);
            Assert.Equal(HotkeyChoice.RightAlt, got.Task.Result.Hotkey);
            await Task.Delay(300);
            Assert.Equal(1, Volatile.Read(ref after));
        }
        finally { dir.Delete(true); }
    }
}
