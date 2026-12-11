const root = document.getElementById("root");

const state = {
  items: { draft: [], public: [], private: [] },
  slides: null,
  sortBy: localStorage.getItem("qiitaCliSortBy") || "updated_at",
  sidebarOpen: localStorage.getItem("openSidebarState") !== "false",
  snackbar: null,
  snackbarTimer: null,
  presentPage: 0,
  legacySlidePage: 0,
};

function escapeHtml(str) {
  return String(str ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function navigate(path) {
  window.history.pushState({}, "", path);
  state.presentPage = 0;
  state.legacySlidePage = 0;
  renderAll();
}

function showSnackbar(message) {
  state.snackbar = message;
  clearTimeout(state.snackbarTimer);
  renderSnackbar();
  state.snackbarTimer = setTimeout(() => {
    state.snackbar = null;
    renderSnackbar();
  }, 5000);
}

function renderSnackbar() {
  let el = document.querySelector(".qc-snackbar");
  if (!state.snackbar) {
    if (el) el.remove();
    return;
  }
  if (!el) {
    el = document.createElement("div");
    el.className = "qc-snackbar";
    document.body.appendChild(el);
  }
  el.textContent = state.snackbar;
}

function sortItems(list) {
  const copy = [...list];
  if (state.sortBy === "title") {
    copy.sort((a, b) => (a.title || "").localeCompare(b.title || "", "ja"));
  } else {
    copy.sort((a, b) => {
      if (!a.updated_at && !b.updated_at) return 0;
      if (!a.updated_at) return -1;
      if (!b.updated_at) return 1;
      return b.updated_at.localeCompare(a.updated_at);
    });
  }
  return copy;
}

function buildTree(items) {
  const rootNode = { dirs: new Map(), files: [] };
  for (const item of sortItems(items)) {
    let cur = rootNode;
    for (const seg of item.parent || []) {
      if (!cur.dirs.has(seg)) {
        cur.dirs.set(seg, { dirs: new Map(), files: [] });
      }
      cur = cur.dirs.get(seg);
    }
    cur.files.push(item);
  }
  return rootNode;
}

function renderTreeHtml(node, currentPath, isDraft, isRoot = false) {
  let html = `<ul class="qc-tree${isRoot ? " qc-tree-root" : ""}">`;
  for (const [dirName, child] of node.dirs.entries()) {
    html += `<li><div class="qc-dir-label"><span class="material-symbols-outlined">folder</span>${escapeHtml(
      dirName
    )}</div>${renderTreeHtml(child, currentPath, isDraft, false)}</li>`;
  }
  for (const item of node.files) {
    const active = currentPath === item.items_show_path ? " active" : "";
    const modified = !isDraft && item.modified ? " modified" : "";
    const prefix = !isDraft && item.modified ? "(差分あり) " : "";
    const label = `${prefix}${item.title || "(無題)"}`;
    html += `<li><a class="qc-item-link${active}${modified}" href="${escapeHtml(
      item.items_show_path
    )}" data-spa-link="true"><span class="material-symbols-outlined">note</span><span>${escapeHtml(
      label
    )}</span></a></li>`;
  }
  html += "</ul>";
  return html;
}

function getDetailsOpen(key, defaultOpen = true) {
  const v = localStorage.getItem(key);
  if (v === null) return defaultOpen;
  return v === "true";
}

function renderSidebarHtml(currentPath) {
  const groups = [
    { key: "sidebarDraftOpen", label: "未投稿", items: state.items.draft, isDraft: true },
    { key: "sidebarPublicOpen", label: "投稿済み", items: state.items.public, isDraft: false },
    { key: "sidebarPrivateOpen", label: "限定共有記事", items: state.items.private, isDraft: false },
  ];

  const articlesHtml = groups
    .map((g) => {
      const open = getDetailsOpen(g.key, true) ? " open" : "";
      const tree = buildTree(g.items);
      return `<details class="qc-group" data-persist-key="${g.key}"${open}>
        <summary>${g.label} (${g.items.length})</summary>
        ${renderTreeHtml(tree, currentPath, g.isDraft, true)}
      </details>`;
    })
    .join("");

  let slidesHtml = "";
  if (state.slides !== null) {
    const slideGroups = [
      { key: "sidebarSlideDraftOpen", label: "未投稿", list: state.slides.draft, isDraft: true },
      {
        key: "sidebarSlidePublishedOpen",
        label: "投稿済み",
        list: state.slides.published,
        isDraft: false,
      },
    ];
    slidesHtml = `
      <div class="qc-section-header">
        <h2 class="qc-section-title">スライド</h2>
      </div>
      ${slideGroups
        .map((g) => {
          const open = getDetailsOpen(g.key, true) ? " open" : "";
          const listHtml = g.list
            .map((s) => {
              const active = currentPath === s.slides_show_path ? " active" : "";
              const modified = !g.isDraft && s.modified ? " modified" : "";
              const prefix = !g.isDraft && s.modified ? "(差分あり) " : "";
              return `<li><a class="qc-item-link${active}${modified}" href="${escapeHtml(
                s.slides_show_path
              )}" data-spa-link="true"><span class="material-symbols-outlined">slideshow</span><span>${escapeHtml(
                prefix + (s.title || s.name)
              )}</span></a></li>`;
            })
            .join("");
          return `<details class="qc-group" data-persist-key="${g.key}"${open}>
            <summary>${g.label} (${g.list.length})</summary>
            <ul class="qc-tree qc-tree-root">${listHtml}</ul>
          </details>`;
        })
        .join("")}
    `;
  }

  return `
    <aside class="qc-sidebar">
      <div class="qc-sidebar-top">
        <a class="qc-logo" href="/" data-spa-link="true">
          <span class="qc-logo-badge">Qiita</span>
          <span>CLI</span>
        </a>
        <button class="qc-icon-btn" id="toggle-sidebar" title="サイドバー切替">
          <span class="material-symbols-outlined">${
            state.sidebarOpen ? "chevron_left" : "chevron_right"
          }</span>
        </button>
      </div>
      <div class="qc-sidebar-body">
        <div class="qc-actions">
          <button class="qc-btn qc-btn-primary" id="btn-new-article">
            <span class="material-symbols-outlined">add</span>新規記事作成
          </button>
          ${
            state.slides !== null
              ? `<button class="qc-btn" id="btn-new-slide"><span class="material-symbols-outlined">slideshow</span>新規スライド作成</button>`
              : ""
          }
          <a class="qc-btn" href="https://qiita.com/settings/image_upload" target="_blank" rel="noopener noreferrer">
            <span class="material-symbols-outlined">image</span>画像をアップロードする
          </a>
        </div>
        <div class="qc-section-header">
          <h2 class="qc-section-title">記事</h2>
          <select id="sort-select" class="qc-sort-select">
            <option value="updated_at"${state.sortBy === "updated_at" ? " selected" : ""}>新着順</option>
            <option value="title"${state.sortBy === "title" ? " selected" : ""}>アルファベット順</option>
          </select>
        </div>
        ${articlesHtml}
        ${slidesHtml}
      </div>
      <footer class="qc-sidebar-footer">
        <a href="/" data-spa-link="true">Readme</a>
        <a href="https://help.qiita.com/ja/articles/qiita-markdown" target="_blank" rel="noopener noreferrer">Markdown記法</a>
        <a href="https://qiita.com/guideline" target="_blank" rel="noopener noreferrer">ガイドライン</a>
        <a href="https://qiita.com/terms" target="_blank" rel="noopener noreferrer">利用規約</a>
      </footer>
    </aside>
  `;
}

