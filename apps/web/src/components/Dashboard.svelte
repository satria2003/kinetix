<script lang="ts">
  import { formatRelativeTime, type ProjectRecord } from '../engine/projectStore';

  interface Props {
    projects: ProjectRecord[];
    theme: 'dark' | 'light';
    onToggleTheme: () => void;
    onGoLanding: () => void;
    onOpenProject: (id: string) => void;
    onCreateFromTemplate: (
      templateId: 'blank' | 'demo' | 'slides-deck' | 'studio-3d' | 'login-mobile' | 'web-dashboard'
    ) => void;
    onImportJsonFile: (file: File) => void;
    onToggleStar: (id: string) => void;
    onDuplicateProject: (id: string) => void;
    onRenameProject: (id: string, name: string) => void;
    onTrashProject: (id: string) => void;
    onRestoreProject: (id: string) => void;
    onDeleteForever: (id: string) => void;
  }

  let {
    projects,
    theme,
    onToggleTheme,
    onGoLanding,
    onOpenProject,
    onCreateFromTemplate,
    onImportJsonFile,
    onToggleStar,
    onDuplicateProject,
    onRenameProject,
    onTrashProject,
    onRestoreProject,
    onDeleteForever
  }: Props = $props();

  let activeNav = $state<'recents' | 'drafts' | 'starred' | 'trash'>('recents');
  let searchQuery = $state('');
  let viewMode = $state<'grid' | 'list'>('grid');
  let renamingId = $state<string | null>(null);
  let renameText = $state('');
  let importInputEl = $state<HTMLInputElement | undefined>(undefined);

  const STARTER_CARDS: {
    id: 'blank' | 'demo' | 'slides-deck' | 'studio-3d' | 'login-mobile' | 'web-dashboard';
    title: string;
    subtitle: string;
  }[] = [
    { id: 'blank', title: 'Blank Canvas', subtitle: 'Kanvas desain tak terbatas' },
    { id: 'slides-deck', title: 'Presentation Deck', subtitle: '4 Slide 16:9 siap presentasi' },
    { id: 'studio-3d', title: '3D Scene Studio', subtitle: 'Editor objek 3D & material PBR' },
    { id: 'demo', title: 'Mobile App UI', subtitle: '2 Layar + Navigasi interaktif' },
    { id: 'login-mobile', title: 'Mobile Login', subtitle: 'Auto-layout layar masuk' },
    { id: 'web-dashboard', title: 'Web Dashboard', subtitle: 'Layout desktop 960×600' }
  ];

  let filteredProjects = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return projects
      .filter((p) => {
        if (activeNav === 'trash') return p.trashed;
        if (p.trashed) return false;
        if (activeNav === 'starred') return p.starred;
        return true;
      })
      .filter((p) => (!q ? true : p.name.toLowerCase().includes(q)))
      .sort((a, b) => b.updatedAt - a.updatedAt);
  });

  let activeCount = $derived(projects.filter((p) => !p.trashed).length);
  let starredCount = $derived(projects.filter((p) => !p.trashed && p.starred).length);
  let trashCount = $derived(projects.filter((p) => p.trashed).length);

  let sectionTitle = $derived(
    activeNav === 'recents'
      ? 'Recents'
      : activeNav === 'drafts'
        ? 'Drafts'
        : activeNav === 'starred'
          ? 'Starred'
          : 'Trash'
  );

  function beginRename(p: ProjectRecord) {
    renamingId = p.id;
    renameText = p.name;
  }

  function finishRename() {
    if (renamingId && renameText.trim()) {
      onRenameProject(renamingId, renameText.trim());
    }
    renamingId = null;
  }

  function handleFileChange(e: Event) {
    const inp = e.currentTarget as HTMLInputElement;
    const f = inp.files?.[0];
    if (f) {
      onImportJsonFile(f);
      inp.value = '';
    }
  }
</script>

