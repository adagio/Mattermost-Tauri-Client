<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  interface Props {
    onLogin: (data: { user: any; token: string; serverUrl: string }) => void;
  }

  let { onLogin }: Props = $props();

  let serverUrl = $state("https://");
  let loginId = $state("");
  let password = $state("");
  let error = $state("");
  let loading = $state(false);
  let showDirectLogin = $state(false);

  onMount(async () => {
    // Pre-fill server URL from saved session
    try {
      const saved: string = await invoke("get_saved_server_url");
      if (saved) serverUrl = saved;
    } catch {}

    const unlisten = listen<any>("sso-login-complete", (event) => {
      loading = false;
      const data = event.payload;
      onLogin({
        user: data.user,
        token: data.token,
        serverUrl: serverUrl,
      });
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  });

  async function handleSSO() {
    error = "";
    loading = true;

    try {
      await invoke("start_sso_login", { serverUrl });
    } catch (err: any) {
      error = typeof err === "string" ? err : err.message || "Failed to open SSO";
      loading = false;
    }
  }

  async function handleDirectLogin(e: Event) {
    e.preventDefault();
    error = "";
    loading = true;

    try {
      const result: any = await invoke("login", {
        serverUrl,
        loginId,
        password,
      });
      onLogin({
        user: result.user,
        token: result.token,
        serverUrl,
      });
    } catch (err: any) {
      error = typeof err === "string" ? err : err.message || "Login failed";
    } finally {
      loading = false;
    }
  }
</script>

<div class="login-container">
  <div class="login-card">
    <h1>Mattermost</h1>
    <p class="subtitle">Connect to your server</p>

    <div class="field">
      <label>
        <span>Server URL</span>
        <input
          type="url"
          bind:value={serverUrl}
          placeholder="https://mattermost.example.com"
          required
        />
      </label>
    </div>

    <button class="btn-primary" onclick={handleSSO} disabled={loading}>
      {loading ? "Connecting..." : "Log in with SSO"}
    </button>

    <div class="divider">
      <span>or</span>
    </div>

    <button
      class="btn-toggle"
      onclick={() => (showDirectLogin = !showDirectLogin)}
    >
      {showDirectLogin ? "Hide" : "Log in with email/password"}
    </button>

    {#if showDirectLogin}
      <form onsubmit={handleDirectLogin} class="direct-form">
        <label>
          <span>Email or Username</span>
          <input type="text" bind:value={loginId} placeholder="you@email.com" required />
        </label>
        <label>
          <span>Password</span>
          <input type="password" bind:value={password} required />
        </label>
        <button type="submit" class="btn-primary" disabled={loading}>
          {loading ? "Connecting..." : "Log in"}
        </button>
      </form>
    {/if}

    {#if error}
      <div class="error">{error}</div>
    {/if}
  </div>
</div>

<style>
  .login-container {
    width: 100%;
    height: 100vh;
    display: flex;
    justify-content: center;
    align-items: center;
  }

  .login-card {
    width: 400px;
    padding: 40px;
    background: #16213e;
    border-radius: 12px;
    border: 1px solid #2a2a4a;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  h1 {
    font-size: 1.5rem;
    margin-bottom: 0;
    text-align: center;
  }

  .subtitle {
    text-align: center;
    color: #888;
    font-size: 0.875rem;
  }

  .field {
    display: flex;
    flex-direction: column;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label span {
    font-size: 0.8rem;
    color: #aaa;
  }

  input {
    padding: 10px 12px;
    border-radius: 6px;
    border: 1px solid #2a2a4a;
    background: #0f0f23;
    color: #f6f6f6;
    font-size: 0.9rem;
    outline: none;
    transition: border-color 0.2s;
  }

  input:focus {
    border-color: #4a90d9;
  }

  .btn-primary {
    padding: 10px;
    border: none;
    border-radius: 6px;
    background: #4a90d9;
    color: white;
    font-size: 0.9rem;
    cursor: pointer;
    transition: background 0.2s;
  }

  .btn-primary:hover:not(:disabled) {
    background: #357abd;
  }

  .btn-primary:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .divider {
    display: flex;
    align-items: center;
    gap: 12px;
    color: #555;
    font-size: 0.8rem;
  }

  .divider::before,
  .divider::after {
    content: "";
    flex: 1;
    height: 1px;
    background: #2a2a4a;
  }

  .btn-toggle {
    background: none;
    border: 1px solid #2a2a4a;
    color: #aaa;
    padding: 8px;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.8rem;
    transition: border-color 0.2s;
  }

  .btn-toggle:hover {
    border-color: #4a90d9;
    color: #f6f6f6;
  }

  .direct-form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .error {
    color: #e74c3c;
    font-size: 0.8rem;
    padding: 8px 12px;
    background: rgba(231, 76, 60, 0.1);
    border-radius: 6px;
  }
</style>