async function fetchSidebarData() {
  const [itemsResp, slidesResp] = await Promise.all([
    fetch("/api/items"),
    fetch("/api/slides"),
  ]);
  if (itemsResp.ok) {
    state.items = await itemsResp.json();
  }
  if (slidesResp.ok) {
    state.slides = await slidesResp.json();
  } else {
    state.slides = null;
  }
}

function attachMarpShadow(container, html, css) {
  const shadow = container.shadowRoot || container.attachShadow({ mode: "open" });
  shadow.innerHTML = `<style>:host, .marp-slide-container { width: 100%; height: 100%; display: block; }\n${css}</style><div class="marp-slide-container">${html}</div>`;
}

async function renderMainContent(mainEl) {
  const pathname = window.location.pathname;
  const search = window.location.search;
  const params = new URLSearchParams(search);

  if (pathname === "/" || pathname === "") {
    const resp = await fetch("/api/readme");
    if (!resp.ok) {
      mainEl.innerHTML = `<div class="qc-not-found">ファイルが見つかりません</div>`;
      return;
    }
    const data = await resp.json();
    mainEl.innerHTML = `<div class="qc-content-wrap"><div class="qc-card"><div class="it-MdContent" id="md-body"></div></div></div>`;
    const bodyEl = mainEl.querySelector("#md-body");
    bodyEl.innerHTML = data.renderedBody || "";
    applyEmbeds(bodyEl);
    return;
  }

  if (pathname.startsWith("/items/")) {
    const id = pathname.slice("/items/".length);
    const apiUrl =
      id === "show" && params.get("basename")
        ? `/api/items/show?basename=${encodeURIComponent(params.get("basename"))}`
        : `/api/items/${encodeURIComponent(id)}`;

    const resp = await fetch(apiUrl);
    if (resp.status === 404) {
      mainEl.innerHTML = `<div class="qc-not-found">ファイルが見つかりません</div>`;
      return;
    }
    if (resp.status === 500) {
      const errData = await resp.json().catch(() => ({}));
      if (Array.isArray(errData.errorMessages)) {
        mainEl.innerHTML = `<div class="qc-content-wrap"><div class="qc-banner qc-banner-err">
          <strong>記事の設定の入力内容に誤りがあるため、プレビューが表示できません</strong>
          <ul>${errData.errorMessages.map((m) => `<li>${escapeHtml(m)}</li>`).join("")}</ul>
        </div></div>`;
        return;
      }
      mainEl.innerHTML = `<div class="qc-not-found">プレビューの読み込みに失敗しました</div>`;
      return;
    }

    const item = await resp.json();
    const canPublish = item.modified && item.error_messages.length === 0;
    const infoOpen = getDetailsOpen("articleInfoOpen", false) ? " open" : "";

    let bannersHtml = "";
    if (item.is_older_than_remote) {
      bannersHtml += `<div class="qc-banner qc-banner-warn">
        <span class="material-symbols-outlined">warning</span>
        <span>この記事ファイルの内容は、Qiita上の記事より古い可能性があります。</span>
      </div>`;
    }
    for (const msg of item.error_messages) {
      bannersHtml += `<div class="qc-banner qc-banner-warn">
        <span class="material-symbols-outlined">warning</span>
        <span>${escapeHtml(msg)}</span>
      </div>`;
    }

    const campaignRows = item.posting_campaign
      ? `
        <div class="qc-info-key">記事投稿キャンペーン</div>
        <div><a href="${escapeHtml(item.posting_campaign.link_url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(
          item.posting_campaign.title
        )}</a></div>
        <div class="qc-info-key">規約同意</div>
        <div>${item.posting_campaign.agreed ? "同意済み" : "未同意"}</div>
      `
      : "";

    const statusHtml =
      item.published && item.qiita_item_url
        ? `<a href="${escapeHtml(item.qiita_item_url)}" target="_blank" rel="noopener noreferrer">投稿済み</a>`
        : item.published
          ? "投稿済み"
          : "未投稿";

    mainEl.innerHTML = `
      <header class="qc-header">
        <div class="qc-path-group">
          <span class="qc-path-text" title="${escapeHtml(item.item_path)}">${escapeHtml(
            item.item_path
          )}</span>
          <button class="qc-icon-btn" id="btn-copy-path" title="パスをコピー">
            <span class="material-symbols-outlined">content_copy</span>
          </button>
        </div>
        <div class="qc-header-actions">
          <button class="qc-btn qc-btn-primary" id="btn-publish-item"${
            canPublish ? "" : " disabled"
          }>記事を投稿する</button>
        </div>
      </header>
      <div class="qc-content-wrap">
        ${bannersHtml}
        <details class="qc-info" data-persist-key="articleInfoOpen"${infoOpen}>
          <summary>記事情報</summary>
          <div class="qc-info-grid">
            <div class="qc-info-key">公開範囲</div><div>${item.secret ? "限定共有" : "全体"}</div>
            <div class="qc-info-key">記事の状態</div><div>${statusHtml}</div>
            <div class="qc-info-key">差分</div><div>${item.modified ? "あり" : "なし"}</div>
            <div class="qc-info-key">Organization</div><div>${escapeHtml(
              item.organization_url_name || "紐付けなし"
            )}</div>
            <div class="qc-info-key">スライドモード</div><div>${item.slide ? "ON" : "OFF"}</div>
            ${campaignRows}
          </div>
        </details>
        ${item.slide ? `<div id="legacy-slide-root"></div>` : ""}
        <article class="qc-card">
          <h1 class="qc-article-title">${escapeHtml(item.title || "(無題)")}</h1>
          <div class="qc-tags">${(item.tags || [])
            .filter(Boolean)
            .map((t) => `<span class="qc-tag">${escapeHtml(t)}</span>`)
            .join("")}</div>
          <div class="it-MdContent" id="md-body"></div>
        </article>
      </div>
    `;

    const bodyEl = mainEl.querySelector("#md-body");
    bodyEl.innerHTML = item.rendered_body || "";
    applyEmbeds(bodyEl);

    if (item.slide) {
      renderLegacySlide(mainEl.querySelector("#legacy-slide-root"), item.title, item.rendered_body);
    }

    mainEl.querySelector("#btn-copy-path").addEventListener("click", () => {
      navigator.clipboard.writeText(item.item_path);
      showSnackbar("ファイルパスをコピーしました");
    });

    mainEl.querySelector("#btn-publish-item").addEventListener("click", async () => {
      if (
        item.is_older_than_remote &&
        !window.confirm(
          "この記事ファイルの内容はQiita上の記事より古い可能性があります。このまま投稿しますか？"
        )
      ) {
        return;
      }
      const postId = id === "show" ? "post" : id;
      const res = await fetch(`/api/items/${encodeURIComponent(postId)}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ basename: params.get("basename") }),
      });
      const json = await res.json().catch(() => ({ success: false }));
      if (json.success && json.uuid) {
        showSnackbar("記事が投稿されました");
        navigate(`/items/${encodeURIComponent(json.uuid)}`);
      } else {
        showSnackbar("投稿に失敗しました");
      }
    });
    return;
  }

  if (pathname.startsWith("/slides/")) {
    const id = pathname.slice("/slides/".length);
    const apiUrl =
      id === "show" && params.get("basename")
        ? `/api/slides/show?basename=${encodeURIComponent(params.get("basename"))}`
        : `/api/slides/${encodeURIComponent(id)}`;

    const resp = await fetch(apiUrl);
    if (resp.status === 404) {
      mainEl.innerHTML = `<div class="qc-not-found">ファイルが見つかりません</div>`;
      return;
    }
    if (resp.status === 500) {
      const errData = await resp.json().catch(() => ({}));
      if (Array.isArray(errData.errorMessages)) {
        mainEl.innerHTML = `<div class="qc-content-wrap"><div class="qc-banner qc-banner-err">
          <strong>スライドの設定の入力内容に誤りがあるため、プレビューが表示できません</strong>
          <ul>${errData.errorMessages.map((m) => `<li>${escapeHtml(m)}</li>`).join("")}</ul>
        </div></div>`;
        return;
      }
      mainEl.innerHTML = `<div class="qc-not-found">プレビューの読み込みに失敗しました</div>`;
      return;
    }

    const slide = await resp.json();

    // Presentation mode (?present=1)
    if (params.get("present") === "1") {
      renderMarpPresenter(slide);
      return;
    }

    const canPublish = slide.modified && slide.error_messages.length === 0;
    const infoOpen = getDetailsOpen("slideInfoOpen", false) ? " open" : "";
    const presentUrl = `${pathname}${search ? search + "&present=1" : "?present=1"}`;

    let bannersHtml = "";
    if (slide.is_older_than_remote) {
      bannersHtml += `<div class="qc-banner qc-banner-warn">
        <span class="material-symbols-outlined">warning</span>
        <span>このスライドファイルの内容は、Qiita上のスライドより古い可能性があります。</span>
      </div>`;
    }
    for (const msg of slide.error_messages) {
      bannersHtml += `<div class="qc-banner qc-banner-warn">
        <span class="material-symbols-outlined">warning</span>
        <span>${escapeHtml(msg)}</span>
      </div>`;
    }

    mainEl.innerHTML = `
      <header class="qc-header">
        <div class="qc-path-group">
          <span class="qc-path-text" title="${escapeHtml(slide.slide_path)}">${escapeHtml(
            slide.slide_path
          )}</span>
          <button class="qc-icon-btn" id="btn-copy-path" title="パスをコピー">
            <span class="material-symbols-outlined">content_copy</span>
          </button>
        </div>
        <div class="qc-header-actions">
          <a class="qc-btn" href="${escapeHtml(presentUrl)}" target="_blank" rel="noopener noreferrer">
            <span class="material-symbols-outlined">play_arrow</span>スライドショーを開始
          </a>
          <button class="qc-btn qc-btn-primary" id="btn-publish-slide"${
            canPublish ? "" : " disabled"
          }>スライドを投稿する</button>
        </div>
      </header>
      <div class="qc-content-wrap">
        ${bannersHtml}
        <details class="qc-info" data-persist-key="slideInfoOpen"${infoOpen}>
          <summary>スライド情報</summary>
          <div class="qc-info-grid">
            <div class="qc-info-key">タイトル</div><div>${escapeHtml(slide.title)}</div>
            <div class="qc-info-key">テーマ</div><div>${escapeHtml(slide.theme || "未設定")}</div>
            <div class="qc-info-key">スライドの状態</div><div>${
              slide.published ? "投稿済み" : "未投稿"
            }</div>
            <div class="qc-info-key">ページ数</div><div>${slide.pages.length}</div>
          </div>
        </details>
        <div class="qc-marp-list" id="marp-pages"></div>
      </div>
    `;

    const pagesEl = mainEl.querySelector("#marp-pages");
    for (const page of slide.pages) {
      const card = document.createElement("div");
      card.className = "qc-marp-page";
      const frame = document.createElement("div");
      frame.className = "qc-marp-frame";
      attachMarpShadow(frame, page.html, slide.css);
      card.appendChild(frame);

      if (Array.isArray(page.speaker_note) && page.speaker_note.length > 0) {
        const note = document.createElement("div");
        note.className = "qc-speaker-note";
        note.innerHTML = `<div class="qc-speaker-note-title">スピーカーノート</div><div>${page.speaker_note
          .map((n) => escapeHtml(n))
          .join("<br />")}</div>`;
        card.appendChild(note);
      }
      pagesEl.appendChild(card);
    }

    mainEl.querySelector("#btn-copy-path").addEventListener("click", () => {
      navigator.clipboard.writeText(slide.slide_path);
      showSnackbar("ファイルパスをコピーしました");
    });

    mainEl.querySelector("#btn-publish-slide").addEventListener("click", async () => {
      if (
        slide.is_older_than_remote &&
        !window.confirm(
          "このスライドファイルの内容はQiita上のスライドより古い可能性があります。このまま投稿しますか？"
        )
      ) {
        return;
      }
      const postId = id === "show" ? "post" : id;
      const res = await fetch(`/api/slides/${encodeURIComponent(postId)}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ basename: params.get("basename") }),
      });
      const json = await res.json().catch(() => ({ success: false }));
      if (json.success && json.uuid) {
        showSnackbar("スライドが投稿されました");
        navigate(`/slides/${encodeURIComponent(json.uuid)}`);
      } else {
        showSnackbar("投稿に失敗しました");
      }
    });
  }
}

