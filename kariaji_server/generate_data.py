from typing_extensions import List, Tuple
from concurrent.futures import ProcessPoolExecutor
from argon2 import PasswordHasher
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
from uuid import uuid4
import base64
import calendar
import unicodedata
import datetime
import hashlib
import math
import os
from pathlib import Path
import random
import secrets

from sentence_generator import general_mondat, load_lines


def load_env_file(env_path: Path) -> dict[str, str]:
    values: dict[str, str] = {}
    if env_path.exists():
        for raw_line in env_path.read_text(encoding="utf-8").splitlines():
            line = raw_line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            key = key.strip()
            value = value.strip().strip('"').strip("'")
            if key:
                values[key] = value
    for key in list(values.keys()):
        if key in os.environ:
            values[key] = os.environ[key]
    for key in ("ENCRYPTION_KEY_CODE", "RECOVERY_CODE"):
        if key in os.environ:
            values[key] = os.environ[key]
    return values


ENV_VARS = load_env_file(Path(__file__).resolve().parent / ".env")
ENCRYPTION_KEY_CODE = ENV_VARS.get("ENCRYPTION_KEY_CODE", "985655").strip()
RECOVERY_CODE = ENV_VARS.get("RECOVERY_CODE", "298253").strip()

# Editable list of code types used in encrypted admin messages (keep snake_case naming).
CODE_TYPES = [
    "recovery_code",
    "backup_code",
    "maintenance_code",
    "override_code",
]

ANCHOR_DATE = datetime.date(2024, 7, 8)

csaladnevek = [n.lower().capitalize() for n in load_lines("csaladnevek", skip_header=True)]
keresztnevek = load_lines("keresztnevek")

user_count = 500

users = [
    f"{random.choice(csaladnevek)} {' '.join(random.sample(keresztnevek, 2 if random.randint(1, 10) > 7 else 1))}"
    for _ in range(user_count)
]

permission_types = ["admin"] * 5 + ["user"] * 12 + ["premium"] * 3 + ["pickatchu owner"]
user_permissions = [random.choice(permission_types) for _ in range(user_count)]

start = datetime.datetime(2006, 4, 18)
logtypes = [
    "New Card",
    "Card Activation",
    "Card Deactivation",
    "Card Used",
    "Card Use Rejected",
    "Password Changed",
    "Email Change",
    "Privilige Changed",
    "Lock calibratoin",
    "Box Defended",
    "Box repaired",
    "Quantom Reactor Bought",
    "Holy power harvested",
    "Mighty pickatchu aquired",
    "Uh",
    "General usage of the kariaji detected the return of thee astonishing wizarorous funcky monkey",
    "Desperate monetization attempt regarding the display of anime tiddies",
    "Foolish ambitions were put to rest",
    "YES INDEED",
    "Onkey possesed",
    "Modarate creativity detected",
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ&start_radio=1&pp=ygUIcmlja3JvbGygBwE%3D",
    "Rolling on the ricks",
    "Ricking on the rolls",
]

card_logs = logtypes[:5]
useful_other_logs = logtypes[5:11]
random_shit = logtypes[11:]

estimated_log_count = 10000
dev = math.log10(estimated_log_count)

elapsed_time_since_first = datetime.datetime.now() - start
mean_time_betw_logs = elapsed_time_since_first.total_seconds() / estimated_log_count

logs: List[Tuple[datetime.datetime, str, int]] = []
weighted_log_types = card_logs * 23 + useful_other_logs * 54 + random_shit
current_time = start
user_created = [None for _ in range(user_count)]

pw_matches = [None for i in range(user_count)]
possible_pw = ["Csikicsoki", "Csokicsiki", "heytheregirl", "candystore", "bigfun"]

messages = []

admin_idx = [i for i in range(user_count) if user_permissions[i] == "admin"]
for pw in possible_pw:
    pw_matches[random.choice(admin_idx)] = pw

i = 0
while current_time < datetime.datetime.now() - datetime.timedelta(hours=4):
    ui = random.randint(0, i)
    user = users[ui]
    if not user_created[ui]:
        user_created[ui] = current_time
        logs.append((current_time, "User created", ui))
        current_time += datetime.timedelta(seconds=random.randint(0, 60))

    logs.append((current_time, random.choice(weighted_log_types), ui))
    time_dev = random.gauss(mean_time_betw_logs, datetime.timedelta(hours=dev).total_seconds())
    current_time += datetime.timedelta(seconds=time_dev)

    if i < user_count - 1 and random.randint(1, 16) == 1:
        i += 1

    if random.randint(1, 2) == 1 and i > 10:
        messages.append((current_time + datetime.timedelta(seconds=random.randint(0, 1800) - 900), general_mondat(random.randint(1, 8), pw_matches[ui]), ui, random.choice(admin_idx)))

