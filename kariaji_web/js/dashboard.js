document.addEventListener("DOMContentLoaded", () => {
    requireAuth(async (user) => {
        document.getElementById("me-id").textContent = String(user.id);
        document.getElementById("me-name").textContent = `${user.family_name} ${user.given_name}`;
        document.getElementById("me-email").textContent = user.email;
        document.getElementById("me-created").textContent = user.created_at;

        const healthEl = document.getElementById("health-status");
        try {
            const res = await apiRequest("/health", { method: "GET" });
            if (res.ok && res.data && res.data.status) {
                setStatus(healthEl, `> szerver /health: ${res.data.status}`, "ok");
            } else {
                setStatus(healthEl, `> szerver /health: ${formatApiError(res)}`, "err");
            }
        } catch {
            setStatus(healthEl, "> szerver /health: nem elérhető", "err");
        }

        const logoutThisBtn = document.getElementById("logout-this");
        const logoutAllBtn = document.getElementById("logout-all");
        const sessionStatus = document.getElementById("session-status");

        logoutThisBtn.addEventListener("click", async () => {
            setStatus(sessionStatus, "> jelenlegi munkamenet lezárása...", "warn");
            await logoutSession("This");
        });

        logoutAllBtn.addEventListener("click", async () => {
            setStatus(sessionStatus, "> összes aktív munkamenet visszavonása...", "warn");
            await logoutSession("All");
        });
    });
});
