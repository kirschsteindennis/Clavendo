// Zugriff auf Rust-Befehle und das Dialog-Plugin (dank "withGlobalTauri": true)
const { invoke } = window.__TAURI__.core;
const { open } = window.__TAURI__.dialog;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
const SCREENS = ["setup", "unlock", "main"];

let currentId = null;     // null = new, not saved entry
let deleteArmed = false;  // Two-Click-Confirmation at deleting
let allEntries = [];      // last loaded List from Backend (without passwords)
let filter = "all";       // "all" | "web" | "app"

// === Helper Functions ===

function showScreen(name) {
  for (const s of SCREENS) $(`screen-${s}`).hidden = s !== name;
}

function showView(name) {
  $("view-entries").hidden = name !== "entries";
  $("view-settings").hidden = name !== "settings";
  $("nav-settings").classList.toggle("active", name === "settings");
  for (const btn of document.querySelectorAll("[data-filter]")) {
    btn.classList.toggle("active", name === "entries" && btn.dataset.filter === filter);
  }
}

function setText(id, text) {
  $(id).textContent = text ?? "";
}

/// Locks a Button, if a (prob. slow) Action runs
async function busy(button, action) {
  button.disabled = true;
  try {
    await action();
  } finally {
    button.disabled = false;
  }
}

/// "system" removes the Attribute, the the OS decides
function applyTheme(theme) {
  const root = document.documentElement;
  if (theme === "light" || theme === "dark") {
    root.setAttribute("data-theme", theme);
  } else {
    root.removeAttribute("data-theme");
  }
}

/// From the Title a hard coded color will be chosen (same Title = same color).
function hueOf(text) {
  let h = 0;
  for (const ch of text) h = (h * 31 + ch.codePointAt(0)) % 360;
  return h;
}

function paintAvatar(el, title) {
  const t = title.trim();
  el.textContent = t ? Array.from(t)[0].toUpperCase() : "+";
  el.style.background = t ? `hsl(${hueOf(t)} 55% 48%)` : "";
}

function toUInt(value) {
  return Math.max(0, Math.round(Number(value)) || 0);
}

let toastTimer;
function toast(text) {
  const el = $("toast");
  el.textContent = text;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.hidden = true; }, 2500);
}

/// Copy is only possible at saved entries, since the value is read from the vault
function setCopyButtons(enabled) {
  $("btn-copy-user").hidden = !enabled;
  $("btn-copy-pw").hidden = !enabled;
  $("autotype-card").hidden = !enabled;
}

// === Approvals for Browser ===

let approvalTimer;

function closeApproval() {
  clearTimeout(approvalTimer);
  $("approval").hidden = true;
}

// The Backend publishes: A Website wants access
listen("browser-approval", (ev) => {
  setText("approval-host", String(ev.payload)); // textContent: never as HTML
  $("approval").hidden = false;
  // The Request will time out after two minutes, then the dialog is also disappearing
  clearTimeout(approvalTimer);
  approvalTimer = setTimeout(closeApproval, 120000);
  // Focus on "Reject": an accidental Enter isn't allowing anything
  $("approval-deny").focus();
});

async function answerApproval(allow) {
  closeApproval();
  try {
    await invoke("answer_browser_approval", { allow });
  } catch (e) {
    toast(String(e));
  }
}

$("approval-allow").addEventListener("click", () => answerApproval(true));
$("approval-deny").addEventListener("click", () => answerApproval(false));

// === Auto-Type ===

// The Window disappears, Rust waits 4 Seconds and then types
// The Command only returns, if everything is typed
async function autoType(mode) {
  if (!currentId) return;
  setText("entry-error", "");
  try {
    await invoke("auto_type", { id: currentId, mode });
  } catch (e) {
    setText("entry-error", String(e));
  }
}

$("btn-autotype").addEventListener("click", () => autoType("login"));
$("btn-autotype-pw").addEventListener("click", () => autoType("password"));