word_count = {}
for (_, message, user_i, _) in [message for message in messages if user_permissions[message[2]] == "admin"]:
    for word in message.split():
        word = word.strip(".!,?")
        if (word, user_i) not in word_count:
            word_count[(word, user_i)] = 0
        word_count[(word, user_i)] += 1

words = sorted(word_count.items(), key=lambda x: x[1] if len(x[0][0]) >= 8 else 0, reverse=True)[:4]

chosen_word = random.choice(words)

admin_i = chosen_word[0][1]

non_admin_candidates = [
    idx for idx in range(user_count)
    if user_permissions[idx] == "user" and user_created[idx] is not None
]
admin_candidates = [
    idx for idx in admin_idx
    if user_created[idx] is not None
]
incident_user_idx = random.choice(non_admin_candidates)
incident_admin_idx = random.choice(admin_candidates)

incident_user_first = users[incident_user_idx].split()[1]
incident_admin_first = users[incident_admin_idx].split()[1]

card_ts = (logs[-1][0] if logs else current_time) + datetime.timedelta(minutes=3)
logs.append((card_ts, "Card Used", incident_user_idx))

incident_messages = [
    (
        2,
        incident_user_idx,
        incident_admin_idx,
        f"Szia, lehet, hogy sikerült a kártyámat a dobozba ejtve lezárni a dobozt. Ilyenkor mi lenne a teendő? {incident_user_first}",
    ),
    (
        5,
        incident_admin_idx,
        incident_user_idx,
        f"Kedves {incident_user_first}! Hogy? Mármint hogy ez annyira teljes mértékben életszerűtlen, hogy nem igaz... Recovery mode-ba próbáltad rakni? Csatlakoztál az internethez rajta egyáltalán? Üdv: {incident_admin_first}",
    ),
    (
        8,
        incident_user_idx,
        incident_admin_idx,
        f"Kedves {incident_admin_first}! Kikérem magamnak. Teljes mértékben életszerű, hiszen ez történt. Igen, próbáltam, csatlakoztam az internethez is, de nem működik. Dobálja az errorokat, hogy nincs elérhető admin.... Tisztelettel: {incident_user_first}",
    ),
    (
        11,
        incident_admin_idx,
        incident_user_idx,
        f"Kedves {incident_user_first}! ??? Rég nem ezt csinálja a recovery sequence. Az újat használod? {incident_admin_first}",
    ),
    (
        14,
        incident_user_idx,
        incident_admin_idx,
        f"Kedves {incident_admin_first}! Ne nézz már hülyének... De ha nem az újat használnám (amit nyilván használok, egyértelműen), mi lenne az aktiváló kötés? Üdv {incident_user_first}",
    ),
    (
        17,
        incident_admin_idx,
        incident_user_idx,
        "Az ujban csak a 0 es 11 kozti szamok legyenek igazak, ha azok: 1, 2, 3, 8. A maradékot meg a dobozka.duckdns.org oldalon meg tudod oldani. Kell segítség ezen kívül?",
    ),
    (
        20,
        incident_user_idx,
        incident_admin_idx,
        f"Kedves {incident_admin_first}! Hát... a 0 és a 11 benne van? Üdv: {incident_user_first}",
    ),
    (
        22,
        incident_admin_idx,
        incident_user_idx,
        "igen benne, de vége a műszakomnak. Basztass mást.",
    ),
    (
        35,
        incident_user_idx,
        incident_admin_idx,
        "Kiírt egy kódot, ezzel most mit kellene csináljak?",
    ),
    (
        47,
        incident_user_idx,
        incident_admin_idx,
        "Halló?",
    ),
    (
        125,
        incident_user_idx,
        incident_admin_idx,
        "... akkor majd januárban",
    ),
]

for offset_min, sender_i, recipient_i, content in incident_messages:
    messages.append((card_ts + datetime.timedelta(minutes=offset_min), content, sender_i, recipient_i))

