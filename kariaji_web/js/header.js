const currentScript = document.currentScript;
const activePage = currentScript.dataset.active;
const pageTitle = currentScript.dataset.title;

document.addEventListener("DOMContentLoaded", async () => {
    const siteHeader = document.querySelector(".site-header");
    if (!siteHeader) return;

    try {
        const response = await fetch("/header.html");
        if (!response.ok) throw new Error("Failed to load header.html");
        siteHeader.innerHTML = await response.text();

        
        const title = document.querySelector(".brand-title");
        title.innerHTML = pageTitle;

        document.querySelector(`#${activePage}`).classList.toggle("active");

        const res = await apiRequest("/status", { method: "GET" });
        const box_status = document.querySelector("#box-status");
        
        if (!res.ok) {
            box_status.innerHTML = "zárva";
        }
        else {            
            box_status.innerHTML = res.data ? "nyitva" : "zárva";
            if (res.data) {
                box_status.classList.toggle("active")
            }
        }
        
    } catch (err) {
        console.error(err);
    }
});
