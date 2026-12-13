// Firefox offers "browser", Chrome and Edge offer "chrome". Both understand Promises.
const api = globalThis.browser ?? globalThis.chrome;
const HOST = "de.clavendo.host";
const $ = (id) => document.getElementById(id);

function say(text, isError = false) {
  const el = $("message");
  el.textContent = text;
  el.className = isError ? "error" : "";
}

/// Translates Error Codes of the Host in understandable Messages.
function describe(response) {
  switch (response.code) {
    case "app_not_running":
      return "Clavendo isn't running. Start the App and unlock the vault.";
    case "locked":
      return "The Vault is locked. Unlock it in the App.";
    case "not_found":
      return "No matching entry for this site.";
    case "disabled":
      return "The Browser-Extension is disabled. Activate it in Clavendo in the Settings";
    case "approval_required":
      return "Allow the Access in the Clavendo-Window and click here again";
    case "denied":
      return "The Access was denied. Try again in one Minute";
    default:
      return response.message || "Unknown Error.";
  }
}

/// Sends a Request to the Host. Errors of Browser (e.g. Host not
/// registered) will be translated to the same format like errors of the app.
async function ask(request) {
  try {
    return await api.runtime.sendNativeMessage(HOST, request);
  } catch (e) {
    return {
      type: "error",
      code: "host",
      message: `Connection to Clavendo not configured (${e?.message ?? e}).`,
    };
  }
}

/// Will be added to the website. The Function needs to be closed:
/// It doesn't see any Variable from popup.js, just the own parameters.
function fillForm(username, password) {
  const isVisible = (el) => {
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    return (
      r.width > 0 && r.height > 0 &&
      s.visibility !== "hidden" && s.display !== "none" &&
      !el.disabled && !el.readOnly
    );
  };

  // The native Setter works around frameworks like React, that survey "value".
  const setValue = (el, value) => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    setter.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  };

  const inputs = [...document.querySelectorAll("input")].filter(isVisible);
  const pw = inputs.find((el) => el.type === "password");
  const textFields = inputs.filter((el) => ["text", "email", "tel"].includes(el.type));

  let userField = null;
  if (pw) {
    // The last Text Input BEFORE the password field is normally the username.
    const before = textFields.filter(
      (el) => el.compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING
    );
    userField = before[before.length - 1] ?? null;
  } else {
    // Two Step Login: First just the Username.
    userField = textFields[0] ?? null;
  }

  if (userField && username) setValue(userField, username);
  if (pw) setValue(pw, password);
  return { user: Boolean(userField), password: Boolean(pw) };
}

async function fill(tab, entry) {
  // The site will be delivered, the app checks the domain again.
  const creds = await ask({ type: "get_credentials", id: entry.id, url: tab.url });
  if (creds.type !== "credentials") return say(describe(creds), true);

  try {
    const [{ result }] = await api.scripting.executeScript({
      target: { tabId: tab.id },
      func: fillForm,
      args: [creds.username, creds.password],
    });
    if (result.user || result.password) {
      window.close();
    } else {
      say("No Login Field on this site found.", true);
    }
  } catch {
    say("Nothing can be filled on this site.", true);
  }
}

function renderEntries(tab, entries) {
  const list = $("list");
  list.replaceChildren();
  for (const entry of entries) {
    // textContent instead of innerHTML: Entries will never be executed as HTML.
    const title = document.createElement("span");
    title.className = "entry-title";
    title.textContent = entry.title;
    const user = document.createElement("span");
    user.className = "entry-user";
    user.textContent = entry.username;

    const button = document.createElement("button");
    button.type = "button";
    button.append(title, user);
    button.addEventListener("click", () => fill(tab, entry));

    const li = document.createElement("li");
    li.append(button);
    list.append(li);
  }
}

async function init() {
  const [tab] = await api.tabs.query({ active: true, currentWindow: true });
  if (!tab?.url || !/^https?:/.test(tab.url)) {
    return say("Not available on this site.", true);
  }

  const response = await ask({ type: "search", url: tab.url });
  if (response.type !== "matches") return say(describe(response), true);

  if (response.entries.length === 0) {
    return say(`No Entries for ${new URL(tab.url).hostname}.`);
  }
  say("Choose to fill out:");
  renderEntries(tab, response.entries);
}

init();