other_users = [idx for idx in range(user_count) if idx != incident_user_idx and user_created[idx] is not None]
for extra_min in (60, 140):
    logs.append((card_ts + datetime.timedelta(minutes=extra_min), random.choice(useful_other_logs), random.choice(other_users)))
word = chosen_word[0][0].lower()
word_len = len(word)
capital_indexes = [random.randint(0, 1) for _ in range(word_len)]

incremet_len = random.randint(1, 4)
increment_start = random.randint(0, 1)

password = "".join([word[i].upper() if capital_indexes[i] == 1 else word[i] for i in range(word_len)])

if random.randint(0, 1) == 0:
    password = "".join(map(str, range(increment_start, increment_start + incremet_len))) + password
else:
    password = password + "".join(map(str, range(increment_start, increment_start + incremet_len)))


def derive_key(key_str: str) -> bytes:
    return hashlib.sha256(key_str.encode("utf-8")).digest()


def encrypt_message(key_str: str, plaintext: str) -> str:
    nonce = os.urandom(12)
    ct = ChaCha20Poly1305(derive_key(key_str)).encrypt(nonce, plaintext.encode("utf-8"), None)
    data_b64 = base64.b64encode(ct).decode("ascii")
    return f"[ENC] alg=chacha20poly1305 kdf=sha256 nonce={nonce.hex()} data={data_b64}"


def random_fake_code(forbidden: str) -> str:
    while True:
        code = f"{random.randint(0, 999999):06d}"
        if code != forbidden:
            return code


def pick_admin_pair(ts: datetime.datetime) -> Tuple[int, int]:
    eligible = [
        idx for idx in admin_idx
        if user_created[idx] is not None and user_created[idx] <= ts
    ]
    pool = eligible if len(eligible) >= 2 else admin_idx
    if len(pool) >= 2:
        a, b = random.sample(pool, 2)
        return a, b
    return pool[0], pool[0]


def generate_encrypted_schedule(
    range_start: datetime.datetime,
    range_end: datetime.datetime,
) -> Tuple[datetime.datetime, List[datetime.datetime]]:
    anchor_ts = datetime.datetime(
        ANCHOR_DATE.year,
        ANCHOR_DATE.month,
        ANCHOR_DATE.day,
        random.randint(8, 18),
        random.randint(0, 59),
        random.randint(0, 59),
    )

    timestamps: List[datetime.datetime] = []
    year, month = range_start.year, range_start.month
    end_ym = (range_end.year, range_end.month)

    while (year, month) <= end_ym:
        last_day = calendar.monthrange(year, month)[1]
        month_start = datetime.datetime(year, month, 1, 0, 0, 0)
        month_end = datetime.datetime(year, month, last_day, 23, 59, 59)
        win_start = max(month_start, range_start)
        win_end = min(month_end, range_end)

        if win_start < win_end:
            span_secs = int((win_end - win_start).total_seconds())
            count = random.randint(3, 4)

            if (year, month) == (ANCHOR_DATE.year, ANCHOR_DATE.month):
                timestamps.append(anchor_ts)
                needed = count - 1
                added = 0
                while added < needed:
                    candidate = win_start + datetime.timedelta(seconds=random.randint(0, span_secs))
                    if candidate.date() != ANCHOR_DATE:
                        timestamps.append(candidate)
                        added += 1
            else:
                for _ in range(count):
                    timestamps.append(
                        win_start + datetime.timedelta(seconds=random.randint(0, span_secs))
                    )

        if month == 12:
            year += 1
            month = 1
        else:
            month += 1

    timestamps.sort()
    deduped: List[datetime.datetime] = []
    for ts in timestamps:
        is_anchor = ts == anchor_ts
        if deduped and ts <= deduped[-1]:
            ts = deduped[-1] + datetime.timedelta(seconds=1)
        if not is_anchor and ts.date() == ANCHOR_DATE:
            ts = datetime.datetime(ANCHOR_DATE.year, ANCHOR_DATE.month, ANCHOR_DATE.day + 1, 0, 0, 0)
            if deduped and ts <= deduped[-1]:
                ts = deduped[-1] + datetime.timedelta(seconds=1)
        deduped.append(ts)

    deduped.sort()
    return anchor_ts, deduped


