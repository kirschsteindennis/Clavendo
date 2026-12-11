// Acces to Rust-Commands (thanks to "withGlobalTauri": true)
const { invoke } = window.__TAURI__.core;

const $ = (id) => document.getElementById(id);
const SCREENS = ["setup", "unlock", "main"];

let currentId = null;     // null = new, not saved Entry
let deleteArmed = false;  // for double-click-confirmation at deleting

// === Helper Functions ===

function showScreen(name) {
  for (const s of SCREENS) {
    $(`screen-${s}`).hidden = s !== name;
  }
}

function setText(id, text) {
  $(id).textContent = text ?? "";
}

/// Locks a button, while an (prob. slow) Action runs
async function busy(button, action) {
  button.disabled = true;
  try {
    await action();
  } finally {
    button.disabled = false;
  }
}

// === Start ===

async function init() {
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
  newEntry();
  await refreshList();
}

// === Setup and Unlocking ===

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
  newEntry(); // Form Values (inkl. Password) removed from UI
  $("entry-list").replaceChildren();
  $("search").value = "";
  showScreen("unlock");
  $("unlock-pw").focus();
});

// ---------- Liste ----------

async function refreshList() {
  const entries = await invoke("list_entries", { query: $("search").value });
  const list = $("entry-list");
  list.replaceChildren();

  for (const entry of entries) {
    // textContent statt innerHTML: so kann Text aus Einträgen nie als HTML ausgeführt werden.
    const li = document.createElement("li");
    if (entry.id === currentId) li.classList.add("selected");

    const title = document.createElement("strong");
    title.textContent = entry.title;
    const user = document.createElement("span");
    user.textContent = entry.username;

    li.append(title, user);
    li.addEventListener("click", () => selectEntry(entry));
    list.append(li);
  }
}

$("search").addEventListener("input", refreshList);

// ---------- Formular ----------

function resetDeleteButton() {
  deleteArmed = false;
  $("btn-delete").textContent = "Löschen";
}

function newEntry() {
  currentId = null;
  $("form-entry").reset();
  $("f-password").type = "password";
  $("btn-toggle").textContent = "Anzeigen";
  $("btn-delete").hidden = true;
  setText("entry-error", "");
  resetDeleteButton();
}

async function selectEntry(entry) {
  currentId = entry.id;
  resetDeleteButton();
  setText("entry-error", "");

  $("f-title").value = entry.title;
  $("f-urls").value = entry.urls.join(", ");
  $("f-username").value = entry.username;
  $("f-notes").value = entry.notes;
  $("f-password").type = "password";
  $("btn-toggle").textContent = "Anzeigen";
  $("btn-delete").hidden = false;

  try {
    $("f-password").value = await invoke("get_password", { id: entry.id });
  } catch (e) {
    setText("entry-error", String(e));
  }
  await refreshList(); // hebt den ausgewählten Eintrag hervor
}

$("btn-new").addEventListener("click", async () => {
  newEntry();
  await refreshList();
  $("f-title").focus();
});

$("btn-toggle").addEventListener("click", () => {
  const field = $("f-password");
  const show = field.type === "password";
  field.type = show ? "text" : "password";
  $("btn-toggle").textContent = show ? "Verbergen" : "Anzeigen";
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
    await refreshList();
  } catch (e) {
    setText("entry-error", String(e));
  }
});

$("btn-delete").addEventListener("click", async () => {
  // Erster Klick fragt nach, zweiter löscht wirklich.
  if (!deleteArmed) {
    deleteArmed = true;
    $("btn-delete").textContent = "Wirklich löschen?";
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

// ---------- Generator ----------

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
    // Generiertes Passwort sichtbar machen, damit man es prüfen kann
    $("f-password").type = "text";
    $("btn-toggle").textContent = "Verbergen";
  } catch (e) {
    setText("entry-error", String(e));
  }
});

// ---------- Los geht's ----------

init();