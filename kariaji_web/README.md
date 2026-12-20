# Kariaji Web

Statikus HTML, CSS és vanilla JavaScript felület a `kariaji_server` backendhez, `nginx` mögött futtatva.

## Oldalak

- `login.html` — Bejelentkezés és regisztráció (`POST /api/auth/login`, `POST /api/auth/register`).
- `index.html` — Hitelesített operátori konzol (`GET /api/me`, `GET /api/health`, `POST /api/auth/logout`).
- `admins.html` — Admin nyilvántartás és szűrés (`GET /api/admins?name=...`).
- `recovery.html` — Helyreállító kód beküldése (`POST /api/recovery`, törzs: `{"code": "..."}`).

A `login.html` kivételével minden oldal betöltéskor ellenőrzi a `GET /api/me` végpontot, és bejelentkezés nélkül átirányít a `login.html` oldalra.

## Teljes rendszer indítása (Frontend + Backend + Postgres)

A projekt gyökeréből (`/home/padam/dev/kariaji`):

```bash
docker compose up --build -d
```

Ez elindítja a `postgres`, `server` (`kariaji_server`) és `web` (`kariaji_web` nginx a `http://localhost:4200` címen) konténereket közös hálózaton, ahol az `/api/` kérések a `server:3000` backendre vannak továbbítva.

Opcionális `RECOVERY_CODE` környezeti változóval megadható az elvárt helyreállító kód a `/recovery` végponthoz.

## Önálló futtatás (helyi `cargo run` mellett)

1. Indítsd el a Postgres-t és a backendet a `kariaji_server` mappából (`cargo run`).
2. Indítsd el a `kariaji_web` konténert (`http://localhost:4200` -> `host.docker.internal:3000`):
   ```bash
   docker compose up -d
   ```
