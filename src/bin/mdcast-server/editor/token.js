// The bearer token: kept in localStorage so a reload does not ask again,
// entered through the token dialog.

const KEY = "mdcast-editor-token";

export function loadToken() {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

function save(token) {
  try {
    if (token) localStorage.setItem(KEY, token);
    else localStorage.removeItem(KEY);
  } catch {
    // Storage disabled (private mode, policy): the token lives for this page only.
  }
}

export function forgetToken() {
  save(null);
}

// Resolves to the entered token, or null when the dialog is dismissed.
export function askToken(reason) {
  const dialog = document.getElementById("token-dialog");
  const form = dialog.querySelector("form");
  const input = document.getElementById("token-input");
  document.getElementById("token-reason").textContent = reason;
  input.value = "";
  return new Promise((resolve) => {
    const finish = (token) => {
      form.removeEventListener("submit", onSubmit);
      dialog.removeEventListener("close", onClose);
      if (dialog.open) dialog.close();
      resolve(token);
    };
    // Submission is intercepted, never sent: the CSP forbids form actions.
    const onSubmit = (e) => {
      e.preventDefault();
      const token = input.value.trim();
      if (!token) return;
      save(token);
      finish(token);
    };
    const onClose = () => finish(null);
    form.addEventListener("submit", onSubmit);
    dialog.addEventListener("close", onClose);
    document.getElementById("token-cancel").onclick = () => finish(null);
    dialog.showModal();
    input.focus();
  });
}
