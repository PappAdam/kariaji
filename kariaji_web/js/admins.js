document.addEventListener("DOMContentLoaded", () => {
    requireAuth(async () => {
        const form = document.getElementById("admins-filter-form");
        const input = document.getElementById("admin-name-filter");
        const statusEl = document.getElementById("admins-status");
        const resultsEl = document.getElementById("admins-results");

        async function loadAdmins(nameQuery = "") {
            setStatus(statusEl, "> /admins lekérdezése...", "warn");
            resultsEl.innerHTML = "";

            const trimmed = nameQuery.trim();
            const query = trimmed ? `?name=${encodeURIComponent(trimmed)}` : "";

            try {
                const res = await apiRequest(`/admins${query}`, { method: "GET" });
                if (!res.ok) {
                    setStatus(statusEl, `> sikertelen lekérdezés: ${formatApiError(res)}`, "err");
                    return;
                }

                const rows = Array.isArray(res.data) ? res.data : [];
                if (rows.length === 0) {
                    setStatus(statusEl, "> 0 találat érkezett.", "warn");
                    return;
                }

                setStatus(statusEl, `> ${rows.length} találat (azt egy sem dolgozik).`, "ok");
                renderAdminRows(resultsEl, rows);
            } catch {
                setStatus(statusEl, "> hálózati hiba a /admins lekérdezése közben.", "err");
            }
        }

        function renderAdminRows(container, rows) {
            const allStandard = rows.every(
                (item) =>
                    item &&
                    typeof item === "object" &&
                    !Array.isArray(item) &&
                    "name" in item &&
                    "role" in item &&
                    "email" in item &&
                    Object.keys(item).length <= 4
            );

            if (allStandard) {
                const table = document.createElement("table");
                table.className = "data-table";

                const thead = document.createElement("thead");
                thead.innerHTML = "<tr><th>#</th><th>név</th><th>email</th><th>elérhető</th></tr>";
                table.appendChild(thead);

                const tbody = document.createElement("tbody");
                rows.forEach((row, idx) => {
                    const tr = document.createElement("tr");

                    const tdIdx = document.createElement("td");
                    tdIdx.textContent = String(idx + 1).padStart(2, "0");

                    const tdName = document.createElement("td");
                    tdName.textContent = String(row.name ?? "");

                    const tdRole = document.createElement("td");
                    tdRole.className = "role-pill";
                    tdRole.textContent = String(row.email ?? "");

                    const tdAcc = document.createElement("td");
                    tdAcc.className = "ascii-err";
                    tdAcc.textContent = String(row.is_available ? "igen" : "nem");

                    tr.append(tdIdx, tdName, tdRole, tdAcc);
                    tbody.appendChild(tr);
                });

                table.appendChild(tbody);
                container.appendChild(table);
                return;
            }

            const pre = document.createElement("pre");
            pre.className = "terminal-output";
            pre.textContent = JSON.stringify(rows, null, 2);
            container.appendChild(pre);
        }

        form.addEventListener("submit", async (e) => {
            e.preventDefault();
            await loadAdmins(input.value);
        });

        await loadAdmins("");
    });
});