// Shortcut: Search focussed (or Passwordfield, if locked).
listen("quick-open", () => {
  if (!$("screen-main").hidden) {
    showView("entries");
    $("search").focus();
    $("search").select();
  } else if (!$("screen-unlock").hidden) {
    $("unlock-pw").focus();
  }
});

// === Browser Connection ===

$("btn-setup-browser").addEventListener("click", async () => {
  try {
    await invoke("setup_browser");
    settingsMessage("Browser-Connection set up. Please reload the Extension inside of the Browser.", false);
  } catch (e) {
    settingsMessage(String(e), true);
  }
});

// === Updates ===

function updateMessage(text, isError = false) {
  const el = $("update-msg");
  el.textContent = text;
  el.style.color = isError ? "var(--danger)" : "";
}

// silent = true: beim Start. Fehler (z. B. offline) werden dann nicht angezeigt.
async function checkUpdates(silent) {
  if (!silent) updateMessage("Searching for Updates …");
  try {
    const s = await invoke("check_update");
    if (s.available) {
      $("update-row").hidden = false;
      $("btn-install-update").textContent = `Install Version ${s.available} and restart`;
      updateMessage(`Version ${s.available} is available.`);
      if (silent) toast(`Update ${s.available} available (Settings)`);
    } else if (!silent) {
      updateMessage("Clavendo is Up-to-date.");
    }
  } catch (e) {
    if (!silent) updateMessage(String(e), true);
  }
}

$("btn-check-update").addEventListener("click", () => checkUpdates(false));

$("btn-install-update").addEventListener("click", async () => {
  const btn = $("btn-install-update");
  btn.disabled = true;
  updateMessage("Download and install …");
  try {
    await invoke("install_update"); // App restarts afterwards
  } catch (e) {
    updateMessage(String(e), true);
    btn.disabled = false;
  }
});

// === Start ===

async function init() {
  const settings = await invoke("get_settings");
  applyTheme(settings.theme);

  const status = await invoke("get_status");
  setText("path-setup", status.vaultPath);
  setText("path-unlock", status.vaultPath);

  if (status.unlocked) {
    await enterMain();
  } else if (status.vaultExists) {
    showScreen("unlock");
    $("unlock-pw").focus();
  } else {
    showScreen("setup");
    $("setup-pw").focus();
  }
}

async function enterMain() {
  showScreen("main");
  filter = "all";
  showView("entries");
  newEntry();
  await refreshList();
}

/// Cleans up the UI and restarts (after Locking or Path Change).
async function resetToStart() {
  closeApproval();
  allEntries = [];
  currentId = null;
  newEntry(); // also removes the Password from the form
  $("entry-list").replaceChildren();
  $("search").value = "";
  await init();
  checkUpdates(true);
}

// === Setup, Unlock, Lock ===

$("form-setup").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  setText("setup-error", "");
  const pw = $("setup-pw").value;
  if (pw !== $("setup-pw2").value) {
    return setText("setup-error", "The Passwords don't match.");
  }
  await busy($("btn-setup"), async () => {
    try {
      await invoke("create_vault", { masterPassword: pw });
      $("setup-pw").value = "";
      $("setup-pw2").value = "";
      await enterMain();
    } catch (e) {
      setText("setup-error", String(e));
    }
  });
});

$("form-unlock").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  setText("unlock-error", "");
  await busy($("btn-unlock"), async () => {
    try {
      await invoke("unlock_vault", { masterPassword: $("unlock-pw").value });
      $("unlock-pw").value = "";
      await enterMain();
    } catch (e) {
      setText("unlock-error", String(e));
    }
  });
});

$("btn-lock").addEventListener("click", async () => {
  await invoke("lock_vault");
  await resetToStart();
});

// === Navigation ===

for (const btn of document.querySelectorAll("[data-filter]")) {
  btn.addEventListener("click", () => {
    filter = btn.dataset.filter;
    showView("entries");
    renderList();
  });
}

$("nav-settings").addEventListener("click", async () => {
  await loadSettingsForm();
  showView("settings");
});

// === List ===