function renderLegacySlide(container, title, renderedBody) {
  const rawPages = String(renderedBody || "").split(/<hr.*?>/);
  const pages = [
    `<h1>${escapeHtml(title)}</h1><div class="slideMode-Viewer_content--firstSlideAuthor">by </div>`,
    ...rawPages,
  ];
  state.legacySlidePage = Math.min(state.legacySlidePage, pages.length - 1);

  const draw = () => {
    container.innerHTML = `
      <div class="qc-legacy-slide">
        <div class="qc-legacy-slide-stage it-MdContent" id="legacy-stage"></div>
        <div class="qc-legacy-slide-controls">
          <button class="qc-btn" id="legacy-prev">前へ</button>
          <span>${state.legacySlidePage + 1} / ${pages.length}</span>
          <button class="qc-btn" id="legacy-next">次へ</button>
        </div>
      </div>
    `;
    const stage = container.querySelector("#legacy-stage");
    stage.innerHTML = pages[state.legacySlidePage];
    stage.addEventListener("click", (e) => {
      const rect = stage.getBoundingClientRect();
      if (e.clientX - rect.left < rect.width / 2) {
        state.legacySlidePage = Math.max(0, state.legacySlidePage - 1);
      } else {
        state.legacySlidePage = Math.min(pages.length - 1, state.legacySlidePage + 1);
      }
      draw();
    });
    container.querySelector("#legacy-prev").addEventListener("click", () => {
      state.legacySlidePage = Math.max(0, state.legacySlidePage - 1);
      draw();
    });
    container.querySelector("#legacy-next").addEventListener("click", () => {
      state.legacySlidePage = Math.min(pages.length - 1, state.legacySlidePage + 1);
      draw();
    });
  };
  draw();
}