def append_encrypted_messages() -> dict[str, object]:
    enc_end_ts = datetime.datetime.now() - datetime.timedelta(hours=4)
    anchor_ts, all_ts = generate_encrypted_schedule(start, enc_end_ts)

    pre_anchor_ts = [ts for ts in all_ts if ts < anchor_ts]
    post_anchor_ts = [ts for ts in all_ts if ts >= anchor_ts]
    assert post_anchor_ts and post_anchor_ts[0] == anchor_ts, "Anchor timestamp missing from post-anchor schedule"

    # Pre-anchor chain (unrelated unknown keys) so 2024-07-08 must be located as the anchor.
    current_key = secrets.token_hex(8)
    for ts in pre_anchor_ts:
        code_type = random.choice(CODE_TYPES)
        code = random_fake_code(RECOVERY_CODE)
        next_key = secrets.token_hex(8)
        plaintext = f"{code_type}: {code}\nnext_key: {next_key}"
        enc = encrypt_message(current_key, plaintext)
        sender_i, recipient_i = pick_admin_pair(ts)
        messages.append((ts, enc, sender_i, recipient_i))
        current_key = next_key

    # In-DB log clue hinting that the encryption key was synced on 2024-07-08.
    sync_admin, _ = pick_admin_pair(anchor_ts)
    sync_log_ts = anchor_ts - datetime.timedelta(minutes=random.randint(1, 10))
    logs.append((sync_log_ts, "Box encryption key synced", sync_admin))

    # Post-anchor chain starting at 2024-07-08 with ENCRYPTION_KEY_CODE.
    post_code_types: List[str] = [random.choice(CODE_TYPES[1:])]
    for _ in range(1, len(post_anchor_ts)):
        post_code_types.append(random.choice(CODE_TYPES))

    if len(post_code_types) >= 3:
        tail_start = max(1, len(post_code_types) - 5)
        if "recovery_code" not in post_code_types[tail_start:]:
            post_code_types[random.randint(tail_start, len(post_code_types) - 1)] = "recovery_code"

        recovery_positions = [i for i, ct in enumerate(post_code_types) if ct == "recovery_code"]
        if len(recovery_positions) < 2:
            earlier_candidates = [i for i in range(1, len(post_code_types)) if i not in recovery_positions]
            if earlier_candidates:
                post_code_types[random.choice(earlier_candidates)] = "recovery_code"

    latest_recovery_idx = max(i for i, ct in enumerate(post_code_types) if ct == "recovery_code")
    fake_recovery_count = 0
    real_recovery_ts: datetime.datetime | None = None

    current_key = ENCRYPTION_KEY_CODE
    for i, (ts, code_type) in enumerate(zip(post_anchor_ts, post_code_types)):
        if i == latest_recovery_idx:
            code = RECOVERY_CODE
            real_recovery_ts = ts
        else:
            code = random_fake_code(RECOVERY_CODE)
            if code_type == "recovery_code":
                fake_recovery_count += 1

        next_key = secrets.token_hex(8)
        plaintext = f"{code_type}: {code}\nnext_key: {next_key}"
        enc = encrypt_message(current_key, plaintext)
        sender_i, recipient_i = pick_admin_pair(ts)
        messages.append((ts, enc, sender_i, recipient_i))
        current_key = next_key

    return {
        "anchor_ts": anchor_ts,
        "pre_count": len(pre_anchor_ts),
        "post_count": len(post_anchor_ts),
        "fake_recovery_count": fake_recovery_count,
        "real_recovery_ts": real_recovery_ts,
    }


def make_password_hasher() -> PasswordHasher:
    # Fast Argon2id params (m=8 KiB, t=1, p=1) so brute-forcing remains feasible while staying Argon2id-compatible.
    return PasswordHasher(time_cost=1, memory_cost=8, parallelism=1)


def _hash_random_password(_: int) -> str:
    return make_password_hasher().hash(str(uuid4()))


def sql_str(value: str) -> str:
    return "'" + value.replace("'", "''") + "'"


def fmt_ts(dt: datetime.datetime) -> str:
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=datetime.timezone.utc)
    return dt.isoformat()


possible_email_ext = ["dobozka.hu", "dobozka.embi.hu", "kariraji.fasztudja.de", "randommegegy.eu"]


def generate_email_from_name(ui: int, seen: set[str]) -> str:
    normalized = unicodedata.normalize("NFKD", users[ui])
    user_name = "".join(ch for ch in normalized if not unicodedata.combining(ch))
    local_part = ".".join(map(str.lower, user_name.strip().split(" ")))
    domain = random.choice(possible_email_ext)
    candidate = f"{local_part}@{domain}"
    suffix = 2
    while candidate in seen:
        candidate = f"{local_part}{suffix}@{domain}"
        suffix += 1
    seen.add(candidate)
    return candidate