function matchesFilter(entry) {
  // A "Website" has an URL with a dot as a minimum. An App just the Name without dot.
  const isWeb = entry.urls.some((u) => u.includes("."));
  if (filter === "web") return isWeb;
  if (filter === "app") return entry.urls.length > 0 && !isWeb;
  return true;
}

async function refreshList() {
  allEntries = await invoke("list_entries", { query: $("search").value });
  renderList();
}

function renderList() {
  const list = $("entry-list");
  list.replaceChildren();

  const visible = allEntries.filter(matchesFilter);
  if (visible.length === 0) {
    const li = document.createElement("li");
    li.className = "empty";
    li.textContent = "No Entries";
    list.append(li);
    return;
  }

  for (const entry of visible) {
    // textContent instead of innerHTML: Text from Inputs will never be executed as HTML.
    const li = document.createElement("li");
    if (entry.id === currentId) li.classList.add("selected");

    const avatar = document.createElement("div");
    avatar.className = "avatar";
    paintAvatar(avatar, entry.title);

    const text = document.createElement("div");
    text.className = "li-text";
    const title = document.createElement("div");
    title.className = "li-title";
    title.textContent = entry.title;
    const sub = document.createElement("div");
    sub.className = "li-sub";
    sub.textContent = entry.username;
    text.append(title, sub);

    li.append(avatar, text);
    li.addEventListener("click", () => selectEntry(entry));
    list.append(li);
  }
}

$("search").addEventListener("input", refreshList);

// === Formular ===

function resetDeleteButton() {
  deleteArmed = false;
  $("btn-delete").textContent = "Delete";
}

function newEntry() {
  currentId = null;
  $("form-entry").reset();
  setText("gen-length-label", $("gen-length").value);
  $("f-password").type = "password";
  $("btn-toggle").textContent = "Show";
  $("btn-delete").hidden = true;
  setCopyButtons(false);
  setText("entry-error", "");
  setText("detail-heading", "New Entry");
  paintAvatar($("detail-avatar"), "");
  resetDeleteButton();
}

async function selectEntry(entry) {
  currentId = entry.id;
  resetDeleteButton();
  setText("entry-error", "");
  setText("detail-heading", entry.title);
  paintAvatar($("detail-avatar"), entry.title);

  $("f-title").value = entry.title;
  $("f-urls").value = entry.urls.join(", ");
  $("f-username").value = entry.username;
  $("f-notes").value = entry.notes;
  $("f-password").value = "";
  $("f-password").type = "password";
  $("btn-toggle").textContent = "Show";
  $("btn-delete").hidden = false;
  setCopyButtons(true);
  renderList(); // highlights the chosen entry

  try {
    $("f-password").value = await invoke("get_password", { id: entry.id });
  } catch (e) {
    setText("entry-error", String(e));
  }
}

// Header with Symbol and Title follows the Titlefield live
$("f-title").addEventListener("input", () => {
  const title = $("f-title").value;
  paintAvatar($("detail-avatar"), title);
  setText("detail-heading", title.trim() || "New Entry");
});

$("btn-new").addEventListener("click", async () => {
  newEntry();
  renderList();
  $("f-title").focus();
});

$("btn-toggle").addEventListener("click", () => {
  const field = $("f-password");
  const show = field.type === "password";
  field.type = show ? "text" : "password";
  $("btn-toggle").textContent = show ? "Hide" : "Show";
});

$("form-entry").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  setText("entry-error", "");
  const input = {
    id: currentId,
    title: $("f-title").value,
    username: $("f-username").value,
    password: $("f-password").value,
    urls: $("f-urls").value.split(",").map((s) => s.trim()).filter(Boolean),
    notes: $("f-notes").value,
  };
  try {
    const saved = await invoke("save_entry", { input });
    currentId = saved.id;
    $("btn-delete").hidden = false;
    setCopyButtons(true);
    await refreshList();
  } catch (e) {
    setText("entry-error", String(e));
  }
});

$("btn-delete").addEventListener("click", async () => {
  // First click asks, second deletes
  if (!deleteArmed) {
    deleteArmed = true;
    $("btn-delete").textContent = "Are you sure to delete?";
    return;
  }
  try {
    await invoke("delete_entry", { id: currentId });
    newEntry();
    await refreshList();
  } catch (e) {
    setText("entry-error", String(e));
  }
});