let presenterKeyHandler = null;

function renderMarpPresenter(slide) {
  const pages = slide.pages || [];
  if (pages.length === 0) {
    root.innerHTML = `<div class="qc-not-found">スライドがありません</div>`;
    return;
  }
  state.presentPage = Math.max(0, Math.min(state.presentPage, pages.length - 1));

  const draw = () => {
    root.innerHTML = `
      <div class="qc-presenter" id="presenter-wrap">
        <div class="qc-presenter-stage" id="presenter-stage"></div>
        <div class="qc-presenter-counter">${state.presentPage + 1} / ${pages.length}</div>
      </div>
    `;
    const stage = document.getElementById("presenter-stage");
    attachMarpShadow(stage, pages[state.presentPage].html, slide.css);

    document.getElementById("presenter-wrap").addEventListener("click", (e) => {
      const target = e.composedPath()[0];
      if (target && (target.tagName === "A" || target.tagName === "IMG")) return;
      if (e.clientX < window.innerWidth / 2) {
        state.presentPage = Math.max(0, state.presentPage - 1);
      } else {
        state.presentPage = Math.min(pages.length - 1, state.presentPage + 1);
      }
      draw();
    });
  };

  if (presenterKeyHandler) {
    window.removeEventListener("keydown", presenterKeyHandler);
  }
  presenterKeyHandler = (e) => {
    if (e.key === "ArrowLeft") {
      state.presentPage = Math.max(0, state.presentPage - 1);
      draw();
    } else if (e.key === "ArrowRight") {
      state.presentPage = Math.min(pages.length - 1, state.presentPage + 1);
      draw();
    }
  };
  window.addEventListener("keydown", presenterKeyHandler);
  draw();
}

