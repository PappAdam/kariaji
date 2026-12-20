document.addEventListener("DOMContentLoaded", () => {
    requireAuth(async () => {
        const inputs = [...document.querySelectorAll(".otp-input")];


        inputs.forEach((input, index) => {
            input.addEventListener("input", async (e) => {
                const val = e.target.value.replace(/\D/g, "");
                e.target.value = val.slice(0, 1);

                if (val && index < inputs.length - 1) {
                    inputs[index + 1].focus();
                }

                if (index == inputs.length - 1) {
                    const code = inputs.map((input) => input.value).join("")

                    const res = await apiRequest("/recovery", {
                        method: "POST",
                        body: JSON.stringify({code: code}),
                    });

                    const resp = document.querySelector("#recov-response");
                    resp.classList.remove("hidden")

                    if (res.ok) {
                        if (res.data.kind == "recovery") {
                            resp.innerHTML = "demeno vagy"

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
                        }
                        else {
                            resp.innerHTML = "Ezt valahogy mindig lesz akinek nem sikerül megjegyezni: A DOBOZON LEVO KOD NEM A NYITóKOD! MEGIS MIÉRT LENNE RáÍRVA??? AZ A KÓD MÉG MINDIG A KULCS AMIVEL TITKOSITJUK AZ ÜZENETEKET. -- mert amugy tok logikkus hogy az rajta van. nem? Na ugye."
                        }
                    }
                    else {
                        resp.innerHTML = `<span class="ascii-err">${res.data.code}<span>`
                    }
                }
            });

            input.addEventListener("focus", () => {
                input.select();
            });

            input.addEventListener("keydown", (e) => {
                if (/^[0-9]$/.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) {
                    input.value = "";
                }

                if (e.key === "Backspace" && !input.value && index > 0) {
                    inputs[index - 1].focus();
                }
                if (e.key === "ArrowLeft" && index > 0) {
                    inputs[index - 1].focus();
                }
                if (e.key === "ArrowRight" && index < inputs.length - 1) {
                    inputs[index + 1].focus();
                } 
            });

            input.addEventListener("paste", (e) => {
                e.preventDefault();
                const digits = (e.clipboardData || window.clipboardData)
                    .getData("text")
                    .replace(/\D/g, "")
                    .slice(0, inputs.length);

                digits.split("").forEach((digit, i) => {
                    inputs[i].value = digit;
                });

                const nextIndex = Math.min(digits.length, inputs.length - 1);
                inputs[nextIndex].focus();
            });
        });

        function getOtpCode() {
            ;
        }


    });
});
