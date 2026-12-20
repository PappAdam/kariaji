const API_BASE = "/api";

async function apiRequest(path, options = {}) {
    const headers = new Headers(options.headers || {});
    if (!headers.has("Accept")) {
        headers.set("Accept", "application/json");
    }
    if (options.body && !headers.has("Content-Type")) {
        headers.set("Content-Type", "application/json");
    }

    const response = await fetch(`${API_BASE}${path}`, {
        credentials: "include",
        ...options,
        headers,
    });

    const rawText = await response.text();
    let data = null;
    if (rawText) {
        try {
            data = JSON.parse(rawText);
        } catch {
            data = rawText;
        }
    }

    return { ok: response.ok, status: response.status, data, rawText };
}

function formatApiError(res) {
    if (!res) return "Ismeretlen hiba";
    if (res.data && typeof res.data === "object" && res.data.code) {
        const codeMessages = {
            EmailOrPasswordInvalid: "Hibás e-mail cím vagy jelszó.",
            PasswordAuthNotSet: "Ehhez a felhasználóhoz nincs jelszavas belépés beállítva.",
            SessionTokenMissing: "Hiányzik a munkamenet-süti. Jelentkezz be.",
            SessionTokenFormatInvalid: "Érvénytelen munkamenet-token formátum. Jelentkezz be újra.",
            SessionTokenExpired: "A munkameneted lejárt. Jelentkezz be újra.",
            UserNotAuthorized: "Hitelesítés szükséges.",
            UserWithEmailAlreadyExists: "Ezzel az e-mail címmel már létezik fiók.",
            InvalidRecoveryCode: "Érvénytelen helyreállító kód.",
            ValidationFailed: "Érvénytelen adatok. Ellenőrizd a nevet, az e-mail címet és a jelszót (min. 8 karakter).",
            ServerError: "Belső szerverhiba.",
        };
        const base = codeMessages[res.data.code] || res.data.code;
        if (res.data.code === "ValidationFailed" && res.data.args) {
            return `${base} (${JSON.stringify(res.data.args)})`;
        }
        return `${base} [${res.data.code}]`;
    }
    if (typeof res.data === "string" && res.data.trim()) {
        return `${res.status}: ${res.data}`;
    }
    return `HTTP ${res.status}`;
}

async function fetchCurrentUser() {
    const res = await apiRequest("/me", { method: "GET" });
    if (res.ok && res.data && typeof res.data === "object" && res.data.user && res.data.user.id) {
        return res.data.user;
    }
    return null;
}

async function requireAuth(onAuthenticated) {
    const gate = document.getElementById("auth-gate");
    const shell = document.getElementById("app-shell");

    try {
        const user = await fetchCurrentUser();
        if (!user) {
            window.location.replace("/login.html");
            return null;
        }

        const badge = document.getElementById("user-badge");
        if (badge) {
            badge.innerHTML = "";
            const label = document.createTextNode("operátor: ");
            const strong = document.createElement("strong");
            strong.textContent = `${user.family_name} ${user.given_name}`;
            const emailText = document.createTextNode(` <${user.email}>`);
            badge.append(label, strong, emailText);
        }

        const quickLogout = document.getElementById("nav-logout");
        if (quickLogout) {
            quickLogout.addEventListener("click", async (e) => {
                e.preventDefault();
                await logoutSession("This");
            });
        }

        if (gate) gate.classList.add("hidden");
        if (shell) shell.classList.remove("hidden");

        if (typeof onAuthenticated === "function") {
            await onAuthenticated(user);
        }
        return user;
    } catch {
        if (gate) {
            gate.textContent = "> kapcsolati hiba a kariaji_server elérésekor. Átirányítás a bejelentkezéshez...";
        }
        setTimeout(() => window.location.replace("/login.html"), 900);
        return null;
    }
}

async function logoutSession(fromDevice = "This") {
    try {
        await apiRequest("/auth/logout", {
            method: "POST",
            body: JSON.stringify({ from_device: fromDevice }),
        });
    } finally {
        window.location.replace("/login.html");
    }
}

function setStatus(el, message, kind = "") {
    if (!el) return;
    el.textContent = message;
    el.className = el.className
        .split(" ")
        .filter((c) => c !== "ok" && c !== "err" && c !== "warn")
        .concat(kind ? [kind] : [])
        .join(" ");
}