function applyEmbeds(el) {
  if (window.qiitaEmbedInit) {
    try {
      window.qiitaEmbedInit.executeScriptTagsInElement(el);
      window.qiitaEmbedInit.applyMathJax(el);
    } catch (_) {}
  }
}

async function renderAll() {
  const params = new URLSearchParams(window.location.search);
  const isPresent = window.location.pathname.startsWith("/slides/") && params.get("present") === "1";

  if (!isPresent) {
    await fetchSidebarData();
    const currentPath = window.location.pathname + window.location.search;
    root.innerHTML = `
      <div class="qc-layout${state.sidebarOpen ? "" : " sidebar-closed"}">
        ${renderSidebarHtml(currentPath)}
        <main class="qc-main" id="qc-main"></main>
      </div>
    `;

    root.querySelector("#toggle-sidebar").addEventListener("click", () => {
      state.sidebarOpen = !state.sidebarOpen;
      localStorage.setItem("openSidebarState", String(state.sidebarOpen));
      renderAll();
    });

    const sortSel = root.querySelector("#sort-select");
    if (sortSel) {
      sortSel.addEventListener("change", (e) => {
        state.sortBy = e.target.value;
        localStorage.setItem("qiitaCliSortBy", state.sortBy);
        renderAll();
      });
    }

    const btnNewArticle = root.querySelector("#btn-new-article");
    if (btnNewArticle) {
      btnNewArticle.addEventListener("click", async () => {
        const res = await fetch("/api/items", { method: "POST" });
        const json = await res.json();
        if (json.basename) {
          navigate(`/items/show?basename=${encodeURIComponent(json.basename)}`);
        }
      });
    }

    const btnNewSlide = root.querySelector("#btn-new-slide");
    if (btnNewSlide) {
      btnNewSlide.addEventListener("click", async () => {
        const res = await fetch("/api/slides", { method: "POST" });
        const json = await res.json();
        if (json.basename) {
          navigate(`/slides/show?basename=${encodeURIComponent(json.basename)}`);
        }
      });
    }

    root.querySelectorAll("details[data-persist-key]").forEach((det) => {
      det.addEventListener("toggle", () => {
        localStorage.setItem(det.dataset.persistKey, String(det.open));
      });
    });

    root.querySelectorAll("a[data-spa-link='true']").forEach((a) => {
      a.addEventListener("click", (e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        navigate(a.getAttribute("href"));
      });
    });

    await renderMainContent(root.querySelector("#qc-main"));
  } else {
    await renderMainContent(root);
  }
}

window.addEventListener("popstate", () => renderAll());

function connectHotReload() {
  const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
  const ws = new WebSocket(`${proto}//${window.location.host}`);
  ws.addEventListener("message", () => {
    renderAll();
  });
  ws.addEventListener("close", () => {
    setTimeout(connectHotReload, 2000);
  });
}

connectHotReload();
renderAll();
