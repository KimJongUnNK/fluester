using Fluester.Core;

namespace Fluester.Engine;

/// <summary>Was Windows und Linux für den Kanal zur Oberfläche gleich machen: Ausprobieren, Schlüssel, Modell entladen,
/// Update-Prüfung. Den Rest (Mikrofone, Tasten, Rechte, Zustand) liefert die jeweilige App.</summary>
public abstract class UiHostBase(SettingsStore store, ISecretStore secrets) : IUiHost
{
    protected SettingsStore Store => store;
    protected ISecretStore Secrets => secrets;

    public abstract string AppVersion { get; }
    public abstract string Os { get; }
    public abstract Task<UiStatus> StatusAsync(CancellationToken ct);
    public abstract Task<IReadOnlyList<UiMic>> MicrophonesAsync(CancellationToken ct);
    public abstract Task<UiMicTest> MicTestAsync(string id, double seconds, CancellationToken ct);
    public abstract Task<UiKey> CaptureKeyAsync(int timeoutMs, CancellationToken ct);
    public abstract Task<IReadOnlyList<UiPermission>> PermissionsAsync(CancellationToken ct);
    public abstract Task OpenPermissionAsync(string id, CancellationToken ct);
    public abstract Task InstallUpdateAsync(CancellationToken ct);
    public abstract Task OnboardingDoneAsync(CancellationToken ct);

    /// <summary>Einstellungen sofort neu lesen – auf dem Thread der App (Standard: direkt).</summary>
    public virtual Task ReloadSettingsAsync(CancellationToken ct)
    {
        store.ReloadIfChanged();
        return Task.CompletedTask;
    }

    /// <summary>Text durch die echte Bereinigung mit den aktuellen Einstellungen – Stil wie für „alle anderen Apps“.</summary>
    public virtual async Task<UiCleanup> TryCleanupAsync(string text, CancellationToken ct)
    {
        var s = store.Current;
        var style = s.Styles.StyleFor(AppCategory.Other);
        var (clean, warning) = await new DictationService(secrets).CleanTextAsync(text, style, "", s, ct);
        bool ai = s.Cleanup == CleanupChoice.Llm && style != WritingStyle.Raw && warning == null
            && !Vocabulary.ExpandSnippets(text, s.Snippets).MatchedWhole;
        return new UiCleanup(clean, ai, warning);
    }

    public Task<string> GetSecretAsync(string provider, CancellationToken ct) => Task.FromResult(secrets.Get(provider) ?? "");

    public Task SetSecretAsync(string provider, string key, CancellationToken ct)
    {
        secrets.Set(provider, key.Length == 0 ? null : key);
        return Task.CompletedTask;
    }

    public virtual Task UnloadModelAsync(CancellationToken ct)
    {
        WhisperLocalEngine.Unload();
        return Task.CompletedTask;
    }

    public virtual async Task<UiUpdate> CheckUpdateAsync(CancellationToken ct)
    {
        var latest = await Updates.LatestAsync(ct);
        return new UiUpdate(AppVersion, latest, Updates.IsNewer(latest, AppVersion), "");
    }
}
