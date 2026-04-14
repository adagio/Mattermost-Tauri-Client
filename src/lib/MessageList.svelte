<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  interface Props {
    channelId: string;
  }

  let { channelId }: Props = $props();

  let posts: any[] = $state([]);
  let loading = $state(true);
  let error = $state("");
  let messageInput = $state("");
  let sending = $state(false);
  let messagesEl: HTMLDivElement;

  $effect(() => {
    if (channelId) {
      loadPosts(channelId);
    }
  });

  onMount(() => {
    // Listen for new posts from WebSocket
    const unlistenNew = listen<any>("ws-new-post", (event) => {
      const post = event.payload;
      if (post.channel_id === channelId) {
        // Add to end of list
        posts = [
          ...posts,
          {
            post: {
              id: post.id,
              message: post.message,
              user_id: post.user_id,
              channel_id: post.channel_id,
              create_at: post.create_at,
              update_at: post.update_at,
              root_id: post.root_id || "",
              type: post.type || "",
              metadata: post.metadata || {},
            },
            author: post.props?.username || post.user_id,
          },
        ];
        scrollToBottom();
      }
    });

    const unlistenEdit = listen<any>("ws-post-edited", (event) => {
      const edited = event.payload;
      posts = posts.map((p) =>
        p.post.id === edited.id
          ? { ...p, post: { ...p.post, message: edited.message } }
          : p
      );
    });

    const unlistenDelete = listen<any>("ws-post-deleted", (event) => {
      const deleted = event.payload;
      posts = posts.filter((p) => p.post.id !== deleted.id);
    });

    return () => {
      unlistenNew.then((fn) => fn());
      unlistenEdit.then((fn) => fn());
      unlistenDelete.then((fn) => fn());
    };
  });

  async function loadPosts(chId: string) {
    loading = true;
    error = "";
    try {
      const result: any = await invoke("get_posts", { channelId: chId });
      posts = result.posts;
      scrollToBottom();
    } catch (err: any) {
      console.error("Posts error:", err);
      error = typeof err === "string" ? err : err.message || "Failed to load messages";
    } finally {
      loading = false;
    }
  }

  function scrollToBottom() {
    requestAnimationFrame(() => {
      if (messagesEl) {
        messagesEl.scrollTop = messagesEl.scrollHeight;
      }
    });
  }

  async function handleSend(e: Event) {
    e.preventDefault();
    const msg = messageInput.trim();
    if (!msg || sending) return;

    sending = true;
    try {
      await invoke("send_post", { channelId, message: msg });
      messageInput = "";
      // The WebSocket will deliver the new post, but also reload as fallback
      await loadPosts(channelId);
    } catch (err: any) {
      console.error("Send error:", err);
    } finally {
      sending = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      handleSend(e);
    }
  }

  function formatTime(ts: number): string {
    const d = new Date(ts);
    const now = new Date();
    const isToday = d.toDateString() === now.toDateString();
    const time = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    if (isToday) return time;
    const date = d.toLocaleDateString([], { month: "short", day: "numeric" });
    return `${date} ${time}`;
  }

  function isSystemMessage(post: any): boolean {
    return post.post.type && post.post.type.startsWith("system_");
  }

  function shouldShowAuthor(index: number): boolean {
    if (index === 0) return true;
    const curr = posts[index];
    const prev = posts[index - 1];
    if (curr.post.user_id !== prev.post.user_id) return true;
    if (curr.post.create_at - prev.post.create_at > 300000) return true;
    return false;
  }
</script>

<div class="message-panel">
  <div class="message-list" bind:this={messagesEl}>
    {#if loading}
      <div class="status">Loading messages...</div>
    {:else if error}
      <div class="status error">{error}</div>
    {:else if posts.length === 0}
      <div class="status">No messages yet</div>
    {:else}
      {#each posts as post, i}
        {#if isSystemMessage(post)}
          <div class="system-msg">{post.post.message}</div>
        {:else}
          <div class="message" class:grouped={!shouldShowAuthor(i)}>
            {#if shouldShowAuthor(i)}
              <div class="msg-header">
                <span class="author">{post.author}</span>
                <span class="time">{formatTime(post.post.create_at)}</span>
                {#if post.post.root_id}
                  <span class="thread-badge">thread</span>
                {/if}
              </div>
            {/if}
            <div class="msg-body">{post.post.message}</div>
          </div>
        {/if}
      {/each}
    {/if}
  </div>

  <form class="compose" onsubmit={handleSend}>
    <textarea
      bind:value={messageInput}
      onkeydown={handleKeydown}
      placeholder="Write a message..."
      rows="1"
      disabled={sending}
    ></textarea>
    <button type="submit" disabled={sending || !messageInput.trim()}>
      Send
    </button>
  </form>
</div>

<style>
  .message-panel {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .message-list {
    flex: 1;
    overflow-y: auto;
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .status {
    display: flex;
    justify-content: center;
    align-items: center;
    flex: 1;
    color: #666;
    font-size: 0.85rem;
  }

  .status.error {
    color: #e74c3c;
  }

  .message {
    padding: 6px 0;
  }

  .message.grouped {
    padding: 1px 0;
  }

  .msg-header {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 2px;
  }

  .author {
    font-weight: 600;
    font-size: 0.9rem;
    color: #4a90d9;
  }

  .time {
    font-size: 0.7rem;
    color: #555;
  }

  .thread-badge {
    font-size: 0.65rem;
    color: #888;
    background: rgba(255, 255, 255, 0.05);
    padding: 1px 6px;
    border-radius: 3px;
  }

  .msg-body {
    font-size: 0.875rem;
    line-height: 1.45;
    color: #ddd;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .system-msg {
    font-size: 0.75rem;
    color: #666;
    padding: 4px 0;
    font-style: italic;
  }

  .compose {
    display: flex;
    gap: 8px;
    padding: 12px 20px;
    border-top: 1px solid #2a2a4a;
    background: #16213e;
  }

  textarea {
    flex: 1;
    padding: 10px 12px;
    border-radius: 6px;
    border: 1px solid #2a2a4a;
    background: #0f0f23;
    color: #f6f6f6;
    font-size: 0.875rem;
    font-family: inherit;
    resize: none;
    outline: none;
    min-height: 20px;
    max-height: 120px;
    transition: border-color 0.2s;
  }

  textarea:focus {
    border-color: #4a90d9;
  }

  button {
    padding: 8px 16px;
    border: none;
    border-radius: 6px;
    background: #4a90d9;
    color: white;
    font-size: 0.85rem;
    cursor: pointer;
    transition: background 0.2s;
    align-self: flex-end;
  }

  button:hover:not(:disabled) {
    background: #357abd;
  }

  button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }
</style>
