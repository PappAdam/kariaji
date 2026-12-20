document.addEventListener("DOMContentLoaded", async () => {
    const gate = document.getElementById("auth-gate");
    const authBox = document.getElementById("auth-shell");

    try {
        const user = await fetchCurrentUser();
        if (user) {
            window.location.replace("/index.html");
            return;
        }
    } catch {
    }

    if (gate) gate.classList.add("hidden");
    if (authBox) authBox.classList.remove("hidden");

    const loginForm = document.getElementById("login-form");
    const statusEl = document.getElementById("auth-status");

    loginForm.addEventListener("submit", async (e) => {
        e.preventDefault();
        const btn = loginForm.querySelector('button[type="submit"]');
        btn.disabled = true;
        setStatus(statusEl, "> hitelesítési adatok ellenőrzése...", "warn");

        const payload = {
            email: document.getElementById("login-email").value.trim(),
            password: document.getElementById("login-password").value,
        };

        try {
            const res = await apiRequest("/auth/login", {
                method: "POST",
                body: JSON.stringify(payload),
            });

            if (res.ok) {
                setStatus(statusEl, "> belépés engedélyezve. belépés a széfbe...", "ok");
                window.location.replace("/index.html");
                return;
            }
            setStatus(statusEl, `> belépés megtagadva: ${formatApiError(res)}`, "err");
        } catch {
            setStatus(statusEl, "> hálózati hiba: a szerver nem érhető el.", "err");
        } finally {
            btn.disabled = false;
        }
    });
});