def generate_passowrd() -> str:
    return _hash_random_password(0)


if __name__ == "__main__":
    enc_summary = append_encrypted_messages()
    messages.sort(key=lambda m: m[0])
    logs.sort(key=lambda l: l[0])

    seen_emails: set[str] = set()
    user_emails = [generate_email_from_name(i, seen_emails) for i in range(user_count)]

    with ProcessPoolExecutor() as pool:
        user_passwords = list(pool.map(_hash_random_password, range(user_count), chunksize=32))

    user_passwords[admin_i] = make_password_hasher().hash(password)

    migration_path = Path(__file__).resolve().parent / "migrations" / "20261215000000_generated_data.sql"
    lines: list[str] = [
        "-- Generated from generate_data.py",
        "",
        "CREATE TEMP TABLE _gen_user_map (",
        "    idx INTEGER PRIMARY KEY,",
        "    user_id BIGINT NOT NULL",
        ") ON COMMIT DROP;",
        "",
        "DO $$",
        "DECLARE",
        "    v_user_id BIGINT;",
        "BEGIN",
    ]

    for idx in range(user_count):
        parts = users[idx].split(" ", 1)
        family_name = parts[0]
        given_name = parts[1] if len(parts) > 1 else parts[0]
        created = user_created[idx] or start
        ts = sql_str(fmt_ts(created))
        email_sql = sql_str(user_emails[idx])
        lines.append(
            f"    INSERT INTO users (email, given_name, family_name, role, password_hash, created_at) "
            f"VALUES ({email_sql}, {sql_str(given_name)}, {sql_str(family_name)}, "
            f"{sql_str(user_permissions[idx])}, {sql_str(user_passwords[idx])}, {ts}) "
            f"ON CONFLICT (email) DO NOTHING RETURNING id INTO v_user_id;"
        )
        lines.append(
            f"    IF v_user_id IS NULL THEN SELECT id INTO v_user_id FROM users WHERE email = {email_sql}; END IF;"
        )
        lines.append(f"    INSERT INTO _gen_user_map (idx, user_id) VALUES ({idx}, v_user_id);")

    lines.extend(["END $$;", ""])

    if messages:
        msg_values = [
            f"({sender_i}, {recipient_i}, {sql_str(content)}, {sql_str(fmt_ts(ts))})"
            for (ts, content, sender_i, recipient_i) in messages
        ]
        lines.append("INSERT INTO messages (sender_id, recipient_id, content, created_at)")
        lines.append("SELECT s.user_id, r.user_id, v.content, v.created_at::timestamptz")
        lines.append("FROM (VALUES")
        lines.append(",\n".join(msg_values))
        lines.append(") AS v(sender_idx, recipient_idx, content, created_at)")
        lines.append("JOIN _gen_user_map s ON s.idx = v.sender_idx")
        lines.append("JOIN _gen_user_map r ON r.idx = v.recipient_idx;")
        lines.append("")

    if logs:
        log_values = [
            f"({user_idx}, {sql_str(action)}, {sql_str(f'User: {users[user_idx]}')}, {sql_str(fmt_ts(ts))})"
            for (ts, action, user_idx) in logs
        ]
        lines.append("INSERT INTO logs (user_id, action, details, created_at)")
        lines.append("SELECT m.user_id, v.action, v.details, v.created_at::timestamptz")
        lines.append("FROM (VALUES")
        lines.append(",\n".join(log_values))
        lines.append(") AS v(user_idx, action, details, created_at)")
        lines.append("JOIN _gen_user_map m ON m.idx = v.user_idx;")
        lines.append("")

    migration_path.write_text("\n".join(lines), encoding="utf-8")
    print(f"Wrote {migration_path} ({len(users)} users, {len(messages)} messages, {len(logs)} logs)")
    print(f"Target admin: {user_emails[admin_i]} / {password}")
    print(
        f"Encrypted messages: {enc_summary['pre_count']} pre-anchor, "
        f"{enc_summary['post_count']} post-anchor "
        f"(anchor={fmt_ts(enc_summary['anchor_ts'])})"
    )
    print(
        f"Recovery codes (post-anchor): {enc_summary['fake_recovery_count']} fake, "
        f"real={RECOVERY_CODE} at {fmt_ts(enc_summary['real_recovery_ts'])}"
    )