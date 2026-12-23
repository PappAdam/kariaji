from argon2 import PasswordHasher
from argon2.exceptions import VerifyMismatchError
from itertools import product
from pathlib import Path
import re
import time

MESSAGE_RE = re.compile(r"^\[[^\]]+\]\s+#(\d+)\s+.+?->\s+.+?:\s?(.*)$")
TARGET = "hEyTHEreGIRL1234"
AFFIXES = ("1", "12", "123", "1234")

messages_path = Path(__file__).resolve().parent / "messages.txt"
freq_map: dict[tuple[str, int], int] = {}

with messages_path.open("r", encoding="utf-8") as f:
    for raw_line in f:
        match = MESSAGE_RE.match(raw_line.rstrip("\r\n"))
        if not match:
            continue
        user_id = int(match.group(1))
        content = match.group(2)
        if content.startswith("[ENC]"):
            continue
        for token in content.split():
            word = token.strip(".!,?").lower()
            if len(word) > 6:
                key = (word, user_id)
                freq_map[key] = freq_map.get(key, 0) + 1

ranked = sorted(freq_map.items(), key=lambda item: (-item[1], item[0][1], item[0][0]))

ph = PasswordHasher(time_cost=1, memory_cost=8, parallelism=1)
target_hash = ph.hash(TARGET)

attempts = 0
start = time.perf_counter()
found = False

for (word, user_id), freq in ranked:
    char_choices = [
        (ch.lower(), ch.upper()) if ch.lower() != ch.upper() else (ch,)
        for ch in word
    ]
    for chars in product(*char_choices):
        variant = "".join(chars)
        for affix in AFFIXES:
            for candidate in (affix + variant, variant + affix):
                attempts += 1
                try:
                    ph.verify(target_hash, candidate)
                except VerifyMismatchError:
                    continue
                elapsed = time.perf_counter() - start
                print(
                    f"Found: {user_id}, {word}, {freq} -> {candidate} "
                    f"({attempts:,} attempts in {elapsed:.4f}s)"
                )
                found = True
                break
            if found:
                break
        if found:
            break
    if found:
        break

if not found:
    print("Target not found.")
