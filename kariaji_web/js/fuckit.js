document.addEventListener("DOMContentLoaded", () => {
    requireAuth(async () => {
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
    });
});