// === Generator ===

$("gen-length").addEventListener("input", () => {
  setText("gen-length-label", $("gen-length").value);
});

$("btn-generate").addEventListener("click", async () => {
  try {
    const password = await invoke("generate_password", {
      options: {
        length: Number($("gen-length").value),
        lowercase: true,
        uppercase: true,
        digits: true,
        symbols: $("gen-symbols").checked,
        avoidAmbiguous: $("gen-ambiguous").checked,
      },
    });
    $("f-password").value = password;
    // Make visible, so the new password can be checked
    $("f-password").type = "text";
    $("btn-toggle").textContent = "Hide";
  } catch (e) {
    setText("entry-error", String(e));
  }
});

// === Settings ===

function settingsMessage(text, isError) {
  const el = $("settings-msg");
  el.textContent = text;
  el.className = isError ? "error" : "ok";
}

async function loadSettingsForm() {
  const s = await invoke("get_settings");
  setText("set-path", s.vaultPath);
  $("set-autolock").value = s.autoLockMinutes;
  $("set-clipboard").value = s.clipboardClearSeconds;
  $("set-theme").value = s.theme;
  $("set-browser").checked = s.browserIntegration;
  setText("set-version", await invoke("app_version"));
  settingsMessage("", false);
}

$("btn-save-settings").addEventListener("click", async () => {
  try {
    const s = await invoke("save_preferences", {
      prefs: {
        autoLockMinutes: toUInt($("set-autolock").value),
        clipboardClearSeconds: toUInt($("set-clipboard").value),
        theme: $("set-theme").value,
        browserIntegration: $("set-browser").checked,
      },
    });
    applyTheme(s.theme);
    // The Backend limits the values, we show the really saved ones.
    $("set-autolock").value = s.autoLockMinutes;
    $("set-clipboard").value = s.clipboardClearSeconds;
    settingsMessage("Saved.", false);
  } catch (e) {
    settingsMessage(String(e), true);
  }
});

$("btn-move").addEventListener("click", async () => {
  try {
    const folder = await open({ directory: true, title: "Choose Target Folder for Vault" });
    if (!folder) return; // abgebrochen
    await invoke("move_vault", { folder });
    await resetToStart(); // Vault is locked, unlock screen shows the new path
  } catch (e) {
    settingsMessage(String(e), true);
  }
});

$("btn-use").addEventListener("click", async () => {
  try {
    const file = await open({
      multiple: false,
      directory: false,
      title: "Choose Vault-File",
      filters: [{ name: "Vault", extensions: ["rpwm"] }],
    });
    if (!file) return; // aborted
    await invoke("use_vault_file", { file });
    await resetToStart();
  } catch (e) {
    settingsMessage(String(e), true);
  }
});

// === Clipboard ===

async function copyField(field, label) {
  if (!currentId) return;
  setText("entry-error", "");
  try {
    await invoke("copy_secret", { id: currentId, field });
    const s = await invoke("get_settings");
    toast(`${label} copied, will be deleted in ${s.clipboardClearSeconds} s`);
  } catch (e) {
    setText("entry-error", String(e));
  }
}

$("btn-copy-user").addEventListener("click", () => copyField("username", "Username"));
$("btn-copy-pw").addEventListener("click", () => copyField("password", "Password"));

// === Auto-Lock ===

// UI only publishes "active" (at maximum every 5 seconds). Lock happens in backend
let lastPing = 0;
function reportActivity() {
  const now = Date.now();
  if (now - lastPing < 5000) return;
  lastPing = now;
  invoke("touch_activity").catch(() => {});
}
for (const ev of ["mousemove", "mousedown", "keydown", "wheel"]) {
  window.addEventListener(ev, reportActivity, { passive: true });
}

// Backend has locked (inactivity or minimizing): Back to Unlock Screen
listen("vault-locked", () => resetToStart());

init();