<div class="dash-shell">
  <!-- LEFT NAVIGATION RAIL -->
  <aside class="dash-sidebar">
    <div class="dash-brand">
      <button
        class="brand-home-btn"
        style="gap:8px; text-align:left;"
        title="Kembali ke Landing Page"
        onclick={onGoLanding}
      >
        <div class="brand-mark">K</div>
        <div style="display:flex; flex-direction:column;">
          <span class="dash-brand-title">Kinetix</span>
          <span class="dash-brand-sub">Personal Workspace</span>
        </div>
      </button>

      <button
        class="tool-btn"
        title={theme === 'dark' ? 'Mode Terang' : 'Mode Gelap'}
        onclick={onToggleTheme}
      >
        {#if theme === 'dark'}
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
            <circle cx="8" cy="8" r="3" />
            <path d="M8 1.5v1.8M8 12.7v1.8M1.5 8h1.8M12.7 8h1.8M3.4 3.4l1.3 1.3M11.3 11.3l1.3 1.3M12.6 3.4l-1.3 1.3M4.7 11.3l-1.3 1.3" />
          </svg>
        {:else}
          <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
            <path d="M13.2 10.1A5.5 5.5 0 015.9 2.8a5.5 5.5 0 107.3 7.3z" />
          </svg>
        {/if}
      </button>
    </div>

    <div class="dash-search-wrap">
      <label class="dash-search-box">
        <svg width="12" height="12" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.4">
          <circle cx="6" cy="6" r="4.2" />
          <path d="M9.2 9.2L12.5 12.5" />
        </svg>
        <input
          type="text"
          placeholder="Search files..."
          bind:value={searchQuery}
        />
      </label>
    </div>

    <nav class="dash-nav">
      <button
        class={['dash-nav-item', activeNav === 'recents' && 'active']}
        onclick={() => (activeNav = 'recents')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
          <circle cx="8" cy="8" r="6" />
          <path d="M8 4.5V8l2.5 1.5" />
        </svg>
        <span>Recents</span>
        <span class="dash-nav-count">{activeCount}</span>
      </button>

      <button
        class={['dash-nav-item', activeNav === 'drafts' && 'active']}
        onclick={() => (activeNav = 'drafts')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
          <path d="M4 2.5h5.5L13 6v7.5H4v-11z" />
          <path d="M9.5 2.5V6H13" />
        </svg>
        <span>Drafts</span>
        <span class="dash-nav-count">{activeCount}</span>
      </button>

      <button
        class={['dash-nav-item', activeNav === 'starred' && 'active']}
        onclick={() => (activeNav = 'starred')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
          <path d="M8 2.2l1.8 3.6 4 .6-2.9 2.8.7 4L8 11.3 4.4 13.2l.7-4-2.9-2.8 4-.6L8 2.2z" />
        </svg>
        <span>Starred</span>
        {#if starredCount > 0}
          <span class="dash-nav-count">{starredCount}</span>
        {/if}
      </button>

      <div class="dash-nav-divider"></div>

      <button
        class={['dash-nav-item', activeNav === 'trash' && 'active']}
        onclick={() => (activeNav = 'trash')}
      >
        <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
          <path d="M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" />
        </svg>
        <span>Trash</span>
        {#if trashCount > 0}
          <span class="dash-nav-count">{trashCount}</span>
        {/if}
      </button>
    </nav>

    <div class="dash-sidebar-footer">
      <div class="dash-engine-note">
        <span>Kinetix Studio</span>
        <span>Personal Workspace</span>
      </div>
    </div>
  </aside>

  <!-- MAIN CONTENT -->
  <main class="dash-main">
    <header class="dash-topbar">
      <h1 class="dash-heading">{sectionTitle}</h1>

      <div class="topbar-group">
        <div class="dash-view-switch">
          <button
            class={['mini-btn', viewMode === 'grid' && 'active']}
            title="Grid View"
            style="width:26px;"
            onclick={() => (viewMode = 'grid')}
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
              <rect x="1.5" y="1.5" width="3.5" height="3.5" />
              <rect x="7" y="1.5" width="3.5" height="3.5" />
              <rect x="1.5" y="7" width="3.5" height="3.5" />
              <rect x="7" y="7" width="3.5" height="3.5" />
            </svg>
          </button>
          <button
            class={['mini-btn', viewMode === 'list' && 'active']}
            title="List View"
            style="width:26px;"
            onclick={() => (viewMode = 'list')}
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.3">
              <path d="M1.5 3h9M1.5 6h9M1.5 9h9" />
            </svg>
          </button>
        </div>

        <input
          bind:this={importInputEl}
          type="file"
          accept=".json"
          style="display:none"
          onchange={handleFileChange}
        />
        <button class="action-btn" onclick={() => importInputEl?.click()}>
          Import .JSON
        </button>
        <button
          class="action-btn primary"
          onclick={() => onCreateFromTemplate('blank')}
        >
          + New Design File
        </button>
      </div>
    </header>

    <div class="dash-content">
      <!-- STARTER TEMPLATES STRIP (shown on Recents & Drafts) -->
      {#if activeNav === 'recents' || activeNav === 'drafts'}
        <section class="dash-section">
          <div class="dash-section-label">Start a new file</div>
          <div class="dash-starter-row">
            {#each STARTER_CARDS as tpl (tpl.id)}
              <button
                class="dash-starter-card"
                onclick={() => onCreateFromTemplate(tpl.id)}
              >
                <div class="dash-starter-icon">
                  {#if tpl.id === 'blank'}
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                      <path d="M8 3.5v9M3.5 8h9" />
                    </svg>
                  {:else if tpl.id === 'slides-deck'}
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                      <rect x="1.8" y="3" width="12.4" height="8.5" rx="1.2" />
                      <path d="M5 13.5h6M8 11.5v2" />
                    </svg>
                  {:else if tpl.id === 'studio-3d'}
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                      <path d="M8 1.8L13.5 5v6L8 14.2 2.5 11V5L8 1.8z" />
                      <path d="M8 14.2V8.2M8 8.2L13.5 5M8 8.2L2.5 5" />
                    </svg>
                  {:else if tpl.id === 'demo'}
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                      <rect x="4.5" y="2" width="7" height="12" rx="1.5" />
                      <path d="M7 11.8h2" />
                    </svg>
                  {:else if tpl.id === 'login-mobile'}
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                      <rect x="3" y="2.5" width="10" height="11" rx="1.5" />
                      <path d="M5.5 6h5M5.5 9h5" />
                    </svg>
                  {:else}
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                      <rect x="2" y="3" width="12" height="10" rx="1.2" />
                      <path d="M5.5 3v10M5.5 6.5h8.5" />
                    </svg>
                  {/if}
                </div>
                <div class="dash-starter-meta">
                  <span class="dash-starter-title">{tpl.title}</span>
                  <span class="dash-starter-sub">{tpl.subtitle}</span>
                </div>
              </button>
            {/each}
          </div>
        </section>
      {/if}

      <!-- FILES GRID OR LIST -->
      <section class="dash-section">
        <div class="dash-section-label">
          {sectionTitle} ({filteredProjects.length})
        </div>

        {#if filteredProjects.length === 0}
          <div class="dash-empty">
            {#if activeNav === 'trash'}
              <p>Trash kosong.</p>
            {:else if searchQuery.trim()}
              <p>Tidak ada file yang cocok dengan "{searchQuery}".</p>
            {:else}
              <p>Belum ada file di bagian ini. Klik <strong>+ New Design File</strong> untuk memulai.</p>
            {/if}
          </div>
        {:else if viewMode === 'grid'}
          <div class="dash-grid">
            {#each filteredProjects as proj (proj.id)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="dash-file-card"
                onclick={() => {
                  if (!proj.trashed && renamingId !== proj.id) onOpenProject(proj.id);
                }}
              >
                <div class="dash-thumb">
                  {#if proj.thumbnailSvg}
                    <div class="dash-thumb-svg">
                      {@html proj.thumbnailSvg}
                    </div>
                  {:else}
                    <span class="dash-thumb-empty">Empty Canvas</span>
                  {/if}
                </div>

                <div class="dash-card-footer">
                  <div class="dash-card-info">
                    {#if renamingId === proj.id}
                      <input
                        class="layer-rename-input"
                        type="text"
                        bind:value={renameText}
                        onclick={(e) => e.stopPropagation()}
                        onblur={finishRename}
                        onkeydown={(e) => {
                          if (e.key === 'Enter') finishRename();
                          if (e.key === 'Escape') renamingId = null;
                        }}
                      />
                    {:else}
                      <span
                        class="dash-card-title"
                        ondblclick={(e) => {
                          e.stopPropagation();
                          beginRename(proj);
                        }}
                      >
                        {proj.name}
                      </span>
                    {/if}
                    <span class="dash-card-meta">
                      {proj.nodeCount} nodes • {formatRelativeTime(proj.updatedAt)}
                    </span>
                  </div>

                  <div class="dash-card-actions" onclick={(e) => e.stopPropagation()}>
                    {#if !proj.trashed}
                      <button
                        class={['icon-btn-tiny', proj.starred && 'star-active']}
                        title={proj.starred ? 'Unstar' : 'Star'}
                        onclick={() => onToggleStar(proj.id)}
                      >
                        <svg
                          width="12"
                          height="12"
                          viewBox="0 0 16 16"
                          fill={proj.starred ? 'currentColor' : 'none'}
                          stroke="currentColor"
                          stroke-width="1.4"
                        >
                          <path d="M8 2.2l1.8 3.6 4 .6-2.9 2.8.7 4L8 11.3 4.4 13.2l.7-4-2.9-2.8 4-.6L8 2.2z" />
                        </svg>
                      </button>
                      <button
                        class="icon-btn-tiny"
                        title="Rename"
                        onclick={() => beginRename(proj)}
                      >
                        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                          <path d="M11.2 2.5l2.3 2.3-7.8 7.8-2.8.5.5-2.8 7.8-7.8z" />
                        </svg>
                      </button>
                      <button
                        class="icon-btn-tiny"
                        title="Duplicate"
                        onclick={() => onDuplicateProject(proj.id)}
                      >
                        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                          <rect x="5" y="5" width="8" height="8" rx="1" />
                          <path d="M3 11V3.5A.5.5 0 013.5 3H11" />
                        </svg>
                      </button>
                      <button
                        class="icon-btn-tiny"
                        title="Move to Trash"
                        onclick={() => onTrashProject(proj.id)}
                      >
                        <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                          <path d="M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" />
                        </svg>
                      </button>
                    {:else}
                      <button
                        class="mini-btn"
                        style="padding: 0 6px; height: 22px; font-size: 10.5px;"
                        onclick={() => onRestoreProject(proj.id)}
                      >
                        Restore
                      </button>
                      <button
                        class="mini-btn"
                        style="padding: 0 6px; height: 22px; font-size: 10.5px; color: var(--status-err);"
                        onclick={() => onDeleteForever(proj.id)}
                      >
                        Delete
                      </button>
                    {/if}
                  </div>
                </div>
              </div>
            {/each}
          </div>
        {:else}
          <!-- LIST VIEW -->
          <div class="dash-list">
            <div class="dash-list-head">
              <span>Name</span>
              <span>Nodes</span>
              <span>Last Edited</span>
              <span></span>
            </div>
            {#each filteredProjects as proj (proj.id)}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="dash-list-row"
                onclick={() => {
                  if (!proj.trashed && renamingId !== proj.id) onOpenProject(proj.id);
                }}
              >
                {#if renamingId === proj.id}
                  <input
                    class="layer-rename-input"
                    type="text"
                    bind:value={renameText}
                    onclick={(e) => e.stopPropagation()}
                    onblur={finishRename}
                    onkeydown={(e) => {
                      if (e.key === 'Enter') finishRename();
                      if (e.key === 'Escape') renamingId = null;
                    }}
                  />
                {:else}
                  <span
                    class="dash-list-name"
                    ondblclick={(e) => {
                      e.stopPropagation();
                      beginRename(proj);
                    }}
                  >
                    {proj.name}
                  </span>
                {/if}
                <span class="dash-list-meta">{proj.nodeCount}</span>
                <span class="dash-list-meta">{formatRelativeTime(proj.updatedAt)}</span>
                <div class="dash-card-actions" onclick={(e) => e.stopPropagation()}>
                  {#if !proj.trashed}
                    <button
                      class={['icon-btn-tiny', proj.starred && 'star-active']}
                      title="Star"
                      onclick={() => onToggleStar(proj.id)}
                    >
                      <svg
                        width="12"
                        height="12"
                        viewBox="0 0 16 16"
                        fill={proj.starred ? 'currentColor' : 'none'}
                        stroke="currentColor"
                        stroke-width="1.4"
                      >
                        <path d="M8 2.2l1.8 3.6 4 .6-2.9 2.8.7 4L8 11.3 4.4 13.2l.7-4-2.9-2.8 4-.6L8 2.2z" />
                      </svg>
                    </button>
                    <button
                      class="icon-btn-tiny"
                      title="Rename"
                      onclick={() => beginRename(proj)}
                    >
                      <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                        <path d="M11.2 2.5l2.3 2.3-7.8 7.8-2.8.5.5-2.8 7.8-7.8z" />
                      </svg>
                    </button>
                    <button
                      class="icon-btn-tiny"
                      title="Duplicate"
                      onclick={() => onDuplicateProject(proj.id)}
                    >
                      <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                        <rect x="5" y="5" width="8" height="8" rx="1" />
                        <path d="M3 11V3.5A.5.5 0 013.5 3H11" />
                      </svg>
                    </button>
                    <button
                      class="icon-btn-tiny"
                      title="Move to Trash"
                      onclick={() => onTrashProject(proj.id)}
                    >
                      <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
                        <path d="M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" />
                      </svg>
                    </button>
                  {:else}
                    <button
                      class="mini-btn"
                      style="padding: 0 6px; height: 22px; font-size: 10.5px;"
                      onclick={() => onRestoreProject(proj.id)}
                    >
                      Restore
                    </button>
                    <button
                      class="mini-btn"
                      style="padding: 0 6px; height: 22px; font-size: 10.5px; color: var(--status-err);"
                      onclick={() => onDeleteForever(proj.id)}
                    >
                      Delete
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </section>
    </div>
  </main>
</div>
